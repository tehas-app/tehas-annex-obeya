// The world's state and the presses it takes, split by the answer each
// part serves (R5, #456): the ticket view and its progress in `view`,
// the open list in `list`, the releases board in `board`, the releases
// and their plan in `releases`. The state itself, and what every part
// reads of it, stays at the root. The modules are private and each
// holds `impl` blocks of the root's `State`, so no caller changed.

mod board;
mod list;
mod releases;
mod view;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::LOGIN;
use super::data::{ALICES, EPICS, Item, STATE_QUEUE, TICKETS, append_agreed, being_built, busy};
use super::releases::PATCHES;
use super::sent::{HELD, Plugins, SentEvent};
use obeya_core::asks::{PressKind, ReportAsk};

/// Where the blueprint sample's question stands: the person's replies, the
/// press the factory has not acted on yet (its kind, an answer's word and
/// when, in ms), and when the turn a reply started began (s).
#[derive(Default)]
pub(super) struct Asked {
    pub(super) replies: Vec<String>,
    pub(super) pending: Option<(PressKind, Option<String>, i64)>,
    pub(super) turn_at: Option<i64>,
}

pub(super) struct State {
    pub(super) items: BTreeMap<u64, Item>,
    /// Each release's tickets in work order (epics' parts, not epics).
    pub(super) order: [Vec<u64>; 3],
    pub(super) news: bool,
    pub(super) generation: u64,
    /// Whether the millwright's ask on [`super::data::ASKED`] still waits for an answer.
    pub(super) asking: bool,
    /// The points people added to a ticket's text, in order.
    pub(super) points: BTreeMap<u64, Vec<String>>,
    /// A ticket's text as a person changed it, the points before it in it.
    pub(super) bodies: BTreeMap<u64, String>,
    /// A factory that plans no releases: industry answers its release
    /// routes with a 404 that says so.
    pub(super) unplanned: bool,
    /// A board answer that leaves the release presses out (D24).
    pub(super) presses_left_out: bool,
    /// Answers that leave out [`super::data::LEFT_OUT`] and list it in `left_out` (OB-66).
    pub(super) left_out: bool,
    /// The kind of release whose version bump is open: "minor" or "patch".
    pub(super) pending: Option<&'static str>,
    /// The patches released since the sample's 0.8.0.
    pub(super) patches: u64,
    /// Whether the releases roll forward on their own.
    pub(super) rolls: bool,
    /// Whether the bump pending was prepared on its own, and when (ms).
    pub(super) auto: bool,
    pub(super) prepared_at: Option<i64>,
    /// The tickets on hold, and why: the prototype's `HELD`.
    pub(super) held: BTreeMap<u64, String>,
    /// The plugin skills the factory serves.
    pub(super) plugins: Plugins,
    /// The blueprint sample's question, when that sample is on (D16).
    pub(super) asked: Option<Asked>,
    /// Whether the debug output is on (D17), and whether the person may file
    /// it as an issue.
    pub(super) experimental: bool,
    pub(super) reporter: bool,
    /// Each press made, as industry's flow keeps it: (ticket, event).
    pub(super) presses: Vec<(u64, SentEvent)>,
    /// The debug outputs filed, as they were asked.
    pub(super) filed: Vec<ReportAsk>,
    /// A factory kept by labels alone, whose tickets industry does not
    /// manage (D25): no actions and no question in a ticket's view, and
    /// every press but a log refused.
    pub(super) labels_only: bool,
    /// Whether industry could not read [`super::data::CHANGES_UNREAD`]'s pull requests.
    pub(super) changes_unread: bool,
    /// The tickets a person closed: the prototype's `CLOSED`.
    pub(super) closed: BTreeMap<u64, Closed>,
    /// Each ticket's state as its own cache holds it after a press, ahead
    /// of the sync pass that moves the list and the releases. Industry's
    /// act answers with the ticket after it, and its view shows that at
    /// once (tehas-industry #1799).
    pub(super) acted: BTreeMap<u64, String>,
    /// The comments the person wrote, by ticket, oldest first.
    pub(super) comments: BTreeMap<u64, Vec<Commented>>,
    /// Whether the next comment's answer is lost (D54): it is posted, the
    /// ticket does not show it, and the same press sent again finds it.
    pub(super) comment_lost: bool,
}

