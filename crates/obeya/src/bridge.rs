//! The bridge fragment (spec section 6): what industry merges into a
//! factory's host bridge, which is public. Built from the factory's tickets
//! as Obeya last read them and the settings, by a pure function: never a
//! login, a chat's words, a count of anyone's chats, or anything a person
//! said.

use serde_json::{Value, json};

use crate::decide::Ticket;

pub const NOTES_MAX: usize = 200;
pub const NOTE_CHARS: usize = 60;
/// How old, in milliseconds, Obeya's read of the tickets may be for its
/// notes to go on the bridge while no page of the factory is open.
pub const NOTES_FRESH_MS: i64 = 5 * 60_000;

/// Whether the tickets as last read still say how they stand: read within
/// [`NOTES_FRESH_MS`], or a page of the factory is open, so industry's
/// stream has them read again on every change. Otherwise nobody reads them
/// again, and an old note would be shown as current.
pub fn notes_fresh(age_ms: i64, watched: bool) -> bool {
    watched || (0..=NOTES_FRESH_MS).contains(&age_ms)
}

/// `ms` since the epoch as RFC 3339 in UTC, to the second.
pub fn rfc3339(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The note a ticket's state gives, if any.
pub fn note_of(t: &Ticket) -> Option<&'static str> {
    match t.kind.as_str() {
        "question" => Some("A question waits for an answer"),
        "needs_person" => Some("Stopped, waiting for a person"),
        _ => None,
    }
}

/// The fragment for `factory`. `tickets` None: none read yet, so the menu
/// alone.
pub fn fragment(factory: &str, obeya_url: &str, now_ms: i64, tickets: Option<&[Ticket]>) -> Value {
    let notes: Vec<Value> = tickets
        .unwrap_or_default()
        .iter()
        .filter(|t| !t.is_epic)
        .filter_map(|t| {
            let text: String = note_of(t)?.chars().take(NOTE_CHARS).collect();
            Some(json!({"issue": t.n, "text": text}))
        })
        .take(NOTES_MAX)
        .collect();
    json!({
        "fragment": 1,
        "factory": factory,
        "time": rfc3339(now_ms),
        "menu": [{"id": "obeya", "label": "Obeya", "url": format!("{obeya_url}/f/{factory}/"), "open": "page"}],
        "ticketNotes": notes,
    })
}
