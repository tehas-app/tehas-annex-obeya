use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tokio::sync::{broadcast, mpsc, watch};

use super::data::{
    ANSWER_SENT, ASK_OPTIONS, ASK_QUESTION, ASKED, BLUEPRINTED, BP_ANSWERS, Blueprint, Item, NEWS,
    NOTHING_WAITS, OWN_RUNS, PHASE, PHASED, REPLY_TAKEN, Rolling, STALE_AGO, STALE_REPLY,
    STATE_APPROVE, STATE_ASK, STATE_BUILD, STATE_PLAN, STATE_QUEUE, STATE_REVIEW, STATE_STOP,
    SYNC_PASS, Sample, being_built, busy, refused_why,
};
use super::model::seed;
use super::releases::{MOVED_ON, RELEASES, ROLLED_AGO, gained_said};
use super::sent::{
    Act, ActBody, Acted, COMMENTS_WAIT, HELD_REFUSED, LABELS_ONLY, Plugins, REPORT_REPO,
    SentAccess, SentAdded, SentApplied, SentAsk, SentChanged, SentEvent, SentFiled, SentIssue,
    SentLogin, SentMayReport, SentNoRun, SentPlaced, SentPlan, SentPlanBoard, SentPlanned,
    SentRefusal, SentRefusedBoard, SentRelease, SentReported, SentRun, SentSaid, SentSession,
    SentSignedOut, SentSkills, SentStepped, SentUrl, SentView, SentWhat, SentWrote, industry_how,
    sample_skills, wire,
};
use super::state::{Asked, Closed, Commented, State};
use super::{CHOICE, FACTORY, FILING, LOGIN, MOVES_AFTER, NEXT, PLAN, PRESS};
use crate::web::Fixture;
use obeya_adapters::industry::read::{self, NO_RELEASES};
use obeya_core::answers::{
    self, Access, AccountSaid, Answered, Applied, Board, Changed, Comment, Console, Flow, Hint, Me,
    Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken, TextAdded,
    Ticket, Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CloseReason, CommentAsk, FileAsk, MoveAsk, Place, Press, PressKind,
    ReleaseKind, ReportAsk,
};
use obeya_core::decide;
use obeya_core::decide::releases::Slot;
use obeya_core::outcomes::{Down, Fail};
use obeya_port::Fut;
use obeya_port::industry::{Industry, On};
use obeya_port::memory::Memory;
use obeya_port::store::Store;

pub struct World {
    state: Mutex<State>,
    events: broadcast::Sender<Hint>,
    generation: AtomicU64,
    /// The last answer given to the port: its status and its body's bytes,
    /// as industry would send them.
    last: Mutex<Option<(u16, Vec<u8>)>>,
    /// Whether the person's chats cannot be searched in this world, as when
    /// memory fails (`{"search": "unread"}`).
    pub(super) search_down: AtomicBool,
    /// Whether industry refuses the releases with a 409 whose body is the
    /// board beside its error (`{"board": "refused"}`, OB-107): a refusal
    /// that must not be read as a board (A10). For `/status` only: the
    /// built board then reads as unreadable and the tickets have no places,
    /// which the prototype does not show, so no scenario opens the board
    /// under it.
    board_refused: AtomicBool,
    /// Until when, in the world's milliseconds, industry's stream cannot be
    /// reached (`{"lost": ms}`); and what ends the stream open at the time.
    lost_until: AtomicI64,
    /// Whether, until then, each ask opens the stream, sends the queue as
    /// industry does on each open, and drops it at once (`"flap": true`,
    /// OB-98), rather than being refused.
    flap: AtomicBool,
    cut: watch::Sender<u64>,
    /// Whether industry's releases cannot be read in this world, though its
    /// tickets can (`{"releases": "unread"}`, OB-57).
    releases_down: AtomicBool,
    /// The world's time in milliseconds: the wall clock, or the one
    /// `with_clock` hands it, so tests can set it beside App's.
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
}

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

impl World {
    pub fn new() -> World {
        World {
            state: Mutex::new(State::new()),
            events: broadcast::channel(64).0,
            generation: AtomicU64::new(0),
            last: Mutex::new(None),
            search_down: AtomicBool::new(false),
            board_refused: AtomicBool::new(false),
            lost_until: AtomicI64::new(0),
            flap: AtomicBool::new(false),
            cut: watch::Sender::new(0),
            releases_down: AtomicBool::new(false),
            clock: Box::new(crate::clock::now_ms),
        }
    }

