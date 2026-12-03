//! What the shared memory keeps of industry's answers (#272): the
//! factory's own record of a ticket and of its releases, and never a
//! person's words or name. A person's chats, a comment on a ticket (which
//! may be Obeya's copy of a person's chat), who wrote a logbook entry, who
//! pressed and the millwright's asks are left out (AGENTS rule 3).

use crate::answers::{EntryKind, Pin, Releases, View};

/// The speaker every shared item names: the factory's record, never a
/// person.
pub const SPEAKER: &str = "factory";

/// One item for the shared memory: where it comes from in the factory's
/// record, and its text. The same `cid` and `seq` name the same item
/// again, so a text that changed is the same item, newer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// `ticket-<n>`, or `release-<number>` for a release's milestone.
    pub cid: String,
    /// 0 for a ticket's head and for a release; a logbook entry's place
    /// in the logbook, plus one.
    pub seq: u64,
    pub text: String,
}

/// The logbook entries the shared memory keeps: the ones the factory
/// writes. Any other kind is a comment, a person's.
const KEPT: [EntryKind; 4] = [
    EntryKind::Opened,
    EntryKind::Closed,
    EntryKind::Reopened,
    EntryKind::Question,
];

/// A ticket's items: its head (number, title, the state's sentence and
/// its text), then each logbook entry the factory wrote, with its kind.
pub fn ticket(view: &View) -> Vec<Item> {
    let cid = format!("ticket-{}", view.issue);
    let mut head = format!("#{} {}\n{}", view.issue, view.title, view.state.says);
    if !view.text.trim().is_empty() {
        head.push_str("\n\n");
        head.push_str(view.text.trim());
    }
    let mut items = vec![Item {
        cid: cid.clone(),
        seq: 0,
        text: head,
    }];
    for (place, e) in view.logbook.iter().enumerate() {
        if !KEPT.iter().any(|k| k.word() == e.kind) || e.text.trim().is_empty() {
            continue;
        }
        items.push(Item {
            cid: cid.clone(),
            seq: u64::try_from(place).unwrap_or(u64::MAX).saturating_add(1),
            text: format!(
                "#{} {} ({}): {}",
                view.issue,
                view.title,
                e.kind,
                e.text.trim()
            ),
        });
    }
    items
}

/// The releases' items: one for each release with a milestone number,
/// with its title and version, and each unit in it with the decisions on
/// it (fixed, frozen, urgent, pinned) and its tickets. A release with no
/// number yet has no item: it is not a release of the record.
pub fn board(releases: &Releases) -> Vec<Item> {
    let mut items = Vec::new();
    for slot in &releases.slots {
        let Some(number) = slot.number else { continue };
        let mut text = format!(
            "Release {}",
            slot.title.as_deref().unwrap_or("without a title")
        );
        if let Some(v) = &slot.version {
            text.push_str(&format!(" (version {v})"));
        }
        for unit in &slot.units {
            let pin = match unit.pin {
                Pin::Issue(n) => format!("#{n}"),
                Pin::Epic(n) => format!("epic #{n}"),
            };
            let decided: Vec<&str> = [
                (unit.fixed, "fixed"),
                (unit.frozen, "frozen"),
                (unit.urgent, "urgent"),
                (unit.pinned, "pinned"),
            ]
            .into_iter()
            .filter_map(|(on, word)| on.then_some(word))
            .collect();
            text.push_str(&format!("\n- {pin} {}", unit.title));
            if !decided.is_empty() {
                text.push_str(&format!(" ({})", decided.join(", ")));
            }
            for t in &unit.tickets {
                text.push_str(&format!("\n  #{} {}", t.issue, t.title));
            }
        }
        items.push(Item {
            cid: format!("release-{number}"),
            seq: 0,
            text,
        });
    }
    items
}

/// What the shared store does with an item it is given, by what it holds
/// of the same item (its factory, cid and seq). The store holds each item
/// once: an item written again after a restart is not a second copy, and
/// a changed text takes the older one's place instead of being added
/// beside it (#272).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// The store holds this very line already: nothing is written.
    Kept,
    /// The store holds nothing of the item: the line is added.
    Add,
    /// The store holds an older line of the item, or may hold what its
    /// record does not say (a change that did not finish): it is made
    /// again from the record, with this line in the item's place.
    Remake,
}

/// What the shared store does with `line`, given the line it `held` of
/// the same item, and whether the store is known to be what its record
/// says (`whole`: no change was left unfinished).
pub fn keep(held: Option<&str>, line: &str, whole: bool) -> Keep {
    match held {
        _ if !whole => Keep::Remake,
        Some(h) if h == line => Keep::Kept,
        Some(_) => Keep::Remake,
        None => Keep::Add,
    }
}

/// Whether a hit of the shared store is the reader's to see: it is of the
/// factory they were let read (`asked`), and it names the factory as its
/// speaker, never a person. The store holds the items of every factory
/// any reader opened, so the factory decides, not the store.
pub fn readable(asked: &str, factory: &str, who: &str) -> bool {
    factory == asked && who == SPEAKER
}
