//! Presses on a ticket: their words and labels, a press that waits
//! (D16), the helper's names for them.

/// Whether an answer speaks of a button for the person to press: the word
/// "button", or "press", "tap" or "click" before a capitalised name or a
/// quoted one, as in `Press "Lift the hold"` or `press Refine`. An answer
/// that does so must come with the button, or the person looks for one that
/// is not there.
pub fn speaks_of_press(text: &str) -> bool {
    if text.to_lowercase().contains("button") {
        return true;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    words.windows(2).any(|w| {
        let verb = w[0]
            .trim_matches(|c: char| !c.is_alphabetic())
            .to_lowercase();
        let next = w[1].trim_start_matches(['"', '\u{201c}', '\u{2018}', '\'', '*', '`']);
        ["press", "tap", "click"].contains(&verb.as_str())
            && (next.starts_with(char::is_uppercase) || w[1].starts_with(['"', '\u{201c}']))
    })
}

/// How a note names a press: "@alice pressed try again on #431".
pub fn press_words(kind: &str) -> &'static str {
    match kind {
        "start" => "approve",
        "retry" => "try again",
        "top" => "move to the front",
        "hold" => "hold",
        "release" => "release",
        "plan" => "ask for a blueprint",
        "refine" => "refine",
        "answer" => "answer",
        "reply" => "reply to the planner",
        _ => "a press",
    }
}

/// The label of a press on its button. `said` is what the press posts
/// on the ticket: an answer's choice or a hold's reason. A hold's reason
/// is on the button, so the person sees every word that goes out before
/// they press (AGENTS rule 3; the helper may have been led by ticket text).
pub fn press_label(kind: &str, said: Option<&str>) -> String {
    match (kind, said) {
        ("answer", Some(c)) => c.to_owned(),
        ("hold", Some(r)) => format!("Hold, saying: {r}"),
        ("reply", Some(w)) => format!("{REPLY}: {w}"),
        ("reply", None) => REPLY.to_owned(),
        ("start", _) => "Approve".to_owned(),
        ("retry", _) => "Try again".to_owned(),
        ("top", _) => "Move to the front".to_owned(),
        ("hold", _) => "Hold".to_owned(),
        ("release", _) => "Lift the hold".to_owned(),
        ("plan", _) => "Ask for a blueprint".to_owned(),
        ("refine", _) => "Refine".to_owned(),
        _ => "Answer".to_owned(),
    }
}

/// The press that sends the person's own words to the planner while its
/// question waits.
pub const REPLY: &str = "Reply to the planner";

/// Industry's refusal of the same press again while it waits.
pub const SENT_ALREADY: &str = "That is sent already. The factory acts on it at its next look.";

/// A press the factory has not acted on yet (D16), in the words a person
/// sees: its kind, an answer's label (none when the question no longer
/// offers its word, D26), and whether it has waited long enough to be
/// made again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting<'a> {
    pub kind: &'a str,
    pub label: Option<&'a str>,
    pub stale: bool,
}

/// Whether `waiting` is the press `kind` with `choice`, an answer's label:
/// the same kind, and for an answer the same label. Another answer is not
/// the same press: it replaces the one that waits. A second reply is the
/// same press, since the factory reads only the newest one.
pub(crate) fn same_press(waiting: &Waiting<'_>, kind: &str, choice: Option<&str>) -> bool {
    waiting.kind == kind
        && (kind != "answer" || (waiting.label.is_some() && waiting.label == choice))
}

/// Whether the press `kind` with `choice` waits for the factory now, so it
/// is not offered or made again. A stale one may be made again.
pub fn waits_already(waiting: Option<&Waiting<'_>>, kind: &str, choice: Option<&str>) -> bool {
    waiting.is_some_and(|w| !w.stale && same_press(w, kind, choice))
}

/// What a press names when it says what was sent: an answer's label, the
/// reply, or the press by its button.
fn sent_what(kind: &str, choice: Option<&str>) -> String {
    match (kind, choice) {
        ("answer", Some(c)) => format!("the answer \u{201c}{c}\u{201d}"),
        ("answer", None) => "your answer".to_owned(),
        ("reply", _) => "your reply to the planner".to_owned(),
        _ => press_label(kind, None),
    }
}

/// The quiet line a press leaves once it is sent and waits for the factory.
pub fn pending_said(kind: &str, choice: Option<&str>) -> String {
    let what = sent_what(kind, choice);
    let mut c = what.chars();
    let what = c
        .next()
        .map(|f| f.to_uppercase().chain(c).collect::<String>())
        .unwrap_or_default();
    format!("{what} is sent. The factory acts on it at its next look.")
}

/// What a press that waited long says: the factory has not acted on it
/// yet, and it may be made again.
pub fn stale_said(kind: &str, choice: Option<&str>) -> String {
    format!(
        "The factory has not acted on {} yet. It can be sent again.",
        sent_what(kind, choice)
    )
}

/// How long industry keeps a press pending before it is stale: 30 minutes.
pub(crate) const PENDING_STALE_MS: i64 = 30 * 60_000;

/// The words a helper's answer must not use, with the button's own name
/// for them: the press that has a blueprint drawn is "Ask for a blueprint".
pub fn own_names(text: &str) -> String {
    text.replace("Ask for a plan", "Ask for a blueprint")
        .replace("ask for a plan", "ask for a blueprint")
}

/// Presses Obeya never offers on a frozen ticket: a hold and its lifting.
/// Its place in line stays the person's to change (D5).
pub fn frozen_refuses(kind: &str) -> bool {
    matches!(kind, "hold" | "release")
}