    /// The world with `f` as its clock, as `App::with_clock`.
    pub fn with_clock(mut self, f: impl Fn() -> i64 + Send + Sync + 'static) -> World {
        self.clock = Box::new(f);
        self
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Whether a search of the person's chats fails in this world.
    pub fn set_search_down(&self, down: bool) {
        self.search_down.store(down, Ordering::Relaxed);
    }

    /// Whether industry refuses the releases with the board in its no.
    pub fn set_board_refused(&self, refused: bool) {
        self.board_refused.store(refused, Ordering::Relaxed);
    }

    /// Whether industry's releases cannot be read in this world.
    pub fn set_releases_down(&self, down: bool) {
        self.releases_down.store(down, Ordering::Relaxed);
    }

    /// Industry's stream out of reach for `ms` from now, by the world's
    /// clock: the stream open now ends, and every ask of it until then is
    /// refused, or, with `flap`, opened and dropped at once. Zero is never.
    fn lose_stream(&self, ms: i64, flap: bool) {
        let until = if ms > 0 { self.now() + ms } else { 0 };
        self.lost_until.store(until, Ordering::Relaxed);
        self.flap.store(flap, Ordering::Relaxed);
        if ms > 0 {
            self.cut.send_modify(|n| *n += 1);
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Turns the debug output on or off, and whether the person may file it.
    pub fn set_debug(&self, on: bool, reporter: bool) {
        let mut s = self.lock();
        s.experimental = on;
        s.reporter = reporter;
    }

    /// The status and the body of the last answer the port read, as
    /// industry would have sent them. For tests that hold them to
    /// industry's samples.
    pub fn last_answer(&self) -> Option<(u16, Vec<u8>)> {
        self.last.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The debug outputs filed so far, as they were asked. For tests.
    pub fn filed(&self) -> Vec<ReportAsk> {
        self.lock().filed.clone()
    }

    /// A press on ticket `n` that industry answered, kept for its flow.
    fn pressed(&self, n: u64, press: &ActBody, answer: &Said) {
        let at = obeya_core::bridge::rfc3339(self.now());
        let kind = press.acted();
        let words = match (kind.press(), press.choice.is()) {
            (Some(PressKind::Answer), Some(c)) => format!("{LOGIN} answered: {c}"),
            (Some(PressKind::Reply), _) => press.text.is().cloned().unwrap_or_default(),
            _ => format!("{LOGIN} pressed {}", kind.word()),
        };
        let url = format!("https://example.com/acme/acme-web/issues/{n}");
        // An answer writes nothing on the tracker (D26).
        let wrote = (answer.ok() && kind.press() != Some(PressKind::Answer)).then_some(SentWrote {
            what: "comment",
            url,
        });
        let refused = answer.error.clone();
        self.lock().presses.push((
            n,
            SentEvent {
                at,
                who: Some(LOGIN),
                what: SentWhat::Press {
                    press_kind: (),
                    choice: (),
                    words,
                    wrote,
                    refused,
                },
            },
        ));
    }

    /// A fresh world: the sample data again, and nothing scheduled, playing
    /// `sample`, `now` (ms) being when it is reset.
    pub fn reset(&self, sample: Sample, now: i64) {
        let Sample {
            unplanned,
            presses,
            changes,
            managed,
            rolling,
            plugins,
            blueprint,
            left_out,
        } = sample;
        let g = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let mut s = self.lock();
        *s = State::new();
        s.generation = g;
        // A factory kept by labels alone keeps no milestones, so it plans
        // no releases (D25).
        s.unplanned = unplanned || !managed;
        s.presses_left_out = !presses;
        s.left_out = left_out;
        // Its view says so too: the row and the view read the same pull
        // requests.
        s.changes_unread = !changes || left_out;
        s.labels_only = !managed;
        s.rolls = rolling != Rolling::Off;
        if rolling == Rolling::Rolled {
            s.order[0].retain(|n| *n != MOVED_ON);
            s.order[NEXT].push(MOVED_ON);
            s.pending = Some("patch");
            s.auto = true;
            s.prepared_at = Some(now - ROLLED_AGO);
        }
        s.plugins = plugins;
        if plugins == Plugins::Sample
            && let Some(i) = s.items.get_mut(&PHASED)
        {
            i.state = PHASE.to_owned();
        }
        if blueprint != Blueprint::Off {
            if let Some(i) = s.items.get_mut(&BLUEPRINTED) {
                i.state = STATE_ASK.to_owned();
            }
            let mut a = Asked::default();
            if blueprint == Blueprint::Stale {
                a.replies.push(STALE_REPLY.to_owned());
                a.pending = Some((PressKind::Reply, None, now - STALE_AGO));
            }
            s.asked = Some(a);
        }
    }

    fn tell(&self, h: Hint) {
        let _ = self.events.send(h);
    }

    /// Sets a ticket's state, as a sync pass in industry would, and says
    /// what the pass says, whether the news or a press set it going.
    fn set_state(&self, n: u64, state: &str) {
        let changed = {
            let mut s = self.lock();
            // The pass brings the list up to the ticket's own cache.
            s.acted.remove(&n);
            let changed = match s.items.get_mut(&n) {
                Some(i) if i.state != state => {
                    i.state = state.to_owned();
                    true
                }
                _ => false,
            };
            // The factory acted: the press it took up waits no more, and a
            // reply's turn begins now.
            if changed
                && n == BLUEPRINTED
                && let Some(a) = s.asked.as_mut()
            {
                a.pending = None;
                a.turn_at = (state == STATE_PLAN).then(|| self.now() / 1000);
            }
            changed
        };
        if changed {
            for h in SYNC_PASS {
                self.tell(h);
            }
        }
    }

    /// A press on the blueprint sample's question, as industry makes it
    /// (D16, D26): an answer is recorded by its word and posts nothing, and
    /// another answer replaces it while it waits; a reply posts the
    /// person's words, and the factory starts a turn on it a little later.
    /// Either waits as pending until the factory acts, and the same press
    /// again meanwhile is refused. None when the sample is off.
    fn blueprint_act(self: &Arc<Self>, kind: PressKind, body: &ActBody) -> Option<Said> {
        let now = self.now();
        let refuse = |why: &str| Some(conflict(why));
        {
            let mut s = self.lock();
            let asks = s
                .items
                .get(&BLUEPRINTED)
                .is_some_and(|i| i.state == STATE_ASK);
            let a = s.asked.as_mut()?;
            if !asks {
                return refuse(if kind == PressKind::Reply {
                    "No question of the planner waits for a reply."
                } else {
                    "The question is answered already."
                });
            }
            let choice = body.choice.is().map(String::as_str);
            if let Some((k, c, at)) = &a.pending
                && now - at < decide::presses::PENDING_STALE_MS
                && *k == kind
                && (kind != PressKind::Answer || c.as_deref() == choice)
            {
                return refuse(decide::presses::SENT_ALREADY);
            }
            if kind == PressKind::Answer {
                let c = choice.unwrap_or("");
                if !BP_ANSWERS.iter().any(|(_, word)| *word == c) {
                    return refuse(NOTHING_WAITS);
                }
                a.pending = Some((PressKind::Answer, Some(c.to_owned()), now));
            } else {
                let Some(text) = body.text.is().and_then(|t| decide::blueprint::reply_of(t)) else {
                    return Some(invalid(format!(
                        "A reply is 1 to {} characters.",
                        decide::blueprint::REPLY_MAX
                    )));
                };
                a.replies.push(text);
                a.pending = Some((PressKind::Reply, None, now));
            }
        }
        if kind == PressKind::Reply {
            let g = self.lock().generation;
            let world = Arc::clone(self);
            tokio::spawn(async move {
                tokio::time::sleep(REPLY_TAKEN).await;
                if world.lock().generation == g {
                    world.set_state(BLUEPRINTED, STATE_PLAN);
                }
            });
        }
        let said = if kind == PressKind::Reply {
            "Your reply is sent to the planner. It reads it on its next turn."
        } else {
            ANSWER_SENT
        };
        Some(self.viewed(BLUEPRINTED, Some(said.to_owned())))
    }

    /// Industry's answer to an act on ticket `n`: its view, with `said`
    /// after it.
    fn viewed(&self, n: u64, said: Option<String>) -> Said {
        match self.lock().view(n, self.now()) {
            Some(v) => reply(200, &SentView { said, ..v }),
            None => reply(200, &SentSaid { said }),
        }
    }

    /// Ticket `n` moves to prototype state `state` as industry moves it
    /// after a press or at the end of a cycle: its own cache at once, the
    /// list and the releases at the next sync pass. Public for the tests
    /// that end a cycle; `State::moves` is a release move, not this.
    pub fn moves(self: &Arc<Self>, n: u64, state: &'static str) {
        let g = {
            let mut s = self.lock();
            s.acted.insert(n, state.to_owned());
            s.generation
        };
        let world = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(MOVES_AFTER).await;
            if world.lock().generation == g {
                world.set_state(n, state);
            }
        });
    }

    /// Closes ticket `n`, now in prototype state `state`, as industry's act
    /// takes `{"kind": "close", ...}` (D15): its rules and refusals, then
    /// the ticket leaves its release and the open list, and the answer is
    /// industry's sentence with the view after it.
    fn closing(&self, n: u64, state: &str, body: &ActBody) -> Said {
        let Some(reason) = body
            .reason
            .is()
            .and_then(|r| CloseReason::WORDS.into_iter().find(|k| k == r))
        else {
            return invalid("Choose how it is closed.");
        };
        let note = body.note.is().map_or("", |t| t.trim()).to_owned();
        let said = {
            let mut s = self.lock();
            if let Some(why) = s.close_refused(n) {
                return conflict(why);
            }
            if note.chars().count() > decide::closing::CLOSE_NOTE_CHARS {
                return conflict("A note is at most 2000 characters.");
            }
            let of = if reason == "duplicate" {
                let Some(&m) = body.of.is() else {
                    return conflict(decide::closing::NEEDS_DUPLICATE);
                };
                if m == n {
                    return conflict(format!("#{n} cannot duplicate itself."));
                }
                if !s.items.contains_key(&m) {
                    return conflict(format!("There is no ticket #{m} here."));
                }
                Some(m)
            } else if body.of.none() {
                None
            } else {
                return conflict("Only a duplicate names another ticket.");
            };
            let at = self.now() / 1000;
            s.closed.insert(
                n,
                Closed {
                    reason,
                    of,
                    note,
                    at,
                },
            );
            for l in &mut s.order {
                l.retain(|k| *k != n);
            }
            let how = industry_how(reason, of);
            if state == STATE_REVIEW {
                format!(
                    "#{n} is closed {how}. Its pull request #{} stays open.",
                    n + 30
                )
            } else {
                format!("#{n} is closed {how}.")
            }
        };
        self.tell(Hint::Ticket(n));
        self.tell(Hint::Tickets);
        self.tell(Hint::Releases);
        // Industry's answer is the view, with its sentence beside it.
        self.viewed(n, Some(said))
    }

    pub(super) fn title(&self, n: u64) -> Option<String> {
        self.lock().items.get(&n).map(|i| i.title.clone())
    }

    pub(super) fn state_of(&self, n: u64) -> Option<String> {
        self.lock().own(n).map(|i| i.state.clone())
    }

    pub(super) fn parts(&self, n: u64) -> Vec<u64> {
        self.lock()
            .items
            .get(&n)
            .map(|i| i.parts.clone())
            .unwrap_or_default()
    }
}

/// The sample as the oracle asks for it in `POST /fixture/reset`'s body:
/// `{"releases": "none"}`, a factory that plans no releases; `{"person":
/// "first-sign-in"}`, a person not yet offered the tour; `{"presses":
/// "unread"}`, a board answer that leaves the release presses out (D24);
/// `{"changes": "unread"}`, a ticket whose pull requests industry could
/// not read; `{"roll": "prepare"}`, releases that roll on their own, and `{"roll":
/// "prepared"}`, one prepared on its own a while ago (D13); `{"skills":
/// "plugin"}`, a factory with the sample plugin, and `"down"`, one whose
/// plugins cannot be read (D14); `{"kept": "labels"}`, a factory kept by
/// labels alone, with no press on a ticket and no releases (D25); `{"blueprint":
/// "on"}` and `"stale"`, the planner's question (D16);
/// `{"tickets": "left-out"}`, answers that leave tickets out, listed (OB-66);
/// `{"experimental": "on"}`, the debug output and its filing (D17), with
/// `"report": "none"` for a person who may not file; `{"search": "unread"}`,
/// a search of the person's chats that cannot be read; `{"lost": ms}`,
/// industry's stream out of reach for that many milliseconds, with
/// `"flap": true` one that opens and drops at once meanwhile; `{"board":
/// "refused"}`, releases refused with the board beside the error (OB-107);
/// `{"releases": "unread"}`, releases that cannot be read beside tickets
/// that can (OB-57); `{"comment": "lost"}`, a comment that is posted while
/// its answer is lost, shown on the ticket only once its press is sent
/// again (D54). A body that cannot be read is the plain sample.
struct ResetAsk {
    sample: Sample,
    first: bool,
    debug: bool,
    reporter: bool,
    search_down: bool,
    board_refused: bool,
    lost: i64,
    flap: bool,
    releases_down: bool,
    comment_lost: bool,
}

impl ResetAsk {
    fn of(raw: &[u8]) -> ResetAsk {
        let b = serde_json::from_slice::<Value>(raw).unwrap_or(Value::Null);
        let rolling = match b["roll"].as_str() {
            Some("prepare") => Rolling::On,
            Some("prepared") => Rolling::Rolled,
            _ => Rolling::Off,
        };
        let plugins = match b["skills"].as_str() {
            Some("plugin") => Plugins::Sample,
            Some("down") => Plugins::Down,
            _ => Plugins::None,
        };
        let blueprint = match b["blueprint"].as_str() {
            Some("on") => Blueprint::On,
            Some("stale") => Blueprint::Stale,
            _ => Blueprint::Off,
        };
        ResetAsk {
            sample: Sample {
                unplanned: b["releases"] == "none",
                presses: b["presses"] != "unread",
                changes: b["changes"] != "unread",
                managed: b["kept"] != "labels",
                rolling,
                plugins,
                blueprint,
                left_out: b["tickets"] == "left-out",
            },
            first: b["person"] == "first-sign-in",
            debug: b["experimental"] == "on",
            reporter: b["report"] != "none",
            search_down: b["search"] == "unread",
            board_refused: b["board"] == "refused",
            lost: b["lost"].as_i64().unwrap_or(0),
            flap: b["flap"] == true,
            releases_down: b["releases"] == "unread",
            comment_lost: b["comment"] == "lost",
        }
    }
}

impl Fixture for World {
    fn login(&self) -> &str {
        LOGIN
    }

    fn experimental(&self) -> bool {
        self.lock().experimental
    }

    fn choice_time(&self) -> Duration {
        CHOICE
    }

    fn news_start(self: Arc<Self>) {
        let g = {
            let mut s = self.lock();
            if s.news {
                return;
            }
            s.news = true;
            s.generation
        };
        for (at, n, state) in NEWS {
            let world = Arc::clone(&self);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(at)).await;
                if world.lock().generation == g {
                    world.set_state(n, state);
                }
            });
        }
    }

    /// The debug, search, board and releases settings are set ahead of the
    /// seed, which reads none of them.
    fn reset_from(&self, asked: &[u8], now: i64) -> bool {
        let a = ResetAsk::of(asked);
        self.reset(a.sample, now);
        self.set_debug(a.debug, a.reporter);
        self.set_search_down(a.search_down);
        self.set_board_refused(a.board_refused);
        self.lose_stream(a.lost, a.flap);
        self.set_releases_down(a.releases_down);
        self.lock().comment_lost = a.comment_lost;
        a.first
    }

    fn seed(
        &self,
        stores: &dyn Store,
        memory: &dyn Memory,
        first: bool,
        now: i64,
    ) -> Result<(), String> {
        seed(self, stores, memory, first, now)
    }
}

