//! A ticket's text: a point agreed in a chat, a change of the whole, and
//! when it stays as it is.

use super::{presses, state};

/// Why a point or a change is not written to ticket `n`'s text while its
/// blueprint session is open, and what reaches the planner instead.
pub fn session_text(n: u64) -> String {
    format!(
        "#{n}'s blueprint session is open, and the planner does not read the ticket's text again until it ends, so a change to the text reaches only a later blueprint or build. {} sends it your words instead.",
        presses::REPLY
    )
}

/// The press that adds a point agreed in a chat to a ticket's text.
pub const ADD_TO_TICKET: &str = "Add to the ticket";
/// The most characters a point has, as industry takes it, as a literal:
/// the tool's words for the model are a `&'static str` and are built
/// from it with `concat!`. Code reads [`POINT_CHARS`].
#[macro_export]
macro_rules! point_chars {
    () => {
        500
    };
}
/// The most characters a point has, as industry takes it.
pub const POINT_CHARS: usize = point_chars!();
/// What the helper says when it offers the press: a text change ends a
/// go-ahead, as the factory treats one.
pub const ENDS_GO_AHEAD: &str =
    "Adding it changes the ticket's text, which ends any earlier go-ahead.";

/// The helper's words on a line that offers "Add to the ticket", with
/// [`ENDS_GO_AHEAD`] after them when they do not say it already: the
/// person is told of the go-ahead whatever the model wrote.
pub fn says_go_ahead(text: &str) -> String {
    says_go_ahead_for(text, ENDS_GO_AHEAD)
}

/// The helper's words with `sentence` after them when they do not speak of
/// the go-ahead already.
pub fn says_go_ahead_for(text: &str, sentence: &str) -> String {
    if text.contains("go-ahead") {
        return text.to_owned();
    }
    let said = text.trim_end();
    if said.is_empty() {
        sentence.to_owned()
    } else {
        format!("{said} {sentence}")
    }
}

/// A point for a ticket's text as one line, its white space made single
/// spaces. None when it is empty or longer than [`POINT_CHARS`].
pub fn point_of(text: &str) -> Option<String> {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!one.is_empty() && one.chars().count() <= POINT_CHARS).then_some(one)
}

/// Why a frozen ticket's text is not changed now (A13): its own work, or
/// its epic's, is under way. `kind` is the ticket's own state kind.
pub fn text_frozen(n: u64, kind: &str) -> String {
    format!(
        "#{n} is frozen while {}, so its text stays as it is until that ends.",
        state::frozen_while(kind)
    )
}

/// The press that changes what a ticket does, as shown first.
pub const CHANGE_TICKET: &str = "Change the ticket";
/// What the helper says when it offers that press.
pub const CHANGE_ENDS_GO_AHEAD: &str = "Changing the ticket's text ends any earlier go-ahead.";
/// The most characters a ticket's title has, on one line, as industry
/// takes it: a draft's, a sub-ticket's and a change's limit.
pub const TITLE_CHARS: usize = 256;
/// The most characters a ticket's text has, grouped as a sentence writes
/// it, as a literal: the tool's words for the model are a `&'static str`
/// and are built from it with `concat!`, as [`point_chars!`] is. Code
/// reads [`TEXT_CHARS`], which this digit is read from.
#[macro_export]
macro_rules! text_chars {
    () => {
        "20,000"
    };
}
/// The most characters a ticket's text has: a draft's, a sub-ticket's and
/// a change's limit, under industry's 60,000 bytes.
pub const TEXT_CHARS: usize = grouped_digits(text_chars!());
/// Obeya's own no when the ticket a press or a view goes to is not open
/// here: the one sentence, said the same way by every route (R1).
pub const NO_SUCH_OPEN_TICKET: &str = "There is no such open ticket here.";

/// The digits of a grouped count as a number: `20,000` becomes `20000`.
const fn grouped_digits(grouped: &str) -> usize {
    let bytes = grouped.as_bytes();
    let mut n = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b != b',' {
            assert!(
                b.is_ascii_digit(),
                "a grouped count holds only digits and commas"
            );
            n = n * 10 + (b - b'0') as usize;
        }
        i += 1;
    }
    n
}

/// Whether `title` is one line of 1 to [`TITLE_CHARS`] characters.
pub fn is_title(title: &str) -> bool {
    !title.is_empty() && title.chars().count() <= TITLE_CHARS && !title.contains('\n')
}

/// Why a title is refused, as the helper is told.
pub fn title_refused() -> String {
    format!("give a title of one line, at most {TITLE_CHARS} characters")
}

/// A ticket's title and text as a change would leave them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub title: String,
    pub body: String,
}

/// The change asked for, checked: a title as [`is_title`] takes it (the
/// one there when none is given), a text of at most [`TEXT_CHARS`], and
/// something that differs from what is there.
pub fn edit_of(
    title_was: &str,
    was: &str,
    title: Option<&str>,
    body: &str,
) -> Result<Edit, String> {
    let title = title
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(title_was.trim());
    if !is_title(title) {
        return Err(title_refused());
    }
    let body = body.trim();
    if body.is_empty() {
        return Err("give the ticket's whole text, with the change".to_owned());
    }
    if body.chars().count() > TEXT_CHARS {
        return Err("the text is too long".to_owned());
    }
    if title == title_was.trim() && body == was.trim() {
        return Err("that is the text as it is".to_owned());
    }
    Ok(Edit {
        title: title.to_owned(),
        body: body.to_owned(),
    })
}

/// What a change was made from, to tell later whether the text changed
/// since: the SHA-256 of the title and the text, in hex.
pub fn text_base(title: &str, text: &str) -> String {
    crate::digest::hex(&crate::digest::sha256(
        format!("{}\n{}", title.trim(), text.trim()).as_bytes(),
    ))
}

/// Why a change proposed earlier is not made now.
pub fn text_stale(n: u64) -> String {
    format!(
        "#{n}'s text changed since this was proposed. Ask again, and the change is made on the text as it is now."
    )
}

/// Why a person may not change ticket `n`'s text.
pub fn not_yours(n: u64) -> String {
    format!("Only the person who filed #{n}, or someone who may triage it, can change its text.")
}
