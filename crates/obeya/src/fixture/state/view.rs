// The ticket view and its progress: what the view route answers, the
// flow the debug route answers, and the pieces both read of the state.

use super::super::data::{
    ASK_ACT, ASK_OPTIONS, ASK_QUESTION, ASKED, BLUEPRINTED, BP_ANSWERS, CHANGES_UNREAD, Item,
    PLUGIN_COMMIT, PREVIEWS, STATE_APPROVE, STATE_ASK, STATE_BUILD, STATE_PLAN, STATE_QUEUE,
    STATE_REVIEW, STATE_SHIP, STATE_STOP, TOOK, bp_question, busy, kind_of, obeya_kind, says,
    state_of,
};
use super::super::sent::{
    COMMENTS_WAIT, Plugins, SentAct, SentAction, SentAnswered, SentAsk, SentAssistant, SentCell,
    SentChoice, SentClosing, SentDetail, SentEntry, SentEvent, SentFlow, SentMillwright,
    SentPending, SentPlanLine, SentPlugin, SentPreview, SentProgress, SentQuestion, SentTicks,
    SentView, SentWalk, SentWhat, entry, industry_how, rule, stages,
};
use super::super::{FACTORY, LOGIN};
use super::State;
use obeya_core::answers::{self};
use obeya_core::asks::{Close, CloseReason, PressKind};
use obeya_core::decide;
use obeya_core::decide::state::Kind;

impl State {
    /// Why industry lists Close off on ticket `n`, or refuses it, in its
    /// words, or None: work under way is closed once it ends, an epic once
    /// its tickets are. The prototype's `closeRefused`.
    pub(in super::super) fn close_refused(&self, n: u64) -> Option<String> {
        let i = self.own(n)?;
        if self.closed.contains_key(&n) || (!i.epic && i.state == STATE_SHIP) {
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
                self.items.get(k).is_some_and(|p| p.state != STATE_SHIP)
                    && !self.closed.contains_key(k)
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
    pub(in super::super) fn flow(&self, n: u64, now_ms: i64) -> Option<SentFlow> {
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
        if matches!(i.state.as_str(), STATE_PLAN | STATE_BUILD) {
            let what = if i.state == STATE_PLAN {
                "plan"
            } else {
                "work"
            };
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

    /// The preview of the ticket's pull request, as industry reports it:
    /// none once it is merged.
    pub(super) fn preview(n: u64, i: &Item) -> Option<SentPreview> {
        PREVIEWS
            .iter()
            .find(|(k, _)| *k == n && i.state != STATE_SHIP)
            .map(|(_, url)| SentPreview {
                url,
                state: decide::tickets::PREVIEW_UP,
            })
    }

    /// Ticket `n`'s pull request, as the prototype numbers it.
    fn pull(n: u64) -> String {
        format!("https://example.com/acme/acme-web/pull/{}", n + 30)
    }

    /// Where the work stands, as industry's view has it, for a ticket ready
    /// to merge: its stages and the link to its pull request. Other stages
    /// leave it to the page.
    fn progress(n: u64, i: &Item, now: i64) -> Option<SentProgress> {
        let what = |text: &str| SentCell::What {
            text: text.to_owned(),
        };
        // As industry's production() and planning() build them: the step's
        // or the turn's start, which the page counts up from.
        let (stages, at, tone, ask, ticks, rows) = match i.state.as_str() {
            STATE_BUILD if !i.epic => (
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
            STATE_PLAN if !i.epic => (
                stages(
                    ["done", "done", "now", "todo", "todo", "todo"],
                    ["", "", "turn 2", "", "", ""],
                ),
                2,
                STATE_PLAN,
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
            STATE_SHIP if !i.epic => {
                let (_, plan, prod) = TOOK.iter().find(|(k, _, _)| *k == n)?;
                (
                    stages(["done"; 6], ["", "", "", "", "merged", ""]),
                    5,
                    STATE_SHIP,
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
            STATE_REVIEW => (
                stages(
                    ["done", "done", "done", "done", "wait", "todo"],
                    ["", "", "", "", "waits on a person", ""],
                ),
                4,
                STATE_REVIEW,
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

    pub(in super::super) fn view(&self, n: u64, now_ms: i64) -> Option<SentView> {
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
            STATE_STOP => actions.push(rule(PressKind::Retry, "Try again", true, None)),
            STATE_APPROVE => actions.push(rule(PressKind::Start, "Approve", true, None)),
            STATE_QUEUE => actions.push(rule(PressKind::Top, "Move to the front", true, None)),
            _ => {}
        }
        if !i.epic && i.state != STATE_SHIP && closed.is_none() {
            let why = frozen.then_some(decide::frozen::NEVER_PULLED);
            if self.held.contains_key(&n) {
                actions.push(rule(PressKind::Release, "Lift the hold", !frozen, why));
            } else {
                actions.push(rule(PressKind::Hold, "Hold", !frozen, why));
            }
        }
        // Close, last, unless closed already (D15).
        if closed.is_none() && (i.epic || i.state != STATE_SHIP) {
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
            (i.state == STATE_ASK && closed.is_none() && !self.labels_only).then(|| SentQuestion {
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
        // What the person wrote on it, each once (D54).
        for (k, c) in self.comments.get(&n).into_iter().flatten().enumerate() {
            if c.shown {
                logbook.push(entry(
                    format!("p{k}"),
                    c.at,
                    LOGIN,
                    "",
                    c.text.clone(),
                    format!("{issue}#new"),
                ));
            }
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
            lock: (frozen && closed.is_none()).then_some(COMMENTS_WAIT),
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
    fn blueprinted(v: &mut SentView, a: &super::Asked, state: &str, now_ms: i64) {
        let now = now_ms / 1000;
        let asks = state == STATE_ASK;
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
                    tone: STATE_REVIEW,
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
        if state == STATE_PLAN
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

    fn millwright(&self, n: u64) -> SentMillwright {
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
}