/// Industry, answered in process from the sample data.
pub struct FixtureIndustry(pub Arc<World>);

/// A sample console of the work on ticket `n`, as a factory's agent writes
/// it, read from `offset`, or its last part when none is asked.
fn session_console(n: u64, state: &str, offset: Option<usize>) -> SentRun {
    let what = if state == STATE_PLAN { "plan" } else { "work" };
    let mut lines = vec![format!("{what}-{n}-1: started on #{n}")];
    let steps = [
        "reading the issue and its comments",
        "looking at the code around the change",
        "writing the change",
        "running the tests: 214 passed",
        "running the linter: clean",
        "writing the tests for the change",
        "running the tests: 221 passed",
        "checking the page at three widths",
    ];
    let end = if state == STATE_PLAN { 3 } else { steps.len() };
    for (i, s) in steps[..end].iter().enumerate() {
        lines.push(format!("[step {} of 11] {s}", i + 1));
    }
    let text = lines.join("\n") + "\n";
    let size = text.len();
    let from = offset.unwrap_or(0).min(size);
    SentRun {
        run: format!("{what}-{n}-1"),
        live: true,
        offset: from,
        next: size,
        size,
        text: text[from..].to_owned(),
    }
}

/// What the fixture's industry answers: a status and its body's bytes,
/// which the port's own decoders read, as they read the real industry's,
/// and a refusal's sentence, which the ticket's flow keeps.
struct Said {
    status: u16,
    bytes: Vec<u8>,
    error: Option<String>,
}

