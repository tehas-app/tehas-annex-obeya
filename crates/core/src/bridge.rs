//! The bridge fragment (spec section 6): what industry merges into a
//! factory's host bridge, which is public. Built from the factory's tickets
//! as Obeya last read them and the settings, by a pure function: never a
//! login, a chat's words, a count of anyone's chats, or anything a person
//! said.

use serde::Serialize;

use crate::decide::state::{Wait, waits_on};
use crate::decide::tickets::Ticket;

const NOTES_MAX: usize = 200;
const NOTE_CHARS: usize = 60;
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
fn note_of(t: &Ticket) -> Option<&'static str> {
    match waits_on(&t.kind) {
        Some(w @ (Wait::Answer | Wait::Person)) => Some(w.text()),
        _ => None,
    }
}

/// The fragment industry merges into the host bridge. Its fields are
/// written in this order, the order of industry's sample.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Fragment {
    pub fragment: u8,
    factory: String,
    time: String,
    pub menu: Vec<MenuItem>,
    #[serde(rename = "ticketNotes")]
    pub ticket_notes: Vec<Note>,
}

/// A place on the factory's menu. Obeya sends none since 2.0.0-rc.2: its
/// one item named `<obeya url>/f/<f>/`, an address Obeya answers with 404
/// since the pages left. The type and the field stay so the fragment's
/// shape is unchanged; industry takes an absent item as no entry, and the
/// item returns in 2.1 as the shell's framed view of Obeya's embedded UI
/// plugin. The fields are public so the type reads whole even while
/// nothing on Obeya's side builds one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MenuItem {
    pub id: &'static str,
    pub label: &'static str,
    pub url: String,
    pub open: &'static str,
}

/// A ticket's note on the bridge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    pub issue: u64,
    pub text: String,
}

/// The fragment for `factory`. `tickets` None: none read yet, so no
/// notes. The menu is empty for every factory: while the room is away
/// Obeya puts no item on the factory's menu.
pub fn fragment(factory: &str, now_ms: i64, tickets: Option<&[Ticket]>) -> Fragment {
    let ticket_notes = tickets
        .unwrap_or_default()
        .iter()
        .filter(|t| !t.is_epic)
        .filter_map(|t| {
            let text: String = note_of(t)?.chars().take(NOTE_CHARS).collect();
            Some(Note { issue: t.n, text })
        })
        .take(NOTES_MAX)
        .collect();
    Fragment {
        fragment: 1,
        factory: factory.to_owned(),
        time: rfc3339(now_ms),
        menu: Vec::new(),
        ticket_notes,
    }
}
