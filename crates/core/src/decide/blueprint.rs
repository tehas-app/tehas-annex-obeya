//! The blueprint's question and session (D16): a reply to the planner in
//! the person's own words, and whose press started the turn that runs.

use crate::asks::PressKind;

use super::presses::PENDING_STALE_MS;
use super::state;

/// The most characters a reply to the planner has, as industry takes it.
/// The refusal sentences that quote it build it from here (R1).
pub const REPLY_MAX: usize = 4000;
/// The answer of a blueprint's question that makes its drafted blueprint
/// the ticket's text, as the sample labels it.
pub const UPDATE_ISSUE: &str = "Update this issue";
/// The last answer of a blueprint's question, as the sample labels it: it
/// ends the session, with no turn.
pub const END_SESSION: &str = "End this planning session";

/// What the helper says when the person's own press started the turn of
/// the blueprint that runs now.
pub const OWN_TURN: &str =
    "Your answer started a new turn of the blueprint; it ends when that turn ends.";

/// The person's words as a reply to the planner: trimmed, 1 to
/// [`REPLY_MAX`] characters, or None.
pub fn reply_of(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty() && t.chars().count() <= REPLY_MAX).then(|| t.to_owned())
}

/// `text` with its white space made single spaces.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The sentences of a line made one: each runs to a full stop, question
/// or exclamation mark followed by a space, or to the end.
fn sentences(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    let b = line.as_bytes();
    for (i, c) in line.char_indices() {
        if matches!(c, '.' | '?' | '!') && b.get(i + 1) == Some(&b' ') {
            out.push(&line[from..=i]);
            from = i + 2;
        }
    }
    if from < line.len() {
        out.push(&line[from..]);
    }
    out
}

/// Whether `words` are the person's own: one of the lines they wrote, or
/// one or more whole sentences of it in a row, white space aside. Never a
/// part of a sentence, which could say the opposite of what they meant
/// ("drop the cache" out of "Do not drop the cache"). The helper offers a
/// reply to the planner only in the person's words, never its own.
pub fn own_words(words: &str, said: &[&str]) -> bool {
    let w = one_line(words);
    !w.is_empty()
        && said.iter().any(|s| {
            let line = one_line(s);
            let parts = sentences(&line);
            (0..parts.len()).any(|i| (i + 1..=parts.len()).any(|j| parts[i..j].join(" ") == w))
        })
}

/// Whether the turn of the blueprint running on a ticket of state `kind`
/// was started by the person's own press: `newest` is the newest press
/// they made on it from their chats, its kind, an answer's choice and when
/// (ms), `since` when the turn began (s), and `others` when anyone else
/// pressed on the ticket (s), as industry's view lists them. A reply runs
/// a new turn, and so does an answer other than the end of the session.
/// The factory takes a press up at its next look, so the turn began after
/// the press, a minute's difference in clocks aside, and within
/// [`PENDING_STALE_MS`] of it. When the turn's start is not known, or
/// someone else pressed between the press and the turn, it is not said to
/// be the person's.
pub fn own_turn(
    kind: &str,
    newest: Option<(PressKind, Option<&str>, i64)>,
    since: Option<i64>,
    others: &[i64],
) -> bool {
    let (Some((press, choice, at)), Some(s)) = (newest, since) else {
        return false;
    };
    let starts =
        press == PressKind::Reply || (press == PressKind::Answer && choice != Some(END_SESSION));
    let began = s.saturating_mul(1000);
    let near = at <= began + 60_000 && began - at <= PENDING_STALE_MS;
    // A press in the same second as the person's counts as between.
    let between = others
        .iter()
        .any(|o| o.saturating_mul(1000) > at - 1000 && o.saturating_mul(1000) <= began + 60_000);
    state::stage(kind) == Some(state::Stage::Plan) && starts && near && !between
}

/// A press on a ticket, as its view's chat lists it: who pressed, when
/// it says, and when (s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub who: Option<String>,
    pub at: i64,
}

/// When anyone other than `login` pressed on a ticket (s), from everyone's
/// presses in its view. A press that names no one is someone else's.
pub fn others_pressed(presses: &[Pressed], login: &str) -> Vec<i64> {
    presses
        .iter()
        .filter(|p| p.who.as_deref() != Some(login))
        .map(|p| p.at)
        .collect()
}