impl Said {
    /// Whether industry did what was asked: every answer but a refusal.
    fn ok(&self) -> bool {
        self.error.is_none()
    }

    /// The answer as the port reads it, by the method's decoder, kept as
    /// `world`'s last.
    fn read<T>(self, world: &World, decode: fn(u16, &[u8]) -> Result<T, Fail>) -> Result<T, Fail> {
        let answer = decode(self.status, &self.bytes);
        *world.last.lock().unwrap_or_else(|e| e.into_inner()) = Some((self.status, self.bytes));
        answer
    }
}

/// The pin of a move: the issue or the epic it names.
#[derive(serde::Deserialize)]
struct PinCame {
    issue: Option<u64>,
    epic: Option<u64>,
}

/// Industry's answer `body`, with `status`.
fn reply(status: u16, body: &impl Serialize) -> Said {
    Said {
        status,
        bytes: serde_json::to_vec(body).unwrap_or_default(),
        error: None,
    }
}

/// The kind industry names a 409 by (its `site::kind_of`).
const CONFLICT: &str = "conflict";

/// The type of a refusal of `kind`, as industry names it.
fn problem_type(kind: &str) -> String {
    format!("urn:tehas:industry:{kind}")
}

/// Industry's refusal of `kind`, with `status`, as its problem: its
/// sentence as the title, and the millwright's ask when there is one.
fn refusal(status: u16, kind: &str, why: String, ask: Option<SentAsk>) -> Said {
    let body = SentRefusal {
        kind: problem_type(kind),
        title: why.clone(),
        status,
        ask,
    };
    Said {
        error: Some(why),
        ..reply(status, &body)
    }
}

/// Industry's 400 in its words, of the kind its `site::kind_of` names it.
fn invalid(why: impl Into<String>) -> Said {
    refusal(400, "bad-request", why.into(), None)
}

/// Industry's 403 in its words, of the kind its `site::kind_of` names it.
fn forbidden(why: impl Into<String>) -> Said {
    refusal(403, "forbidden", why.into(), None)
}

/// Industry's 404 in its words, of the kind its `site::kind_of` names it.
fn missing(why: impl Into<String>) -> Said {
    refusal(404, "not-found", why.into(), None)
}

/// Industry's 409 in its words, of the kind its `site::kind_of` names it.
fn conflict(why: impl Into<String>) -> Said {
    refusal(409, CONFLICT, why.into(), None)
}

/// Industry's 503 in its words, of the kind its `site::kind_of` names it.
fn unavailable(why: impl Into<String>) -> Said {
    refusal(503, "unavailable", why.into(), None)
}

/// Industry's refusal of `kind`, a sentence that names its own, with
/// `status`, in its words.
fn refused_as(status: u16, kind: &str, why: impl Into<String>) -> Said {
    refusal(status, kind, why.into(), None)
}

/// Industry's refusal of a change to ticket `n`'s text: no such ticket,
/// or its text stays as it is (A13). Each route names its own sentence
/// for a refusal by the ticket's own state, `own`.
fn text_refused(s: &State, n: u64, own: impl FnOnce() -> String) -> Option<Said> {
    if !s.items.contains_key(&n) {
        return Some(missing("There is nothing here by that name."));
    }
    s.text_frozen(n, own).map(conflict)
}

