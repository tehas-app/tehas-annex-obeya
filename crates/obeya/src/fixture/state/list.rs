// The open list (`/tickets`) as the state answers it: a row per ticket,
// and the sample that leaves rows out.

use super::super::FACTORY;
use super::super::data::{
    ASKED, CHANGES_UNREAD, Item, LEFT_OUT, PREVIEWS, ROW_UNREAD, STATE_SHIP, URGENT, kind_of,
    state_of, urgent,
};
use super::super::releases::RELEASES;
use super::super::sent::{LeftOutRow, SentHold, SentPart, SentRow, SentTickets};
use super::State;

impl State {
    fn row(&self, n: u64, i: &Item) -> SentRow {
        let kind = kind_of(&i.state);
        let mut labels: Vec<&str> = if URGENT.contains(&n) {
            vec!["urgent"]
        } else {
            vec![]
        };
        let labels_owned: Vec<String> = labels.iter().map(|l| (*l).to_owned()).collect();
        // Sample labels a tracker might carry, so the logbook shows some.
        // Added after `urgent` is decided from the real rule's labels.
        labels.extend(match n % 3 {
            0 => &["enhancement", "frontend"][..],
            1 => &["enhancement"][..],
            _ => &["search", "backend"][..],
        });
        // Industry names the version of the ticket's milestone, X.Y.Z.
        let release = self.slot_of(n).map(|s| format!("{}.0", RELEASES[s].2));
        let epic = i.parent.map(|e| {
            let part = self
                .items
                .get(&e)
                .and_then(|p| p.parts.iter().position(|x| *x == n))
                .map_or(1, |k| k + 1);
            SentPart { epic: e, part }
        });
        SentRow {
            issue: n,
            title: i.title.clone(),
            url: format!("https://example.com/acme/acme-web/issues/{n}"),
            author: Self::author(n),
            created_at: 1_793_523_600,
            state: state_of(&kind),
            hold: self.held.get(&n).map(|r| SentHold { reason: r.clone() }),
            waits: [],
            epic,
            is_epic: i.epic,
            parts: i.parts.clone(),
            release,
            queue: (),
            place: (),
            labels,
            urgent: urgent(kind.word(), &labels_owned),
            pinned: false,
            asked: n == ASKED && self.asking,
            pulls: Self::pulls(n, i),
            preview: Self::preview(n, i),
            unread: self.row_unread(n),
            changes_unread: self.left_out && n == CHANGES_UNREAD,
        }
    }

    /// Whether ticket `n`'s row says `unread`, in the `left_out` sample.
    pub(super) fn row_unread(&self, n: u64) -> bool {
        self.left_out && n == ROW_UNREAD
    }

    /// The open pull requests of ticket `n`: those with a preview, as the
    /// prototype's `PULLS` numbers them.
    fn pulls(n: u64, i: &Item) -> Vec<u64> {
        if PREVIEWS.iter().any(|(k, _)| *k == n) && i.state != STATE_SHIP {
            vec![n + 30]
        } else {
            Vec::new()
        }
    }

    pub(in super::super) fn tickets(&self) -> SentTickets {
        // A closed ticket leaves the open list (D15).
        let tickets = self
            .items
            .iter()
            .filter(|(n, _)| !self.closed.contains_key(n) && !self.leaves_out(**n))
            .map(|(n, i)| self.row(*n, i))
            .collect();
        SentTickets {
            factory: FACTORY,
            managed: !self.labels_only,
            generated_at: "2026-11-18T12:00:00Z",
            age: 0,
            tickets,
            left_out: self.left_out_list(),
        }
    }

    /// Whether the answers leave ticket `n` out, as one industry could not read.
    pub(super) fn leaves_out(&self, n: u64) -> bool {
        self.left_out && LEFT_OUT.iter().any(|(k, _)| *k == n)
    }

    /// An answer's `left_out` list, when the sample leaves tickets out: the
    /// key is absent otherwise, as industry sends it.
    pub(super) fn left_out_list(&self) -> Option<Vec<LeftOutRow>> {
        self.left_out.then(|| {
            LEFT_OUT
                .iter()
                .map(|&(issue, why)| LeftOutRow { issue, why })
                .collect()
        })
    }
}