/// A comment the person wrote on a ticket.
pub(super) struct Commented {
    pub(super) text: String,
    /// When, in seconds.
    pub(super) at: i64,
    /// The key its press was made with, if any.
    pub(super) key: Option<String>,
    /// Whether the ticket shows it.
    pub(super) shown: bool,
}

/// A ticket a person closed (D15): as what, the ticket a duplicate names,
/// the note posted with it, by whom and when, in seconds.
#[derive(Clone)]
pub(super) struct Closed {
    pub(super) reason: &'static str,
    pub(super) of: Option<u64>,
    pub(super) note: String,
    pub(super) at: i64,
}

impl State {
    pub(super) fn new() -> State {
        let mut items = BTreeMap::new();
        for (n, title, state) in TICKETS {
            items.insert(
                n,
                Item {
                    title: title.to_owned(),
                    state: state.to_owned(),
                    epic: false,
                    parts: Vec::new(),
                    parent: None,
                },
            );
        }
        let mut order: [Vec<u64>; 3] = [PATCHES.to_vec(), Vec::new(), Vec::new()];
        for (rel, n, title, parts) in EPICS {
            items.insert(
                n,
                Item {
                    title: title.to_owned(),
                    state: STATE_QUEUE.to_owned(),
                    epic: true,
                    parts: parts.to_vec(),
                    parent: None,
                },
            );
            for p in parts {
                if let Some(i) = items.get_mut(p) {
                    i.parent = Some(n);
                }
            }
            order[rel].extend_from_slice(parts);
        }
        let placed: BTreeSet<u64> = order.iter().flatten().copied().collect();
        let mut loose: Vec<u64> = TICKETS
            .iter()
            .map(|t| t.0)
            .filter(|n| !placed.contains(n))
            .collect();
        loose.sort_unstable();
        order[2].extend(loose);
        State {
            items,
            order,
            news: false,
            generation: 0,
            asking: true,
            points: BTreeMap::new(),
            bodies: BTreeMap::new(),
            unplanned: false,
            presses_left_out: false,
            left_out: false,
            pending: None,
            patches: 0,
            rolls: false,
            auto: false,
            prepared_at: None,
            held: BTreeMap::from([(HELD.0, HELD.1.to_owned())]),
            plugins: Plugins::None,
            asked: None,
            experimental: false,
            reporter: true,
            presses: Vec::new(),
            filed: Vec::new(),
            labels_only: false,
            changes_unread: false,
            closed: BTreeMap::new(),
            acted: BTreeMap::new(),
            comments: BTreeMap::new(),
            comment_lost: false,
        }
    }