/// Industry's 404 for a factory Obeya is not on for, before anything else
/// of a factory's route; else what `said` answers.
async fn at<F: Future<Output = Said>>(on: On<'_>, said: impl FnOnce() -> F) -> Said {
    if on.factory != FACTORY {
        return refused_as(404, "not-on", "Obeya is not on for that factory");
    }
    said().await
}

/// The two presses on a release.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Prepare,
    Release,
}

// What the world answers each ask of the port, as industry would: the
// request's own JSON as industry gets it, and today's statuses and bodies.
impl World {
    async fn take(&self) -> Said {
        reply(200, &SentSession { session: "fixture" })
    }

    async fn me(&self) -> Said {
        reply(200, &SentLogin { login: LOGIN })
    }

    async fn sign_out(&self) -> Said {
        reply(200, &SentSignedOut { signed_out: true })
    }

    async fn access(&self) -> Said {
        let access = SentAccess {
            login: LOGIN,
            can_read: true,
            can_file: true,
            visibility: "private",
            allowed: true,
        };
        reply(200, &access)
    }

    async fn tickets(&self) -> Said {
        reply(200, &self.lock().tickets())
    }

    // D17: industry answers these for anyone; the fixture's world says
    // whether Obeya shows them.
    async fn flow(&self, n: u64) -> Said {
        match self.lock().flow(n, self.now()) {
            Some(v) => reply(200, &v),
            None => missing("There is no such ticket here."),
        }
    }

    async fn may_report(&self) -> Said {
        let can = self.lock().reporter;
        let may = SentMayReport {
            can,
            repo: REPORT_REPO,
            private: true,
        };
        reply(200, &may)
    }

    async fn report(&self, ask: &ReportAsk) -> Said {
        tokio::time::sleep(PRESS).await;
        let mut s = self.lock();
        if !s.reporter {
            return forbidden(format!("Your account cannot open issues in {REPORT_REPO}."));
        }
        let title = ask.title.trim();
        // Industry's sentences, with the limits ReportAsk holds as industry takes them (OB-85).
        let (most, said) = (ReportAsk::TITLE_MAX, ReportAsk::SAID_MAX);
        if title.is_empty() || title.chars().count() > most || title.contains('\n') {
            return invalid(format!(
                "The title must be one line of 1 to {most} characters."
            ));
        }
        let expected = ask.expected.trim();
        if expected.is_empty() || expected.chars().count() > said {
            return invalid(format!(
                "Say what you expected, in at most {said} characters."
            ));
        }
        if ask.instead.trim().chars().count() > said {
            return invalid(format!(
                "Say what happened instead in at most {said} characters."
            ));
        }
        s.filed.push(ask.clone());
        let number = 900 + s.filed.len() as u64;
        let reported = SentReported {
            url: format!("https://example.com/{REPORT_REPO}/issues/{number}"),
            number,
            repo: REPORT_REPO,
            private: true,
        };
        reply(200, &reported)
    }

    async fn skills(&self) -> Said {
        let plugins = self.lock().plugins;
        match plugins {
            Plugins::None => {
                let none = SentSkills {
                    api: Skills::API,
                    chat: Skills::CHAT,
                    skills: Vec::new(),
                };
                reply(200, &none)
            }
            Plugins::Sample => reply(200, &sample_skills()),
            Plugins::Down => unavailable("The factory's plugins cannot be read just now."),
        }
    }

    /// Industry's 404 for every route of the releases of a factory that
    /// plans none.
    fn unplanned(&self) -> Option<Said> {
        self.lock()
            .unplanned
            .then(|| refused_as(404, "no-releases", NO_RELEASES))
    }

