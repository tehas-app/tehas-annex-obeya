//! Where a ticket sits among industry's releases, and the release slots
//! in Obeya's words (D8).

use std::collections::BTreeMap;

use crate::answers::{Board, Pin, ReleasesAnswer};
use crate::outcomes::{Down, Fail, Why};

/// A release a person plans with: the latest release's minor, which takes
/// patches, the minor worked toward, or the backlog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Current,
    Next,
    Backlog,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::Current, Slot::Next, Slot::Backlog];

    /// The slots' words, in [`Slot::ALL`]'s order, in industry's words and
    /// Obeya's: the one place they are written (R1).
    pub const WORDS: [&'static str; 3] = ["current", "next", "backlog"];

    pub fn word(self) -> &'static str {
        Slot::WORDS[self as usize]
    }

    pub fn of(word: &str) -> Option<Slot> {
        Slot::ALL.into_iter().find(|s| s.word() == word)
    }
}

/// `X.Y` of a version `X.Y` or `X.Y.Z`: how a milestone's version is
/// matched with a ticket's.
fn minor_of(version: &str) -> Option<(u64, u64)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// Where each ticket is, in Obeya's words, from industry's releases (R1):
/// every ticket and epic on the board by its slot, and the version of each
/// slot, for a ticket the board does not hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    on_board: BTreeMap<u64, Slot>,
    versions: Vec<((u64, u64), Slot)>,
}

impl Places {
    /// The places in industry's R1 answer; none when it is not made yet.
    pub fn from_releases(answer: &ReleasesAnswer) -> Places {
        let ReleasesAnswer::Board(r) = answer else {
            return Places::default();
        };
        let mut out = Places::default();
        for slot in &r.slots {
            let Some(at) = slot.slot.plan() else {
                continue;
            };
            if let Some(v) = slot.version.as_deref().and_then(minor_of) {
                out.versions.push((v, at));
            }
            for u in &slot.units {
                if let Pin::Epic(e) = u.pin {
                    out.on_board.insert(e, at);
                }
                for t in &u.tickets {
                    out.on_board.insert(t.issue, at);
                }
            }
        }
        out
    }

    /// The places from a releases read, for the ticket list: `None` when
    /// the releases cannot be read, so the list says so and never shows a
    /// ticket in no release (OB-57, hard rule 4). A factory that plans no
    /// releases has every ticket in none. A lapsed sign-in, or a person who
    /// may not read, fails the list as it would fail the tickets.
    pub fn read(r: &Result<Board, Fail>) -> Result<Option<Places>, Down> {
        match r {
            Ok(Board::Read(a)) => Ok(Some(Places::from_releases(&a.read))),
            Ok(Board::NotPlanned { .. }) => Ok(Some(Places::default())),
            Err(Fail::Down(d @ (Down::SignIn | Down::NotReader))) => Err(*d),
            Err(_) => Ok(None),
        }
    }

    /// Ticket `n`'s release in Obeya's words, given the version of its
    /// milestone as N3 names it. None: in none, or unreadable.
    pub fn of(&self, n: u64, version: Option<&str>) -> Option<Slot> {
        if let Some(slot) = self.on_board.get(&n) {
            return Some(*slot);
        }
        let v = minor_of(version?)?;
        self.versions
            .iter()
            .find(|(at, _)| *at == v)
            .map(|(_, slot)| *slot)
    }
}

/// Why a move to release slot `to` is refused, in industry's words, or
/// None (D8): an epic never goes into the current release, which takes
/// patches only. `epic` is the epic that moves, a ticket of an epic moving
/// it whole, and `from` the slot it is in now: one already in current may
/// still move within it or out.
pub fn epic_refused(epic: Option<u64>, from: Option<Slot>, to: Slot) -> Option<String> {
    let e = epic?;
    (to == Slot::Current && from != Some(Slot::Current)).then(|| {
        format!(
            "Epic #{e} goes to the next release or later: the current release takes bugs and chores only."
        )
    })
}

/// Whether a move to `to` can be judged only with the slot the ticket is
/// in now: an epic's move to current, which [`epic_refused`] allows only
/// within current. With the releases unread such a move is refused, never
/// guessed (OB-108, hard rule 4). The rule is written twice, here and in
/// `epic_refused`, until OB-116 folds it.
pub fn needs_place(epic: Option<u64>, to: Slot) -> bool {
    epic.is_some() && to == Slot::Current
}

/// A write a person makes to the releases, as the person (D10, D13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Write {
    Apply,
    Move,
    Prepare,
    Release,
}

/// Whether a write changed the releases, so the factory's pages are told:
/// read from industry's outcome, never from Obeya's own reply. Industry's
/// yes changed them. A refused release may still have changed them: an
/// automatic bump whose release gained a ticket is closed (D13).
pub fn changed<T>(write: Write, outcome: &Result<T, Fail>) -> bool {
    match outcome {
        Ok(_) => true,
        Err(Fail::Refused(r)) => write == Write::Release && r.why == Why::Conflict,
        Err(Fail::Down(_) | Fail::Unreadable) => false,
    }
}

/// Where a ticket that is not in an epic went, by its release slot, as the
/// helper says it.
pub(super) fn where_said(slot: Option<Slot>, release: &str) -> String {
    match slot {
        Some(Slot::Backlog) => format!(
            "It is in the backlog, **{release}**, at the end. It can be moved in **Milestones**."
        ),
        Some(Slot::Current) => {
            format!("It is in the current release, **{release}**, as a patch.")
        }
        Some(Slot::Next) => format!("It is in the next release, **{release}**."),
        None => "It is filed. Its release could not be read.".to_owned(),
    }
}