    /// Ticket `n` as its own cache holds it: the state a press moved it to
    /// before the sync pass, or the state the list has.
    pub(super) fn own(&self, n: u64) -> Option<Cow<'_, Item>> {
        let i = self.items.get(&n)?;
        Some(match self.acted.get(&n) {
            Some(state) => Cow::Owned(Item {
                state: state.clone(),
                ..i.clone()
            }),
            None => Cow::Borrowed(i),
        })
    }

    pub(super) fn group(&self, n: u64) -> u64 {
        self.items.get(&n).and_then(|i| i.parent).unwrap_or(n)
    }

    pub(super) fn slot_of(&self, n: u64) -> Option<usize> {
        let key = self.items.get(&n).and_then(|i| {
            if i.epic {
                i.parts.first().copied()
            } else {
                Some(n)
            }
        })?;
        self.order.iter().position(|l| l.contains(&key))
    }

    /// Why ticket `n`'s text stays as it is (A13), in industry's words, or
    /// None. Industry's `/change` and `/text` both read the synced list
    /// first, with one sentence: it is being planned or built, or a part of
    /// its epic is. Then the ticket's own state, which a press or a cycle's
    /// end moves ahead of the list; there each route has its own sentence,
    /// `own`.
    pub(super) fn text_frozen(&self, n: u64, own: impl FnOnce() -> String) -> Option<String> {
        if self.items.get(&n).is_some_and(|i| busy(&i.state)) {
            return Some(being_built(n));
        }
        // Industry looks among the epic's parts, never at the epic itself.
        let g = self.group(n);
        if let Some((k, _)) = self
            .items
            .iter()
            .find(|(_, i)| i.parent == Some(g) && busy(&i.state))
        {
            return Some(format!(
                "#{k}, a part of epic #{g}, is being blueprinted or built. \
                 The epic's tickets keep their text until that ends."
            ));
        }
        self.own(n).is_some_and(|i| busy(&i.state)).then(own)
    }

    fn author(n: u64) -> &'static str {
        if ALICES.contains(&n) || n >= 458 || n == 442 {
            LOGIN
        } else if n % 2 == 1 {
            "bea"
        } else {
            "alice"
        }
    }

    pub(super) fn body_of(&self, n: u64, i: &Item) -> String {
        let base = self
            .bodies
            .get(&n)
            .cloned()
            .unwrap_or_else(|| self.base_body(n, i));
        self.points
            .get(&n)
            .into_iter()
            .flatten()
            .fold(base, |b, p| append_agreed(&b, p))
    }

    fn base_body(&self, n: u64, i: &Item) -> String {
        match n {
            427 => "## What\n\nThe ticket wizard forgets every answer when the page reloads. Someone halfway through filing a ticket who reloads, or whose laptop sleeps and the tab is reloaded, has to start again from the first question.\n\nKeep the answers given so far, so a reload lands on the same question with the earlier answers in place.\n\n## Why\n\nSupport counted 14 people last month who started a ticket twice. Three of them gave up and wrote an email instead, which then had to be filed by hand. Long answers, such as steps to reproduce a problem, are the ones lost most often, and the ones that take longest to write again.\n\n## How it should work\n\n- Each answer is kept as soon as it is given, in the browser only.\n- A reload, or opening the wizard again in the same browser, offers to continue: “Continue where you left off” or “Start again”.\n- Filing the ticket, or pressing “Start again”, clears what was kept.\n- Answers are kept for one day at most, then cleared without asking.\n- Nothing is sent anywhere until the ticket is filed.\n\n## Done when\n\n- A reload in the middle of the wizard lands on the same question, with the earlier answers in place.\n- A filed ticket leaves nothing behind in the browser.\n- Answers older than a day are gone.\n- A second tab of the wizard does not overwrite the first one's answers.\n\n## Out of scope\n\nKeeping answers across devices, and drafts that last longer than a day. Both need an account to keep them in, which is a ticket of its own.\n\n## Notes\n\nAttachments are not kept: a file chosen before the reload has to be chosen again, and the wizard says so on the question it belongs to.".to_owned(),
            418 => "## What\n\nRate limits need to know what they count: requests per account, or per internet address.\n\n## Why\n\n#419 and #420 build on the answer.\n\n## Done when\n\nThe choice is written down and the limit uses it.".to_owned(),
            431 => "## What\n\nIndex the titles and text of tickets so search can find them by any word.\n\n## Done when\n\n- A search for a word in a ticket's text finds it.\n- The index stays up to date when a ticket changes.".to_owned(),
            425 => "## What\n\nRemove the old version of the ticket wizard. Nobody has opened it since 0.8.\n\n## Done when\n\nThe old wizard is gone and the new one works as before.".to_owned(),
            _ if i.epic => format!("## What\n\n{}, in {} pieces. Each piece is a ticket of its own.", i.title, i.parts.len()),
            _ => format!("## What\n\n{}.\n\n## Done when\n\nIt works the way it is described here.", i.title),
        }
    }

    pub(super) fn free_number(&self, from: u64) -> u64 {
        (from..)
            .find(|n| !self.items.contains_key(n))
            .unwrap_or(from)
    }
}