    async fn releases(&self) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        if self.releases_down.load(Ordering::Relaxed) {
            return unavailable("The releases cannot be read just now.");
        }
        // A shape made up to test the reader, never one industry sends: its
        // refusals are problems alone, and its read of the releases never
        // answers 409 with a board.
        if self.board_refused.load(Ordering::Relaxed) {
            let why = "The releases changed since you last looked.";
            let no = SentRefusedBoard {
                board: self.lock().board(),
                kind: problem_type(CONFLICT),
                title: why,
                status: 409,
            };
            return Said {
                error: Some(why.into()),
                ..reply(409, &no)
            };
        }
        reply(200, &self.lock().board())
    }

    /// A prepare or a release (`step`) of a release of `kind`.
    async fn release_step(&self, step: Step, kind: ReleaseKind) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        let kind = kind.word();
        tokio::time::sleep(PRESS).await;
        let answer = {
            let mut s = self.lock();
            let version = s.version(kind);
            if step == Step::Prepare {
                if let Err(why) = s.can_prepare(kind) {
                    return conflict(why);
                }
                s.pending = Some(kind);
                s.auto = false;
                s.prepared_at = Some(self.now());
                SentStepped {
                    ok: true,
                    said: format!("The release of {version} is prepared."),
                    version,
                    pull: State::bump(),
                }
            } else {
                if let Err(why) = s.can_release(kind) {
                    return conflict(why);
                }
                // An automatic bump whose release gained a ticket
                // since it was prepared is closed, not merged
                // (industry's `milestones::release_bump`).
                let k = State::slot_for(kind);
                let more = if s.auto { s.open_in(k) } else { 0 };
                s.pending = None;
                s.auto = false;
                s.prepared_at = None;
                if more > 0 {
                    drop(s);
                    self.tell(Hint::Releases);
                    return conflict(gained_said(RELEASES[k].2, more));
                }
                // Merged and tagged. A patch rolls nothing; the
                // sample's next never empties, so no minor rolls.
                if kind == "patch" {
                    s.patches += 1;
                }
                SentStepped {
                    ok: true,
                    said: format!(
                        "The version bump to {version} is merged. The release is tagged next."
                    ),
                    version,
                    pull: State::bump(),
                }
            }
        };
        self.tell(Hint::Releases);
        reply(200, &answer)
    }

    async fn plan(&self) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        tokio::time::sleep(PLAN).await;
        let s = self.lock();
        let to = s.auto();
        let (moves, moved, urgent) = s.moves(&to);
        let [current, next, backlog] = s.plan_units(&to);
        let planned = SentPlanned {
            plan: SentPlan {
                board: SentPlanBoard {
                    current,
                    next,
                    backlog,
                },
                moves,
                basis: s.basis(),
            },
            moved,
            urgent,
        };
        reply(200, &planned)
    }

    async fn apply(&self, ask: &ApplyAsk) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        tokio::time::sleep(PRESS).await;
        let moved = {
            let mut s = self.lock();
            if wire::<String>(&ask.basis).as_deref() != Some(s.basis().as_str()) {
                return conflict(
                    "The releases changed since the plan was made. Look at the new plan.",
                );
            }
            let to = s.auto();
            let (_, moved, _) = s.moves(&to);
            s.order = to;
            moved
        };
        self.tell(Hint::Releases);
        self.tell(Hint::Tickets);
        let applied = SentApplied {
            ok: true,
            said: format!(
                "The plan is applied: {moved} tickets moved. The factory takes them in this order."
            ),
            moved,
        };
        reply(200, &applied)
    }

    async fn move_unit(&self, ask: &MoveAsk) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        let said = {
            let mut s = self.lock();
            if let Some(b) = &ask.basis
                && *b != s.basis()
            {
                return conflict(
                    "The releases changed since you last looked. Look at them again, and move it once more.",
                );
            }
            let n = wire::<PinCame>(&ask.pin).map_or(0, |p| p.issue.or(p.epic).unwrap_or(0));
            let slot = match &ask.to {
                Place::Slot(s) => Some(*s),
                Place::AsCame(v) => wire::<String>(v).and_then(|s| Slot::of(&s)),
            };
            let to = match slot {
                Some(Slot::Current) => 0,
                Some(Slot::Next) => 1,
                Some(Slot::Backlog) => 2,
                None => return invalid("a release is current, next or backlog"),
            };
            let g = s.group(n);
            let members: Vec<u64> = s
                .order
                .iter()
                .flatten()
                .copied()
                .filter(|m| s.group(*m) == g)
                .collect();
            if members.is_empty() {
                return missing("There is nothing here by that name.");
            }
            // An epic never joins current (D8), as industry's
            // `queue::release::place` refuses it.
            let epic = s.items.get(&g).filter(|i| i.epic).map(|_| g);
            let from = s.slot_of(members[0]).map(|k| RELEASES[k].0);
            if let Some(why) = decide::releases::epic_refused(epic, from, RELEASES[to].0) {
                return conflict(why);
            }
            // Frozen work moves too (D5), as industry takes it.
            for l in &mut s.order {
                l.retain(|m| !members.contains(m));
            }
            // No place: the end, as industry reads it.
            let at = ask
                .at
                .and_then(|a| usize::try_from(a).ok())
                .unwrap_or(usize::MAX);
            let list = s.order[to].clone();
            let mut starts = Vec::new();
            let mut seen = BTreeSet::new();
            for (i, m) in list.iter().enumerate() {
                if seen.insert(s.group(*m)) {
                    starts.push(i);
                }
            }
            let pos = starts.get(at).copied().unwrap_or(list.len());
            let mut new = list[..pos].to_vec();
            new.extend(&members);
            new.extend_from_slice(&list[pos..]);
            s.order[to] = new;
            if to == 0 {
                format!("#{n} is in {} now, as a patch.", RELEASES[to].2)
            } else {
                format!("#{n} is in {} now.", RELEASES[to].2)
            }
        };
        self.tell(Hint::Releases);
        self.tell(Hint::Tickets);
        reply(200, &SentPlaced { ok: true, said })
    }

    async fn console(&self, n: u64, offset: Option<u64>) -> Said {
        let offset = offset.and_then(|o| usize::try_from(o).ok());
        match self.state_of(n) {
            None => missing(decide::text::NO_SUCH_OPEN_TICKET),
            Some(st) if st != STATE_BUILD && st != STATE_PLAN => reply(200, &SentNoRun { run: () }),
            Some(st) => reply(200, &session_console(n, &st, offset)),
        }
    }

    async fn ticket(&self, n: u64) -> Said {
        match self.lock().view(n, self.now()) {
            Some(v) => reply(200, &v),
            None => missing("There is nothing here by that name."),
        }
    }

    /// A press or a close on ticket `n`, as industry's act takes it.
    async fn act(self: &Arc<Self>, n: u64, act: Act<'_>) -> Said {
        let closes = matches!(act, Act::Close(_));
        let body = ActBody::of(n, &act);
        let w = self;
        let r = async {
            tokio::time::sleep(PRESS).await;
            let Some(state) = w.state_of(n) else {
                return missing("There is nothing here by that name.");
            };
            let acted = body.acted();
            // Industry refuses every press on a ticket of a factory
            // kept by labels alone, but a log (D25).
            if acted != Acted::Other("log") && w.lock().labels_only {
                return conflict(LABELS_ONLY);
            }
            if acted == Acted::Close {
                return w.closing(n, &state, &body);
            }
            let kind = acted.press();
            // An answer is {issue, choice, by}, as the person signed
            // in (D26); the old press of a box's label is no press.
            if kind == Some(PressKind::Answer) {
                if body.issue.is() != Some(&n)
                    || body.choice.is().is_none()
                    || body.by.is().is_none()
                {
                    return invalid("the body is not a press");
                }
                if body.by.is().map(String::as_str) != Some(LOGIN) {
                    return forbidden(
                        "An answer is given as the account signed in, not as another.",
                    );
                }
            }
            if n == BLUEPRINTED
                && let Some(k @ (PressKind::Answer | PressKind::Reply)) = kind
                && let Some(r) = w.blueprint_act(k, &body)
            {
                return r;
            }
            if kind == Some(PressKind::Reply) {
                return conflict("No question of the planner waits for a reply.");
            }
            if kind == Some(PressKind::Answer) && n != BLUEPRINTED {
                let view = w.lock().view(n, w.now());
                let offered = view.and_then(|v| v.question).is_some_and(|q| {
                    q.answers
                        .iter()
                        .any(|x| body.choice.is().map(String::as_str) == Some(x.choice))
                });
                if !offered {
                    return conflict(NOTHING_WAITS);
                }
            }
            let next = match (kind, state.as_str()) {
                (Some(PressKind::Retry), STATE_STOP) => Some(STATE_BUILD),
                (Some(PressKind::Start), STATE_APPROVE) => Some(STATE_QUEUE),
                (Some(PressKind::Answer), STATE_ASK) => Some(STATE_PLAN),
                // A blueprint, as industry's queue takes it:
                // only for a ticket not ready or in line, and not held.
                (Some(PressKind::Plan), _) if w.lock().held.contains_key(&n) => {
                    return conflict(HELD_REFUSED);
                }
                (Some(PressKind::Plan), STATE_QUEUE | STATE_APPROVE) => None,
                (Some(PressKind::Plan), now) => {
                    return conflict(refused_why(now));
                }
                (Some(PressKind::Top | PressKind::Hold | PressKind::Release), _) => None,
                _ => return conflict("That press does not fit the ticket's state."),
            };
            if kind == Some(PressKind::Hold) && busy(&state) {
                return conflict(decide::frozen::NEVER_PULLED);
            }
            if kind == Some(PressKind::Hold) {
                let reason = body.reason.is().map_or("", |r| r.trim()).to_owned();
                w.lock().held.insert(n, reason);
            }
            if kind == Some(PressKind::Release) {
                w.lock().held.remove(&n);
            }
            if kind == Some(PressKind::Top) {
                let mut s = w.lock();
                if let Some(k) = s.slot_of(n) {
                    let g = s.group(n);
                    let members: Vec<u64> = s.order[k]
                        .iter()
                        .copied()
                        .filter(|m| s.group(*m) == g)
                        .collect();
                    s.order[k].retain(|m| !members.contains(m));
                    let mut new = members;
                    new.extend(s.order[k].iter().copied());
                    s.order[k] = new;
                }
            }
            if let Some(next) = next {
                w.moves(n, next);
            }
            let said = (kind == Some(PressKind::Answer)).then(|| ANSWER_SENT.to_owned());
            w.viewed(n, said)
        }
        .await;
        // The press as industry keeps it for the ticket's flow (D17).
        w.pressed(n, &body, &r);
        // Industry sends the ticket's hint as it takes a press; a close
        // sends its own with the list's.
        if r.ok() && !closes {
            w.tell(Hint::Ticket(n));
        }
        r
    }

    async fn add_point(&self, n: u64, point: &str) -> Said {
        tokio::time::sleep(PRESS).await;
        let point = point.trim();
        if point.is_empty() || point.chars().count() > decide::text::POINT_CHARS {
            return invalid(format!(
                "A point is one or two sentences, at most {} characters.",
                decide::text::POINT_CHARS
            ));
        }
        {
            let mut s = self.lock();
            if let Some(no) = text_refused(&s, n, || being_built(n)) {
                return no;
            }
            s.points.entry(n).or_default().push(point.to_owned());
        }
        self.tell(Hint::Ticket(n));
        let added = SentAdded {
            ok: true,
            url: format!("https://example.com/acme/acme-web/issues/{n}"),
        };
        reply(200, &added)
    }

    async fn change(&self, n: u64, ask: &ChangeAsk) -> Said {
        tokio::time::sleep(PRESS).await;
        let title = ask.title.trim();
        let text = ask.body.as_str();
        // Industry's rule and sentence; Obeya's own limit is the same (OB-85).
        if !decide::text::is_title(title) {
            return invalid(format!(
                "A title is one line of 1 to {} characters.",
                decide::text::TITLE_CHARS
            ));
        }
        if text.len() > 60_000 {
            return invalid("The text is longer than 60000 bytes.");
        }
        let changed = {
            let mut s = self.lock();
            if let Some(no) = text_refused(&s, n, || OWN_RUNS.to_owned()) {
                return no;
            }
            let was = s.items.get(&n).map(|i| (i.title.clone(), s.body_of(n, i)));
            let changed = was.as_ref().is_none_or(|(t, b)| t != title || b != text);
            s.points.remove(&n);
            s.bodies.insert(n, text.to_owned());
            if let Some(i) = s.items.get_mut(&n) {
                i.title = title.to_owned();
            }
            changed
        };
        self.tell(Hint::Ticket(n));
        self.tell(Hint::Tickets);
        reply(200, &SentChanged { number: n, changed })
    }

    async fn comment(&self, n: u64, ask: &CommentAsk) -> Said {
        let url = SentUrl {
            url: format!("https://example.com/acme/acme-web/issues/{n}#new"),
        };
        let mut s = self.lock();
        // A key that posted answers its first press's address and posts
        // nothing more, before any other rule, as industry keeps it.
        let known = |c: &&mut Commented| c.key.is_some() && c.key == ask.key;
        if let Some(c) = s.comments.entry(n).or_default().iter_mut().find(known) {
            c.shown = true;
            drop(s);
            self.tell(Hint::Ticket(n));
            return reply(200, &url);
        }
        let open = !s.closed.contains_key(&n);
        if open && s.own(n).is_some_and(|i| busy(&i.state)) {
            return conflict(COMMENTS_WAIT);
        }
        // A comment on a ticket with an open ask is its answer, so
        // industry wants that said (A15).
        if n == ASKED && s.asking && !ask.answers_ask {
            let ask = SentAsk {
                question: ASK_QUESTION,
                options: ASK_OPTIONS,
                answers: None,
            };
            return refusal(
                409,
                CONFLICT,
                "The millwright waits for an answer here. This comment will be taken as your answer."
                    .to_owned(),
                Some(ask),
            );
        }
        if n == ASKED {
            s.asking = false;
        }
        let lost = std::mem::take(&mut s.comment_lost);
        let at = self.now() / 1000;
        s.comments.entry(n).or_default().push(Commented {
            text: ask.text.clone(),
            at,
            key: ask.key.clone(),
            shown: !lost,
        });
        drop(s);
        if lost {
            return unavailable("The answer to the comment was lost.");
        }
        self.tell(Hint::Ticket(n));
        reply(200, &url)
    }

    async fn file(&self, ask: &FileAsk) -> Said {
        tokio::time::sleep(FILING).await;
        let (n, subs, epic, slot, title) = {
            let mut s = self.lock();
            let title = ask.title.clone();
            let epic = ask.epic.filter(|e| s.items.get(e).is_some_and(|i| i.epic));
            let subs_in: Vec<String> = ask.subs.iter().map(|x| x.title.clone()).collect();
            // Sub-tickets filed into an epic join it, and no parent is
            // filed: the answer's number is then the epic's.
            let joins = epic.is_some() && !subs_in.is_empty();
            let n = match epic {
                Some(e) if joins => e,
                _ => s.free_number(442),
            };
            let mut subs = Vec::new();
            let mut next = n + 1;
            for _ in &subs_in {
                next = s.free_number(next.max(458));
                subs.push(next);
                next += 1;
            }
            if !joins {
                s.items.insert(
                    n,
                    Item {
                        title: title.clone(),
                        state: STATE_QUEUE.to_owned(),
                        epic: !subs.is_empty(),
                        parts: subs.clone(),
                        parent: epic,
                    },
                );
            }
            for (k, t) in subs.iter().zip(&subs_in) {
                s.items.insert(
                    *k,
                    Item {
                        title: t.clone(),
                        state: STATE_QUEUE.to_owned(),
                        epic: false,
                        parts: Vec::new(),
                        parent: Some(n),
                    },
                );
            }
            let filed: Vec<u64> = if subs.is_empty() {
                vec![n]
            } else {
                subs.clone()
            };
            let slot = match epic {
                Some(e) => {
                    // After the epic's other tickets, in its release.
                    let k = s.slot_of(e).unwrap_or(2);
                    let parts = s.items.get(&e).map(|i| i.parts.clone()).unwrap_or_default();
                    let at = s.order[k]
                        .iter()
                        .rposition(|x| parts.contains(x))
                        .map_or(s.order[k].len(), |i| i + 1);
                    s.order[k].splice(at..at, filed.iter().copied());
                    if let Some(i) = s.items.get_mut(&e) {
                        i.parts.extend(&filed);
                    }
                    k
                }
                None => {
                    s.order[2].extend(&filed);
                    2
                }
            };
            (n, subs, epic, slot, RELEASES[slot].1)
        };
        self.tell(Hint::Tickets);
        let filed = SentFiled {
            number: n,
            url: format!("https://example.com/acme/acme-web/issues/{n}"),
            subs: subs
                .iter()
                .map(|k| SentIssue {
                    number: *k,
                    url: format!("https://example.com/acme/acme-web/issues/{k}"),
                })
                .collect(),
            epic,
            release: SentRelease {
                slot: RELEASES[slot].0.word(),
                title,
            },
        };
        reply(200, &filed)
    }
}

