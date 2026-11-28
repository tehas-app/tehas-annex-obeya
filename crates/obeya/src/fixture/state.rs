use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::data::*;
use super::releases::*;
use super::sent::*;
use super::world::*;
use super::*;
use obeya_core::answers::{self};
use obeya_core::asks::{Close, CloseReason, PressKind, ReportAsk};
use obeya_core::decide;
use obeya_core::decide::state::{BoardStage, Kind};

/// What industry's act reads a body as, from its `kind` and whether it
/// says who it is `by`: an answer is `{issue, choice, by}` (D26), and may
/// say its kind; any other press says it, and so does a close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Acted<'a> {
    Press(PressKind),
    Close,
    /// A kind that is neither, as it came; empty when none is said.
    Other(&'a str),
}

impl<'a> Acted<'a> {
    pub(super) fn of(kind: Option<&'a str>, by: bool) -> Acted<'a> {
        match kind {
            Some(Close::WORD) => Acted::Close,
            Some(k) => PressKind::of(k).map_or(Acted::Other(k), Acted::Press),
            None if by => Acted::Press(PressKind::Answer),
            None => Acted::Other(""),
        }
    }

    /// The press, when it is one.
    pub(super) fn press(self) -> Option<PressKind> {
        match self {
            Acted::Press(k) => Some(k),
            Acted::Close | Acted::Other(_) => None,
        }
    }

    pub(super) fn word(self) -> &'a str {
        match self {
            Acted::Press(k) => k.word(),
            Acted::Close => Close::WORD,
            Acted::Other(w) => w,
        }
    }
}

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
    /// Whether the millwright's ask on [`ASKED`] still waits for an answer.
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
    /// Answers that leave out [`LEFT_OUT`] and list it in `left_out` (OB-66).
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
    /// Whether industry could not read [`CHANGES_UNREAD`]'s pull requests.
    pub(super) changes_unread: bool,
    /// The tickets a person closed: the prototype's `CLOSED`.
    pub(super) closed: BTreeMap<u64, Closed>,
    /// Each ticket's state as its own cache holds it after a press, ahead
    /// of the sync pass that moves the list and the releases. Industry's
    /// act answers with the ticket after it, and its view shows that at
    /// once (tehas-industry #1799).
    pub(super) acted: BTreeMap<u64, String>,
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
                    state: "queue".to_owned(),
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

    /// Why industry lists Close off on ticket `n`, or refuses it, in its
    /// words, or None: work under way is closed once it ends, an epic once
    /// its tickets are. The prototype's `closeRefused`.
    pub(super) fn close_refused(&self, n: u64) -> Option<String> {
        let i = self.own(n)?;
        if self.closed.contains_key(&n) || (!i.epic && i.state == "ship") {
            return Some("It is closed already.".to_owned());
        }
        if !i.epic && busy(&i.state) {
            return Some(format!(
                "#{n} is being worked on. It can be closed once that ends."
            ));
        }
        let open = i
            .parts
            .iter()
            .filter(|k| {
                self.items.get(k).is_some_and(|p| p.state != "ship") && !self.closed.contains_key(k)
            })
            .count();
        match open {
            0 => None,
            1 => Some(format!("Epic #{n} has 1 open ticket. Close it first.")),
            k => Some(format!("Epic #{n} has {k} open tickets. Close them first.")),
        }
    }

    /// Ticket `n`'s flow, as industry's debug route answers it (D17): the
    /// label that made it ready, its comments whole, the presses made, the
    /// factory's turn while it plans or builds, and the state it is in now.
    /// Oldest first.
    pub(super) fn flow(&self, n: u64, now_ms: i64) -> Option<SentFlow> {
        let i = self.own(n)?;
        let i = &*i;
        let v = self.view(n, now_ms)?;
        let secs = |at: i64| obeya_core::bridge::rfc3339(at * 1000);
        let now = now_ms / 1000;
        let mut events = vec![SentEvent {
            at: secs(now - 40 * 3600),
            who: Some(Self::author(n)),
            what: SentWhat::Label {
                action: "added",
                label: "tehas:ready",
            },
        }];
        for e in v.logbook {
            if e.kind == answers::EntryKind::Opened.word() {
                continue;
            }
            events.push(SentEvent {
                at: secs(e.at),
                who: Some(e.who),
                what: SentWhat::Comment {
                    id: e.id,
                    url: e.url,
                    body: e.text,
                    by_bot: e.who == "tehas",
                },
            });
        }
        events.extend(
            self.presses
                .iter()
                .filter(|(k, _)| *k == n)
                .map(|(_, e)| e.clone()),
        );
        if matches!(i.state.as_str(), "plan" | "build") {
            let what = if i.state == "plan" { "plan" } else { "work" };
            let started = secs(now - 3600);
            events.push(SentEvent {
                at: started.clone(),
                who: None,
                what: SentWhat::Factory {
                    from: "factory_sessions",
                    plan_line: SentPlanLine {
                        id: format!("{what}-{n}-1"),
                        issue: n,
                        kind: what,
                        turn: 1,
                        started_at: started.clone(),
                    },
                    turn: 1,
                    started,
                    ended: (),
                    input: (),
                },
            });
        }
        events.push(SentEvent {
            at: secs(now),
            who: None,
            what: SentWhat::StateNow {
                state: says(kind_of(&i.state).word()),
            },
        });
        events.sort_by(|a, b| a.at.cmp(&b.at));
        Some(SentFlow {
            api: 1,
            issue: n,
            events,
            capped: false,
            unread: [],
        })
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

    pub(super) fn group(&self, n: u64) -> u64 {
        self.items.get(&n).and_then(|i| i.parent).unwrap_or(n)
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

    /// Industry's refusal of a change to ticket `n`'s text: no such ticket,
    /// or its text stays as it is (A13). Each route names its own sentence
    /// for a refusal by the ticket's own state, `own`.
    pub(super) fn text_refused(&self, n: u64, own: impl FnOnce() -> String) -> Option<Said> {
        if !self.items.contains_key(&n) {
            return Some(refused(404, "There is nothing here by that name."));
        }
        self.text_frozen(n, own).map(|why| refused(409, why))
    }

    pub(super) fn author(n: u64) -> &'static str {
        if ALICES.contains(&n) || n >= 458 || n == 442 {
            LOGIN
        } else if n % 2 == 1 {
            "bea"
        } else {
            "alice"
        }
    }

    /// The preview of the ticket's pull request, as industry reports it:
    /// none once it is merged.
    pub(super) fn preview(n: u64, i: &Item) -> Option<SentPreview> {
        PREVIEWS
            .iter()
            .find(|(k, _)| *k == n && i.state != "ship")
            .map(|(_, url)| SentPreview {
                url,
                state: decide::tickets::PREVIEW_UP,
            })
    }

    /// Ticket `n`'s pull request, as the prototype numbers it.
    pub(super) fn pull(n: u64) -> String {
        format!("https://example.com/acme/acme-web/pull/{}", n + 30)
    }

    /// Where the work stands, as industry's view has it, for a ticket ready
    /// to merge: its stages and the link to its pull request. Other stages
    /// leave it to the page.
    pub(super) fn progress(n: u64, i: &Item, now: i64) -> Option<SentProgress> {
        let what = |text: &str| SentCell::What {
            text: text.to_owned(),
        };
        // As industry's production() and planning() build them: the step's
        // or the turn's start, which the page counts up from.
        let (stages, at, tone, ask, ticks, rows) = match i.state.as_str() {
            "build" if !i.epic => (
                stages(
                    ["done", "done", "done", "now", "todo", "todo"],
                    ["", "", "", "step 6 of 11", "", ""],
                ),
                3,
                "prod",
                false,
                Some(SentTicks { at: 6, total: 11 }),
                vec![vec![
                    what("Writing the code"),
                    SentCell::Since {
                        pre: "this step ",
                        at: now - 1080,
                    },
                ]],
            ),
            "plan" if !i.epic => (
                stages(
                    ["done", "done", "now", "todo", "todo", "todo"],
                    ["", "", "turn 2", "", "", ""],
                ),
                2,
                "plan",
                false,
                None,
                vec![vec![
                    what("Drawing the blueprint"),
                    SentCell::Count {
                        pre: "turn ",
                        value: "2",
                        post: "",
                    },
                    SentCell::Since {
                        pre: "this turn ",
                        at: now - 720,
                    },
                ]],
            ),
            "ship" if !i.epic => {
                let (_, plan, prod) = TOOK.iter().find(|(k, _, _)| *k == n)?;
                (
                    stages(["done"; 6], ["", "", "", "", "merged", ""]),
                    5,
                    "ship",
                    false,
                    None,
                    vec![
                        vec![what("Shipped")],
                        vec![
                            SentCell::Took {
                                pre: "blueprint ",
                                seconds: *plan,
                            },
                            SentCell::Took {
                                pre: "production ",
                                seconds: *prod,
                            },
                        ],
                    ],
                )
            }
            "review" => (
                stages(
                    ["done", "done", "done", "done", "wait", "todo"],
                    ["", "", "", "", "waits on a person", ""],
                ),
                4,
                "review",
                true,
                None,
                vec![
                    vec![what("Waiting for a person to merge")],
                    vec![SentCell::Link {
                        pre: "",
                        href: Self::pull(n),
                        text: format!("Pull request #{}", n + 30),
                        post: "",
                    }],
                ],
            ),
            _ => return None,
        };
        Some(SentProgress {
            stages,
            detail: SentDetail {
                at,
                tone,
                ask,
                ticks,
                rows,
            },
        })
    }

    pub(super) fn row(&self, n: u64, i: &Item) -> SentRow {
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
    pub(super) fn pulls(n: u64, i: &Item) -> Vec<u64> {
        if PREVIEWS.iter().any(|(k, _)| *k == n) && i.state != "ship" {
            vec![n + 30]
        } else {
            Vec::new()
        }
    }

    pub(super) fn tickets(&self) -> SentTickets {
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

    /// The stage as industry's releases name it.
    pub(super) fn stage_of(&self, n: u64) -> BoardStage {
        match self.items.get(&n).map(|i| i.state.as_str()) {
            Some("ship") => BoardStage::Finished,
            Some(s) if busy(s) => BoardStage::Underway,
            Some("review") => BoardStage::Review,
            _ => BoardStage::Open,
        }
    }

    pub(super) fn urgent(&self, n: u64) -> bool {
        let Some(i) = self.items.get(&n) else {
            return false;
        };
        let labels: Vec<String> = if URGENT.contains(&n) {
            vec!["urgent".into()]
        } else {
            vec![]
        };
        urgent(kind_of(&i.state).word(), &labels)
    }

    /// Each release's units as a plan's board has them: the pin and each
    /// ticket's stage and urgency, nothing more.
    pub(super) fn plan_units(&self, order: &[Vec<u64>; 3]) -> [Vec<SentPlanUnit>; 3] {
        self.units(order).map(|list| {
            list.into_iter()
                .map(|u| SentPlanUnit {
                    pin: u.pin,
                    tickets: u
                        .tickets
                        .into_iter()
                        .map(|t| SentPlanTicket {
                            issue: t.issue,
                            stage: t.stage,
                            urgent: t.urgent,
                        })
                        .collect(),
                })
                .collect()
        })
    }

    /// Each release's units: an epic with its parts, or a loose ticket.
    pub(super) fn units(&self, order: &[Vec<u64>; 3]) -> [Vec<SentUnit>; 3] {
        order.each_ref().map(|list| {
            let mut seen = BTreeSet::new();
            let mut units = Vec::new();
            for n in list {
                let g = self.group(*n);
                if !seen.insert(g) {
                    continue;
                }
                let members: Vec<u64> = list
                    .iter()
                    .copied()
                    .filter(|m| self.group(*m) == g)
                    .collect();
                let tickets = members
                    .iter()
                    .map(|m| SentUnitTicket {
                        issue: *m,
                        title: self.items.get(m).map(|i| i.title.clone()),
                        stage: self.stage_of(*m).word(),
                        urgent: self.urgent(*m),
                        chosen: false,
                        unread: self.row_unread(*m),
                    })
                    .collect();
                let pin = if g == *n && self.items.get(n).is_some_and(|i| i.parent.is_none()) {
                    SentPin::Issue(*n)
                } else {
                    SentPin::Epic(g)
                };
                units.push(SentUnit {
                    pin,
                    title: self.items.get(&g).map(|i| i.title.clone()),
                    fixed: members
                        .iter()
                        .any(|m| self.stage_of(*m) != BoardStage::Open),
                    frozen: members
                        .iter()
                        .any(|m| self.stage_of(*m) == BoardStage::Underway),
                    urgent: members.iter().any(|m| self.urgent(*m)),
                    pinned: false,
                    tickets,
                });
            }
            units
        })
    }

    pub(super) fn basis(&self) -> String {
        let text = format!(
            "{:?}{:?}",
            self.order,
            self.items
                .iter()
                .map(|(n, i)| (n, i.state.clone()))
                .collect::<Vec<_>>()
        );
        obeya_core::digest::hex(&obeya_core::digest::sha256(text.as_bytes()))[..16].to_owned()
    }

    pub(super) fn board(&self) -> SentBoard {
        let order = self
            .order
            .clone()
            .map(|list| list.into_iter().filter(|n| !self.leaves_out(*n)).collect());
        let slots = RELEASES
            .iter()
            .zip(self.units(&order))
            .enumerate()
            .map(|(k, ((slot, title, version, number), units))| {
                let open = order[k]
                    .iter()
                    .filter(|n| self.stage_of(**n) != BoardStage::Finished)
                    .count();
                SentSlot {
                    slot: slot.word(),
                    number: *number,
                    title,
                    version,
                    open,
                    cap: (k == NEXT).then_some(CAP),
                    units,
                }
            })
            .collect();
        SentBoard {
            slots,
            basis: self.basis(),
            generated_at: "2026-11-18T12:00:00Z",
            release: (!self.presses_left_out).then(|| SentOffers {
                minor: self.offer("minor"),
                patch: self.offer("patch"),
            }),
            left_out: self.left_out_list(),
        }
    }

    /// What release `kind` makes now: `X.Y.Z`.
    pub(super) fn version(&self, kind: &str) -> String {
        if kind == "patch" {
            format!("{}.{}", RELEASES[0].2, self.patches + 1)
        } else {
            format!("{}.0", RELEASES[NEXT].2)
        }
    }

    /// Whether release `kind` can be prepared now, as industry's
    /// `milestones::offers` says: no bump pending, and for a minor no open
    /// ticket in next.
    pub(super) fn can_prepare(&self, kind: &str) -> Result<(), String> {
        if self.pending.is_some() {
            return Err(WAITS.to_owned());
        }
        let open = self.order[NEXT]
            .iter()
            .filter(|n| self.stage_of(**n) != BoardStage::Finished)
            .count();
        if kind == "minor" && open > 0 {
            return Err(open_said(open, RELEASES[NEXT].2));
        }
        Ok(())
    }

    /// Whether release `kind` can be released now: its bump is the one
    /// pending, and its checks pass.
    pub(super) fn can_release(&self, kind: &str) -> Result<(), &'static str> {
        match self.pending {
            Some(k) if k == kind => Ok(()),
            Some(_) => Err(OTHER_WAITS),
            None => Err(PREPARE_FIRST),
        }
    }

    /// The changelog of a prepared `kind`: for a patch the sample's, for a
    /// minor next's finished tickets.
    pub(super) fn changes(&self, kind: &str) -> Vec<SentChange> {
        let change = |issue: u64, kind| SentChange {
            issue,
            title: self.items.get(&issue).map(|i| i.title.clone()),
            kind,
        };
        if kind == "patch" {
            return PATCH_CHANGES.iter().map(|(n, k)| change(*n, k)).collect();
        }
        self.order[NEXT]
            .iter()
            .filter(|n| self.stage_of(**n) == BoardStage::Finished)
            .map(|n| change(*n, "feature"))
            .collect()
    }

    /// The release of `kind`: current for a patch, next for a minor.
    pub(super) fn slot_for(kind: &str) -> usize {
        if kind == "patch" { 0 } else { NEXT }
    }

    /// The open tickets of release `k`.
    pub(super) fn open_in(&self, k: usize) -> usize {
        self.order[k]
            .iter()
            .filter(|n| self.stage_of(**n) != BoardStage::Finished)
            .count()
    }

    /// What keeps release `kind` from being done, as industry's
    /// `release::NotYet` says it, or None when it is done.
    pub(super) fn not_yet(&self, kind: &str) -> Option<String> {
        let k = Self::slot_for(kind);
        let (open, all) = (self.open_in(k), self.order[k].len());
        if open > 0 {
            return Some(open_said(open, RELEASES[k].2));
        }
        if kind == "patch" {
            return (self.patches > 0 || all == 0).then(|| NOTHING_CLOSED.to_owned());
        }
        (all == 0).then(|| format!("{} holds no finished ticket yet.", RELEASES[k].2))
    }

    /// Release `kind`'s roll as industry sends it (`milestones::offers`).
    pub(super) fn roll(&self, kind: &str) -> SentRoll {
        let roll = |state, at, why, auto| SentRoll {
            mode: "prepare",
            state,
            at,
            why,
            auto,
        };
        if !self.rolls {
            return SentRoll {
                mode: "off",
                ..roll("off", None, Some(ROLL_OFF.to_owned()), false)
            };
        }
        if self.pending == Some(kind) {
            let at = self.prepared_at.map(obeya_core::bridge::rfc3339);
            return roll("prepared", at, None, self.auto);
        }
        let why = if self.pending.is_some() {
            Some(OTHER_WAITS.to_owned())
        } else {
            self.can_prepare(kind)
                .err()
                .or_else(|| self.not_yet(kind))
                .or_else(|| {
                    (kind == "minor" && self.not_yet("patch").is_none())
                        .then(|| PATCH_FIRST.to_owned())
                })
        };
        match why {
            Some(why) => roll("waiting", None, Some(why), false),
            None => roll("due", None, None, false),
        }
    }

    /// Release `kind` as industry offers it on the board.
    pub(super) fn offer(&self, kind: &str) -> SentOffer {
        let can = |r: Result<(), String>| SentCan {
            can: r.is_ok(),
            why: r.err(),
        };
        let prepared = self.pending == Some(kind);
        SentOffer {
            version: self.version(kind),
            state: if prepared { "prepared" } else { "none" },
            prepare: can(self.can_prepare(kind)),
            release: can(self.can_release(kind).map_err(str::to_owned)),
            pull: prepared.then(Self::bump),
            changes: if prepared {
                self.changes(kind)
            } else {
                Vec::new()
            },
            notes: (prepared && kind == "patch").then_some(PATCH_NOTES),
            uat: prepared.then_some(SentUat {
                url: BUMP_UAT,
                state: "serving",
            }),
            roll: self.roll(kind),
        }
    }

    pub(super) fn bump() -> SentBump {
        SentBump {
            number: BUMP,
            url: format!("https://example.com/acme/acme-web/pull/{BUMP}"),
        }
    }

    /// Auto release, the prototype's rules (the same as industry's
    /// `queue::release::auto`): it deals into next only. What is in current
    /// stays, and nothing is put there. In next and the backlog, work under
    /// way and finished stays; the rest move as units, urgent ones first,
    /// to next while it has room for ten open tickets, else to the backlog.
    pub(super) fn auto(&self) -> [Vec<u64>; 3] {
        let state = |n: u64| {
            self.items
                .get(&n)
                .map_or("queue".to_owned(), |i| i.state.clone())
        };
        let movable: Vec<u64> = self.order[NEXT..].iter().flatten().copied().collect();
        let fixed_group: BTreeSet<u64> = movable
            .iter()
            .filter(|n| busy(&state(**n)) || matches!(state(**n).as_str(), "review" | "ship"))
            .map(|n| self.group(*n))
            .collect();
        let fixed: Vec<Vec<u64>> = self
            .order
            .iter()
            .map(|l| {
                l.iter()
                    .copied()
                    .filter(|n| fixed_group.contains(&self.group(*n)))
                    .collect()
            })
            .collect();
        let mut units: Vec<Vec<u64>> = Vec::new();
        let mut keys: Vec<u64> = Vec::new();
        for n in &movable {
            let g = self.group(*n);
            if fixed_group.contains(&g) {
                continue;
            }
            match keys.iter().position(|k| *k == g) {
                Some(i) => units[i].push(*n),
                None => {
                    keys.push(g);
                    units.push(vec![*n]);
                }
            }
        }
        let load = fixed[NEXT].iter().filter(|n| state(**n) != "ship").count();
        let mut next: Vec<u64> = Vec::new();
        let fits = |next: &[u64], u: &[u64]| {
            let used = load + next.len();
            used + u.len() <= CAP || used == 0
        };
        let (mut front, mut back): (Vec<u64>, Vec<u64>) = (Vec::new(), Vec::new());
        for u in units.iter().filter(|u| u.iter().any(|n| self.urgent(*n))) {
            if fits(&next, u) {
                next.extend(u);
            } else {
                front.extend(u);
            }
        }
        for u in units.iter().filter(|u| !u.iter().any(|n| self.urgent(*n))) {
            if fits(&next, u) {
                next.extend(u);
            } else {
                back.extend(u);
            }
        }
        let dealt: [Vec<u64>; 3] = [Vec::new(), next, front.into_iter().chain(back).collect()];
        let mut result: [Vec<u64>; 3] = [self.order[0].clone(), Vec::new(), Vec::new()];
        for k in NEXT..3 {
            let busy = fixed[k].iter().copied().filter(|n| state(*n) != "ship");
            let done: Vec<u64> = fixed[k]
                .iter()
                .copied()
                .filter(|n| state(*n) == "ship")
                .collect();
            result[k] = busy.chain(dealt[k].iter().copied()).chain(done).collect();
        }
        result
    }

    pub(super) fn moves(&self, to: &[Vec<u64>; 3]) -> (Vec<SentMove>, usize, usize) {
        let mut moves = Vec::new();
        let mut seen = BTreeSet::new();
        let (mut moved, mut urgent) = (0, 0);
        for (k, list) in to.iter().enumerate() {
            for n in list {
                let from = self.order.iter().position(|l| l.contains(n)).unwrap_or(k);
                if from == k {
                    continue;
                }
                moved += 1;
                if self.urgent(*n) {
                    urgent += 1;
                }
                let g = self.group(*n);
                if seen.insert(g) {
                    let count = list.iter().filter(|m| self.group(**m) == g).count();
                    let pin = if g == *n {
                        SentPin::Issue(*n)
                    } else {
                        SentPin::Epic(g)
                    };
                    moves.push(SentMove {
                        pin,
                        from: RELEASES[from].0.word(),
                        to: RELEASES[k].0.word(),
                        tickets: count,
                        urgent: list.iter().any(|m| self.group(*m) == g && self.urgent(*m)),
                    });
                }
            }
        }
        (moves, moved, urgent)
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

    pub(super) fn base_body(&self, n: u64, i: &Item) -> String {
        match n {
            427 => "## What\n\nThe ticket wizard forgets every answer when the page reloads. Someone halfway through filing a ticket who reloads, or whose laptop sleeps and the tab is reloaded, has to start again from the first question.\n\nKeep the answers given so far, so a reload lands on the same question with the earlier answers in place.\n\n## Why\n\nSupport counted 14 people last month who started a ticket twice. Three of them gave up and wrote an email instead, which then had to be filed by hand. Long answers, such as steps to reproduce a problem, are the ones lost most often, and the ones that take longest to write again.\n\n## How it should work\n\n- Each answer is kept as soon as it is given, in the browser only.\n- A reload, or opening the wizard again in the same browser, offers to continue: “Continue where you left off” or “Start again”.\n- Filing the ticket, or pressing “Start again”, clears what was kept.\n- Answers are kept for one day at most, then cleared without asking.\n- Nothing is sent anywhere until the ticket is filed.\n\n## Done when\n\n- A reload in the middle of the wizard lands on the same question, with the earlier answers in place.\n- A filed ticket leaves nothing behind in the browser.\n- Answers older than a day are gone.\n- A second tab of the wizard does not overwrite the first one's answers.\n\n## Out of scope\n\nKeeping answers across devices, and drafts that last longer than a day. Both need an account to keep them in, which is a ticket of its own.\n\n## Notes\n\nAttachments are not kept: a file chosen before the reload has to be chosen again, and the wizard says so on the question it belongs to.".to_owned(),
            418 => "## What\n\nRate limits need to know what they count: requests per account, or per internet address.\n\n## Why\n\n#419 and #420 build on the answer.\n\n## Done when\n\nThe choice is written down and the limit uses it.".to_owned(),
            431 => "## What\n\nIndex the titles and text of tickets so search can find them by any word.\n\n## Done when\n\n- A search for a word in a ticket's text finds it.\n- The index stays up to date when a ticket changes.".to_owned(),
            425 => "## What\n\nRemove the old version of the ticket wizard. Nobody has opened it since 0.8.\n\n## Done when\n\nThe old wizard is gone and the new one works as before.".to_owned(),
            _ if i.epic => format!("## What\n\n{}, in {} pieces. Each piece is a ticket of its own.", i.title, i.parts.len()),
            _ => format!("## What\n\n{}.\n\n## Done when\n\nIt works the way it is described here.", i.title),
        }
    }

    pub(super) fn view(&self, n: u64, now_ms: i64) -> Option<SentView> {
        let i = self.own(n)?;
        let i = &*i;
        let kind = kind_of(&i.state);
        let frozen = decide::state::own_frozen(&obeya_kind(&i.state));
        let mut actions = Vec::new();
        let closed = self.closed.get(&n);
        match if closed.is_some() {
            "closed"
        } else {
            i.state.as_str()
        } {
            "stop" => actions.push(rule(PressKind::Retry, "Try again", true, None)),
            "approve" => actions.push(rule(PressKind::Start, "Approve", true, None)),
            "queue" => actions.push(rule(PressKind::Top, "Move to the front", true, None)),
            _ => {}
        }
        if !i.epic && i.state != "ship" && closed.is_none() {
            let why =
                frozen.then_some("Work in progress is never pulled from the production line.");
            if self.held.contains_key(&n) {
                actions.push(rule(PressKind::Release, "Lift the hold", !frozen, why));
            } else {
                actions.push(rule(PressKind::Hold, "Hold", !frozen, why));
            }
        }
        // Close, last, unless closed already (D15).
        if closed.is_none() && (i.epic || i.state != "ship") {
            let why = self.close_refused(n);
            actions.push(SentAction {
                kind: Close::WORD,
                text: "Close",
                enabled: why.is_none(),
                why,
                reasons: Some(CloseReason::WORDS),
            });
        }
        // A factory kept by labels alone lists no press and asks nothing
        // (D25), as industry's `ticket_chat::view` does.
        if self.labels_only {
            actions.clear();
        }
        let question =
            (i.state == "ask" && closed.is_none() && !self.labels_only).then(|| SentQuestion {
                answers: vec![
                    SentChoice {
                        label: "Per account",
                        choice: "option:1",
                    },
                    SentChoice {
                        label: "Per internet address",
                        choice: "option:2",
                    },
                ],
                why: (),
            });
        let comments: Vec<(&'static str, i64, &'static str)> = match n {
            418 => vec![(
                "tehas",
                30,
                "The plan has one open question: should a limit count per account or per internet address? Work on #419 and #420 waits for the answer.",
            )],
            431 => vec![
                ("tehas", 26, "Plan agreed. Building in 11 steps."),
                (
                    "tehas",
                    1,
                    "Paused at step 10: one check took longer than allowed. The change itself passed review.",
                ),
            ],
            425 => vec![
                (
                    "bea",
                    76,
                    "Checked the numbers: no visits to the old wizard in two months. Good to remove.",
                ),
                ("tehas", 70, "Ready to start. Waiting for a go-ahead."),
            ],
            427 => vec![
                ("tehas", 20, "Plan agreed. Building in 11 steps."),
                (
                    "alice",
                    18,
                    "Thanks. Please keep the answers for a day at most.",
                ),
            ],
            _ => vec![],
        };
        let now = now_ms / 1000;
        let issue = format!("https://example.com/acme/acme-web/issues/{n}");
        // Industry's logbook starts with the issue as it was opened, by whom.
        let opened = entry(
            "opened".to_owned(),
            now - 40 * 3600,
            Self::author(n),
            answers::EntryKind::Opened.word(),
            i.title.clone(),
            issue.clone(),
        );
        let mut logbook: Vec<SentEntry> = std::iter::once(opened)
            .chain(comments.iter().enumerate().map(|(k, (who, hours, text))| {
                entry(
                    format!("c{k}"),
                    now - hours * 3600,
                    who,
                    "",
                    (*text).to_owned(),
                    format!("{issue}#c{k}"),
                )
            }))
            .collect();
        // The sample plugin answered #418's question as the factory's bot
        // (D34): its answer has a `how` and a `plugin` Obeya does not read,
        // and the question stays open to the person.
        if self.plugins == Plugins::Sample && n == 418 {
            logbook.push(SentEntry {
                answered: Some(SentAnswered {
                    how: "plugin",
                    by: "tehas",
                    plugin: SentPlugin {
                        name: "spec-interview",
                        commit: PLUGIN_COMMIT,
                    },
                }),
                ..entry(
                    "c-plugin".to_owned(),
                    now - 10 * 3600,
                    "tehas",
                    "answer",
                    "Per account.".to_owned(),
                    format!("{issue}#c-plugin"),
                )
            });
        }
        // The closing (D15): the one comment industry posts as the person,
        // "Duplicate of #m." first for a duplicate, then the note, then who
        // closed it and how; then the closing itself, as industry is asked
        // to send it: who, as what, and the ticket a duplicate duplicates.
        if let Some(c) = closed {
            let dup = c.of.map(|m| format!("Duplicate of #{m}."));
            let by = format!("{LOGIN} closed this {}.", industry_how(c.reason, c.of));
            let text: Vec<&str> = [dup.as_deref(), Some(c.note.as_str()), Some(by.as_str())]
                .into_iter()
                .flatten()
                .filter(|t| !t.is_empty())
                .collect();
            logbook.push(entry(
                "closing".to_owned(),
                c.at,
                LOGIN,
                "",
                text.join("\n\n"),
                format!("{issue}#closing"),
            ));
            logbook.push(SentEntry {
                closing: Some(SentClosing {
                    reason: c.reason,
                    of: c.of,
                }),
                ..entry(
                    "closed".to_owned(),
                    c.at,
                    LOGIN,
                    answers::EntryKind::Closed.word(),
                    String::new(),
                    issue.clone(),
                )
            });
        }
        let mut v = SentView {
            factory: FACTORY,
            issue: n,
            title: i.title.clone(),
            url: issue,
            you: LOGIN,
            managed: !self.labels_only,
            state: state_of(if closed.is_some() { &Kind::Done } else { &kind }),
            lock: (frozen && closed.is_none())
                .then_some("The factory is working on it. Comments wait until it stops."),
            waits: (),
            question,
            stop: (),
            actions,
            chat: [],
            logbook,
            assistant: SentAssistant {
                on: false,
                thinking: false,
            },
            progress: Self::progress(n, i, now),
            text: self.body_of(n, i),
            walk: SentWalk {
                may_withdraw: false,
                may_change: true,
            },
            millwright: self.millwright(n),
            preview: Self::preview(n, i),
            pending: None,
            // Industry 2.0 (#1715): true only when a ticket's closing pull
            // requests could not be read whole; the fixture reads them all,
            // unless the sample says industry could not (OB-80), and then
            // none is drawn.
            changes_unread: self.changes_unread && n == CHANGES_UNREAD,
            said: None,
        };
        if v.changes_unread
            && let Some(progress) = &mut v.progress
        {
            progress
                .detail
                .rows
                .retain(|cells| !cells.iter().any(|c| matches!(c, SentCell::Link { .. })));
        }
        if n == BLUEPRINTED
            && let Some(a) = &self.asked
        {
            Self::blueprinted(&mut v, a, &i.state, now_ms);
        }
        Some(v)
    }

    /// The blueprint sample's ticket as industry shows it (D16, D26): its
    /// question's answers while it waits, an answer waiting among them;
    /// Reply to the planner while it waits; the question and the person's
    /// replies among its comments; the press the factory has not acted on
    /// yet.
    pub(super) fn blueprinted(v: &mut SentView, a: &Asked, state: &str, now_ms: i64) {
        let now = now_ms / 1000;
        let asks = state == "ask";
        v.question = asks.then(|| SentQuestion {
            answers: BP_ANSWERS
                .iter()
                .map(|&(label, choice)| SentChoice { label, choice })
                .collect(),
            why: (),
        });
        // The oracle's row: industry's disabled start is left out, so Reply
        // to the planner keeps its place beside the answers.
        if asks {
            v.actions
                .push(rule(PressKind::Reply, decide::presses::REPLY, true, None));
        }
        // While the question waits, the blueprint stage waits on the person,
        // as the prototype's strip has it, and the box says what it waits for.
        if asks {
            v.progress = Some(SentProgress {
                stages: stages(
                    ["done", "done", "wait", "todo", "todo", "todo"],
                    ["", "", &format!("waits on @{LOGIN}"), "", "", ""],
                ),
                detail: SentDetail {
                    at: 2,
                    tone: "review",
                    ask: true,
                    ticks: None,
                    rows: vec![vec![
                        SentCell::What {
                            text: "Waiting on an answer".to_owned(),
                        },
                        SentCell::Text {
                            text: format!(
                                "the blueprint has one question for @{LOGIN}, in the chat below"
                            ),
                        },
                    ]],
                },
            });
        }
        let url = format!("https://example.com/acme/acme-web/issues/{BLUEPRINTED}");
        let entry = |id: String, at, who, kind, text| {
            let at_url = format!("{url}#{id}");
            entry(id, at, who, kind, text, at_url)
        };
        v.logbook.push(entry(
            "q1".to_owned(),
            now - 2 * 3600,
            "tehas",
            answers::EntryKind::Question.word(),
            bp_question(),
        ));
        for (k, r) in a.replies.iter().enumerate() {
            v.logbook
                .push(entry(format!("r{k}"), now - 60, LOGIN, "", r.clone()));
        }
        if let Some((kind, choice, at)) = &a.pending {
            let stale = now_ms - at >= decide::presses::PENDING_STALE_MS;
            v.pending = Some(SentPending {
                kind: kind.word(),
                choice: choice.clone(),
                by: LOGIN,
                at: at / 1000,
                stale,
            });
        }
        // The turn a reply started began when the factory took it up.
        if state == "plan"
            && let Some(at) = a.turn_at
            && let Some(SentCell::Since { at: since, .. }) = v
                .progress
                .as_mut()
                .and_then(|p| p.detail.rows.first_mut())
                .and_then(|row| row.get_mut(2))
        {
            *since = at;
        }
    }

    pub(super) fn millwright(&self, n: u64) -> SentMillwright {
        if n != ASKED {
            return SentMillwright {
                ask: None,
                acts: Vec::new(),
            };
        }
        let ask = self.asking.then_some(SentAsk {
            question: ASK_QUESTION,
            options: ASK_OPTIONS,
            answers: Some(true),
        });
        SentMillwright {
            ask,
            acts: vec![SentAct {
                what: ASK_ACT,
                at: (),
            }],
        }
    }

    pub(super) fn free_number(&self, from: u64) -> u64 {
        (from..)
            .find(|n| !self.items.contains_key(n))
            .unwrap_or(from)
    }
}
