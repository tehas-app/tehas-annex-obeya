//! Closing a ticket (D15): what the page sent, held to industry's shape,
//! and how a closing reads.

use crate::asks::{Close, CloseReason};

/// The most characters a closing's note has, as industry takes it.
pub const CLOSE_NOTE_CHARS: usize = 2000;
/// Why a duplicate that names no ticket is refused, as the person reads it.
pub const NEEDS_DUPLICATE: &str = "Name the ticket it duplicates.";

/// A field of what the page sent: not there (or null), there as the
/// expected type, or there as anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field<T> {
    Missing,
    Is(T),
    Other,
}

/// A close as the page asked it, before it is checked: the reason if it
/// is text, the note, and the ticket a duplicate duplicates (a whole
/// number from 0 up, or [`Field::Other`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked<'a> {
    pub reason: Option<&'a str>,
    pub note: Field<&'a str>,
    pub of: Field<u64>,
}

/// A close of ticket `n` as the page sent it, held to industry's shape
/// before it goes out: a known reason, the ticket a duplicate duplicates
/// (required for one, and no other), and a note of at most
/// [`CLOSE_NOTE_CHARS`] characters, none when empty. Nothing else of the
/// page's goes to industry. Err is why, as the person reads it.
pub fn close_request(n: u64, asked: &Asked<'_>) -> Result<Close, String> {
    let Some(reason) = asked.reason.and_then(CloseReason::of) else {
        return Err("Choose how it is closed: done, not planned or a duplicate.".to_owned());
    };
    let note = match asked.note {
        Field::Missing => "",
        Field::Is(t) => t.trim(),
        Field::Other => return Err("A note is text.".to_owned()),
    };
    if note.chars().count() > CLOSE_NOTE_CHARS {
        return Err(format!("A note is at most {CLOSE_NOTE_CHARS} characters."));
    }
    let of = if reason == CloseReason::Duplicate {
        let Field::Is(m @ 1..) = asked.of else {
            return Err(NEEDS_DUPLICATE.to_owned());
        };
        if m == n {
            return Err(format!("#{n} cannot duplicate itself."));
        }
        Some(m)
    } else if asked.of != Field::Missing {
        return Err("Only a duplicate names another ticket.".to_owned());
    } else {
        None
    };
    Ok(Close {
        reason,
        of,
        note: (!note.is_empty()).then(|| note.to_owned()),
    })
}

/// How a closing reads after "closed as": "done", "not planned", "a
/// duplicate of #m". `reason` is one of [`CloseReason::WORDS`].
pub fn close_words(reason: &str, of: Option<u64>) -> String {
    match (reason, of) {
        ("duplicate", Some(m)) => format!("a duplicate of #{m}"),
        ("duplicate", None) => "a duplicate".to_owned(),
        ("not_planned", _) => "not planned".to_owned(),
        _ => "done".to_owned(),
    }
}

/// Industry's sentence after a close, in Obeya's words: it says
/// "completed" where the person chose Done.
pub fn close_said(theirs: &str) -> String {
    theirs.replacen(" is closed as completed", " is closed as done", 1)
}