impl Industry for FixtureIndustry {
    // ---- the person

    fn take<'a>(&'a self, _code: &'a str, _verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        Box::pin(async move { self.0.take().await.read(&self.0, read::take) })
    }

    fn me<'a>(&'a self, _session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move { self.0.me().await.read(&self.0, read::me) })
    }

    fn sign_out<'a>(&'a self, _session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        Box::pin(async move { self.0.sign_out().await.read(&self.0, read::sign_out) })
    }

    // Not a factory's route: the person's standing in any factory asked.
    fn access<'a>(&'a self, _on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        Box::pin(async move { self.0.access().await.read(&self.0, read::access) })
    }

    // The fixture's person has no account.
    fn access_named<'a>(&'a self, _on: On<'a>) -> Fut<'a, Result<(Access, AccountSaid), Fail>> {
        Box::pin(async move { self.0.access().await.read(&self.0, read::access_named) })
    }

    // ---- the factory's records

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move {
            at(on, || self.0.tickets())
                .await
                .read(&self.0, read::tickets)
        })
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move {
            at(on, || self.0.releases())
                .await
                .read(&self.0, read::releases)
        })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>> {
        Box::pin(async move {
            at(on, || self.0.ticket(n))
                .await
                .read(&self.0, read::ticket)
        })
    }

    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        Box::pin(async move {
            at(on, || self.0.console(n, offset))
                .await
                .read(&self.0, read::console)
        })
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        Box::pin(async move { at(on, || self.0.flow(n)).await.read(&self.0, read::flow) })
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        Box::pin(async move {
            at(on, || self.0.may_report())
                .await
                .read(&self.0, read::may_report)
        })
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>> {
        Box::pin(async move { at(on, || self.0.skills()).await.read(&self.0, read::skills) })
    }

    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            if on.factory != FACTORY {
                return Err(Down::Unreachable);
            }
            if self.0.now() < self.0.lost_until.load(Ordering::Relaxed) {
                if !self.0.flap.load(Ordering::Relaxed) {
                    return Err(Down::Unreachable);
                }
                let (tx, out) = mpsc::channel(1);
                let _ = tx.try_send(Hint::Queue);
                return Ok(out);
            }
            let mut rx = self.0.events.subscribe();
            let mut cut = self.0.cut.subscribe();
            let (tx, out) = mpsc::channel(64);
            tokio::spawn(async move {
                loop {
                    let h = tokio::select! {
                        h = rx.recv() => h,
                        _ = cut.changed() => return,
                    };
                    match h {
                        Ok(h) => {
                            if tx.send(h).await.is_err() {
                                return;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => return,
                    }
                }
            });
            Ok(out)
        })
    }

    // ---- the releases

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        Box::pin(async move { at(on, || self.0.plan()).await.read(&self.0, read::plan) })
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.apply(ask))
                .await
                .read(&self.0, read::apply)
        })
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.move_unit(ask))
                .await
                .read(&self.0, read::move_unit)
        })
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.release_step(Step::Prepare, kind))
                .await
                .read(&self.0, read::release_pressed)
        })
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.release_step(Step::Release, kind))
                .await
                .read(&self.0, read::release_pressed)
        })
    }

    // ---- a ticket

    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.act(n, Act::Press(press)))
                .await
                .read(&self.0, read::press)
        })
    }

    fn close<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        close: &'a Close,
    ) -> Fut<'a, Result<answers::Closed, Fail>> {
        Box::pin(async move {
            at(on, || self.0.act(n, Act::Close(close)))
                .await
                .read(&self.0, read::close)
        })
    }

    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        Box::pin(async move {
            at(on, || self.0.add_point(n, point))
                .await
                .read(&self.0, read::add_point)
        })
    }

    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        Box::pin(async move {
            at(on, || self.0.change(n, ask))
                .await
                .read(&self.0, read::change)
        })
    }

    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>> {
        Box::pin(async move {
            at(on, || self.0.comment(n, ask))
                .await
                .read(&self.0, read::comment)
        })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<answers::Filed, Fail>> {
        Box::pin(async move { at(on, || self.0.file(ask)).await.read(&self.0, read::file) })
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move {
            at(on, || self.0.report(ask))
                .await
                .read(&self.0, read::report)
        })
    }
}
