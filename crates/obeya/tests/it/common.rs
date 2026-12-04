//! What the tests share: a folder that goes away, a fake industry, a
//! scripted model, and an Obeya built on them, called without a socket.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::{Method, Request};
use obeya::config::{self, Config, Factory, Limits, MemoryKind, WorkshopReach};
use obeya::web::App;
use obeya_adapters::industry::link::Keeper;
use obeya_adapters::industry::read;
use obeya_adapters::memory::LocalMemory;
use obeya_core::answers::{
    Access, Answered, Applied, AskWaits, Board, Changed, Closed, Comment, Commented, Console,
    Filed, Flow, Hint, Me, Placed, Planned, ReleasePressed, ReleasesAnswer, ReportCan, Reported,
    SignedOut, Skills, Standing, Taken, TextAdded, Ticket, Tickets, Verbatim, View,
};
use obeya_core::asks::{
    ApplyAsk, AsCame, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press, PressKind,
    ReleaseKind, ReportAsk,
};
use obeya_core::outcomes::{Down, Fail, Refusal, Why};
use obeya_port::Fut;
use obeya_port::industry::{Industry, On};
use obeya_port::memory::{self, Doc, Find, Hit, Index, Memory};
use obeya_port::model::{Answer, Args, Failure, Message, Model, ToolCall, ToolSpec};
use obeya_port::store::{
    Anchors, Chat, ChatKind, Chats, Claim, Cleared, Command, Draft, Fail as StoreFail, File,
    Holding, Ledger, Line, LineData, Lines, Record, RecordData, RecordKind, Records, Removal,
    Shared, Speaker, Stale, Store, StoredDraft, Use,
};
use obeya_store::SqliteStore;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};

pub const KEY: &str = "k3y-of-industry-for-obeya-0123456789abcdef";
pub const URL: &str = "http://obeya.example.org";
pub const NOW: i64 = 1_800_000_000_000;

pub struct TestDir(pub PathBuf);

static DIRS: AtomicUsize = AtomicUsize::new(0);

impl TestDir {
    pub fn new() -> TestDir {
        let n = DIRS.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!(
            "obeya-test-{}-{n}-{}",
            std::process::id(),
            obeya::clock::now_ms()
        ));
        std::fs::create_dir_all(&p).unwrap();
        TestDir(p)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One ask, as the tests name it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ask {
    Take,
    Me,
    SignOut,
    Access,
    Tickets,
    Releases,
    Ticket(u64),
    Console(u64),
    Flow(u64),
    MayReport,
    Skills,
    Plan,
    Apply,
    Move,
    Prepare,
    Release,
    Press(u64),
    Close(u64),
    AddPoint(u64),
    Change(u64),
    Comment(u64),
    File,
    Report,
}

impl Ask {
    /// Asked about a factory, not about the person alone.
    fn of_factory(&self) -> bool {
        !matches!(self, Ask::Take | Ask::Me | Ask::SignOut)
    }
}

/// What a call carried, typed. The wire bytes for each are asserted once,
/// in the contract tests.
#[derive(Clone, Debug, PartialEq)]
pub enum Sent {
    Nothing,
    Code { code: String, verifier: String },
    Offset(Option<u64>),
    Apply(ApplyAsk),
    Move(MoveAsk),
    Kind(ReleaseKind),
    Press(Press),
    Close(Close),
    Point(String),
    Change(ChangeAsk),
    Comment(CommentAsk),
    File(FileAsk),
    Report(ReportAsk),
}

impl Sent {
    /// A press as the page or the helper's offer gave it: its checked
    /// kind, and the act whole.
    pub fn as_came(kind: PressKind, act: Value) -> Sent {
        Sent::Press(Press::AsCame {
            kind,
            act: AsCame::of(act),
        })
    }
}

/// One ask industry heard.
#[derive(Clone, Debug)]
pub struct Seen {
    pub ask: Ask,
    pub session: Option<String>,
    pub factory: Option<String>,
    pub sent: Sent,
}

/// An answer as a test sets it: by outcome, never by status.
#[derive(Clone)]
enum Given {
    /// Industry's yes with this document, read as the port's type.
    Doc(Value),
    Fail(Fail),
    NotPlanned,
    Hidden,
    /// A comment's answer: the millwright waits on this ask.
    AskWaits(AskWaits),
    /// A keyed press whose claim industry still holds: nothing posted.
    OnWay,
}

/// The fake's answer to an ask no test set: industry's no for a route it
/// does not know, as the port names it.
fn not_set() -> Fail {
    Fail::Refused(Refusal::new(Why::Missing, Some("not set")))
}

/// The answer to an ask: what is set for it, a document made into the
/// method's port type by `make`, or, unset, `not_set`. The fake reads no
/// status and no bytes: industry's wire is read by the adapter alone, and
/// held on the recorded samples (`industry_samples.rs`).
fn answer<T>(g: Option<Given>, make: fn(&Value) -> Result<T, Fail>) -> Result<T, Fail> {
    match g {
        None => Err(not_set()),
        Some(Given::Doc(v)) => make(&v),
        Some(Given::Fail(f)) => Err(f),
        Some(_) => panic!("not an answer of this ask"),
    }
}

/// A document as the port's type `T`: a document that is not one is
/// `Unreadable`, as the port says of any answer it cannot read.
fn doc<T: DeserializeOwned>(v: &Value) -> Result<T, Fail> {
    T::deserialize(v).map_err(|_| Fail::Unreadable)
}

/// The document whole, as the port keeps it beside what it read.
fn whole(v: &Value) -> Verbatim {
    Verbatim::parse(&serde_json::to_vec(v).unwrap()).expect("JSON")
}

fn answered<T: DeserializeOwned>(v: &Value) -> Result<Answered<T>, Fail> {
    Ok(Answered {
        read: doc(v)?,
        doc: whole(v),
    })
}

fn granted(v: &Value) -> Result<Access, Fail> {
    doc::<Standing>(v).map(Access::Granted)
}

fn board(v: &Value) -> Result<Board, Fail> {
    answered::<ReleasesAnswer>(v).map(Board::Read)
}

/// Any document is a ticket's answer; its view is there when it reads as
/// one.
fn ticket(v: &Value) -> Result<Ticket, Fail> {
    Ok(Ticket {
        view: doc::<View>(v).ok(),
        doc: whole(v),
    })
}

/// A close's document is the view with industry's sentence beside it as
/// `said`, which is text, or it is unreadable.
fn closed(v: &Value) -> Result<Closed, Fail> {
    let mut view = v.clone();
    let Some(Value::String(said)) = view.as_object_mut().and_then(|o| o.remove("said")) else {
        return Err(Fail::Unreadable);
    };
    Ok(Closed {
        said,
        view: answered(&view)?,
    })
}

fn posted(v: &Value) -> Result<Comment, Fail> {
    doc::<Commented>(v).map(Comment::Posted)
}

/// What industry answers an ask for its stream made as one session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintsAs {
    Open,
    Held,
    Down(Down),
}

/// One ask for industry's stream: who it was made as, and when.
#[derive(Clone, Debug)]
pub struct HintsAsk {
    pub session: String,
    pub at: tokio::time::Instant,
}

/// Another industry, and how many times its asks have been polled.
type Counted = (Arc<dyn Industry>, watch::Sender<usize>);

/// One ask for the stream under way, counted until it is answered or let
/// go.
struct Running(Arc<AtomicUsize>);

impl Running {
    fn new(of: &Arc<AtomicUsize>) -> Running {
        of.fetch_add(1, Ordering::SeqCst);
        Running(Arc::clone(of))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Past this many asks, one with an answer set for its session is never
/// answered, so a loop that never rests ends as a count that is wrong.
const HINTS_MOST: usize = 50;

/// Industry as the tests set it: an answer per ask, set by outcome on
/// factory "acme" unless a test names another, and every ask kept. An ask
/// not set answers as industry's 404.
#[derive(Default)]
pub struct FakeIndustry {
    given: Mutex<HashMap<(Option<String>, Ask), Given>>,
    pub seen: Mutex<Vec<Seen>>,
    /// One sender per open upstream stream.
    hints: Mutex<Vec<mpsc::Sender<Hint>>>,
    /// How many upstream streams were opened.
    pub streams: AtomicUsize,
    /// Set, the stream is not opened: each ask for it answers this.
    hints_down: Mutex<Option<Down>>,
    /// Set, each ask for the stream waits, unanswered, until it is unset.
    hints_held: std::sync::atomic::AtomicBool,
    /// Set, each ask for the stream opens it, sends the queue, as industry
    /// does on each open, and drops it at once.
    hints_flap: std::sync::atomic::AtomicBool,
    /// Every ask for the stream, in order.
    hints_asks: Mutex<Vec<HintsAsk>>,
    /// The stream's answer to the asks made as a session, in place of the
    /// switches above.
    hints_as: Mutex<HashMap<String, HintsAs>>,
    /// How many asks for the stream are under way.
    hints_running: Arc<AtomicUsize>,
    /// Set, each ask for the stream is made of this industry instead, and
    /// each poll of it is counted.
    hints_of: Mutex<Option<Counted>>,
    /// The sessions whose every ask but the stream's is refused as one
    /// that is over.
    reads_over: Mutex<BTreeSet<String>>,
    /// How long each read of the tickets takes, as industry slow to answer.
    tickets_wait: Mutex<std::time::Duration>,
    /// Set, the next filing computes its answer, waits here, and then
    /// answers: for a test that acts while the answer is on its way.
    file_held: Mutex<Option<ArmedHold>>,
    /// Each of the next ordered reads of the tickets answers the next of
    /// these documents, taken as the ask arrives and not as it finishes.
    tickets_next: Mutex<VecDeque<Value>>,
    /// Set, the first of the ordered reads waits, unanswered, until
    /// `tickets_open` lets it go; the reads after it are not held.
    tickets_holds: std::sync::atomic::AtomicBool,
    /// Lets the held ordered read answer at last.
    tickets_open: tokio::sync::Notify,
    /// How many held ordered reads are under way.
    tickets_running: std::sync::atomic::AtomicUsize,
    /// Set, the next filing dies once its answer is ready and its hold is
    /// let go, before the answer is handed back: the window of #468,
    /// industry has filed and no local write has begun.
    file_panic: std::sync::atomic::AtomicBool,
    /// What the fake filed, by draft id: industry files one item per draft
    /// id, however often it is asked for one it knows.
    filed_once: Mutex<HashMap<String, Filed>>,
    /// A keyed comment industry has posted: the same ticket, factory and
    /// key answer the first press's url, and nothing posts again.
    key_posts: Mutex<HashMap<String, Commented>>,
}

/// What the armed filing hold says when the test drops it with no filing
/// ever reaching it: its own cause, not the double-arm one (#468).
const HOLD_UNREACHED: &str =
    "hold_file: the armed filing hold was dropped with no filing ever reaching it";

/// What the armed filing hold says when a second one is armed while one
/// is armed: its own cause, not the never-reached one (#468).
const HOLD_DOUBLE_ARMED: &str =
    "hold_file: a second filing hold was armed while one was still armed";

/// The armed filing hold as the fake keeps it: the semaphore the filing
/// waits on, and the flag that says a filing reached it.
#[derive(Clone)]
struct ArmedHold {
    sem: Arc<tokio::sync::Semaphore>,
    reached: Arc<std::sync::atomic::AtomicBool>,
}

/// The armed filing hold as the test holds it. Dropped while still
/// armed, with no filing reached, it names itself at drop with the
/// fake's own sentence, rather than stall until the test's own gate
/// fails (#468).
pub struct FileHold {
    sem: Arc<tokio::sync::Semaphore>,
    reached: Arc<std::sync::atomic::AtomicBool>,
}

impl std::ops::Deref for FileHold {
    type Target = tokio::sync::Semaphore;
    fn deref(&self) -> &Self::Target {
        &self.sem
    }
}

impl Drop for FileHold {
    fn drop(&mut self) {
        if !self.reached.load(Ordering::SeqCst) {
            panic!("{HOLD_UNREACHED}");
        }
    }
}

impl FakeIndustry {
    /// Arm the filing hold: the next filing waits after its answer is
    /// ready, until the test adds a permit. The answer, the ticket number
    /// among it, exists while it waits. Arming a second hold while one
    /// is armed is a test bug, and the fake says so (#468).
    pub fn hold_file(&self) -> FileHold {
        let armed = ArmedHold {
            sem: Arc::new(tokio::sync::Semaphore::new(0)),
            reached: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let mut slot = self.file_held.lock().unwrap();
        debug_assert!(slot.is_none(), "{HOLD_DOUBLE_ARMED}");
        *slot = Some(armed.clone());
        drop(slot);
        FileHold {
            sem: armed.sem,
            reached: armed.reached,
        }
    }

    /// Set, the next filing dies after its answer and before the local
    /// writes: for the test of the window between industry's answer and
    /// those writes (#468).
    pub fn file_dies_in_the_window(&self) {
        self.file_panic.store(true, Ordering::SeqCst);
    }

    /// The draft ids the fake has filed: one item per id, however often
    /// the same draft was asked for again.
    pub fn filed_drafts(&self) -> Vec<String> {
        self.filed_once.lock().unwrap().keys().cloned().collect()
    }

    fn give(&self, factory: Option<&str>, ask: Ask, g: Given) {
        let factory = match factory {
            Some(f) => Some(f.to_owned()),
            None => ask.of_factory().then(|| "acme".to_owned()),
        };
        self.given.lock().unwrap().insert((factory, ask), g);
    }

    /// Industry's yes with document `doc`, on factory "acme": made into
    /// the method's port type, so a malformed `doc` is `Unreadable`, as
    /// the port says of an answer it cannot read.
    pub fn set(&self, ask: Ask, doc: Value) {
        self.give(None, ask, Given::Doc(doc));
    }

    pub fn set_on(&self, factory: &str, ask: Ask, doc: Value) {
        self.give(Some(factory), ask, Given::Doc(doc));
    }

    /// A no: `Down::..`, or `Refusal::new(why, said)`.
    pub fn fail(&self, ask: Ask, f: impl Into<Fail>) {
        self.give(None, ask, Given::Fail(f.into()));
    }

    pub fn fail_on(&self, factory: &str, ask: Ask, f: impl Into<Fail>) {
        self.give(Some(factory), ask, Given::Fail(f.into()));
    }

    /// Factory "acme" plans no releases.
    pub fn not_planned(&self) {
        self.give(None, Ask::Releases, Given::NotPlanned);
    }

    /// The tracker hides `factory` from the person.
    pub fn hidden(&self, factory: &str) {
        self.give(Some(factory), Ask::Access, Given::Hidden);
    }

    /// A comment on ticket `n` is not posted: the millwright waits on the
    /// ask in `doc`, which the comment would be taken as answering.
    pub fn ask_waits(&self, n: u64, doc: Value) {
        let w = serde_json::from_value(doc).expect("an ask that waits");
        self.give(None, Ask::Comment(n), Given::AskWaits(w));
    }

    /// A keyed comment on ticket `n` is on its way: industry posts nothing
    /// and answers 409 with its own sentence.
    pub fn comment_on_way(&self, n: u64) {
        self.give(None, Ask::Comment(n), Given::OnWay);
    }

    /// The keyed comments on ticket `n` industry actually posted.
    pub fn comment_posts(&self, n: u64) -> usize {
        self.key_posts
            .lock()
            .unwrap()
            .keys()
            .filter(|k| k.starts_with(&format!("{n} ")))
            .count()
    }

    /// Each time `ask` was asked, on any factory.
    pub fn calls(&self, ask: &Ask) -> Vec<Seen> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.ask == *ask)
            .cloned()
            .collect()
    }

    /// A count that grows with every ask industry hears.
    pub fn asked(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    /// Industry's stream answers `d` from now on, however often it is
    /// asked; `None` opens it again.
    pub fn hints_answer(&self, d: Option<Down>) {
        *self.hints_down.lock().unwrap() = d;
    }

    /// Industry takes each ask for its stream and does not answer it, while
    /// `held`, as a connection taken and never answered.
    pub fn hints_hold(&self, held: bool) {
        self.hints_held.store(held, Ordering::SeqCst);
    }

    /// Industry opens each stream asked for and drops it at once, while
    /// `flapping`.
    pub fn hints_flap(&self, flapping: bool) {
        self.hints_flap.store(flapping, Ordering::SeqCst);
    }

    /// An ask for the stream made as `session` answers `how` from now on,
    /// whatever the switches above say. One already `Held` hears it too.
    pub fn hints_answer_as(&self, session: &str, how: HintsAs) {
        self.hints_as
            .lock()
            .unwrap()
            .insert(session.to_owned(), how);
    }

    fn hints_for(&self, session: &str) -> Option<HintsAs> {
        self.hints_as.lock().unwrap().get(session).copied()
    }

    /// Every ask for the stream so far, in order.
    pub fn hints_asks(&self) -> Vec<HintsAsk> {
        self.hints_asks.lock().unwrap().clone()
    }

    /// How many asks for the stream are under way: neither answered nor
    /// let go.
    pub fn hints_running(&self) -> usize {
        self.hints_running.load(Ordering::SeqCst)
    }

    /// Each ask for the stream is made of `other` from now on; how many
    /// times such an ask has been polled, so a test can see one go on.
    pub fn hints_ask(&self, other: Arc<dyn Industry>) -> watch::Receiver<usize> {
        let (polled, polls) = watch::channel(0);
        *self.hints_of.lock().unwrap() = Some((other, polled));
        polls
    }

    /// How many streams are open that Obeya still holds.
    pub fn hints_open(&self) -> usize {
        let all = self.hints.lock().unwrap();
        all.iter().filter(|tx| !tx.is_closed()).count()
    }

    /// Every ask made as `session`, but for the stream, is refused from
    /// now on as a session that is over.
    pub fn reads_end(&self, session: &str) {
        self.reads_over.lock().unwrap().insert(session.to_owned());
    }

    /// Each read of the tickets takes `wait` from now on, as industry slow
    /// to answer; zero answers at once.
    pub fn tickets_take(&self, wait: std::time::Duration) {
        *self.tickets_wait.lock().unwrap() = wait;
    }

    /// Each of the next reads of the tickets answers the next of `docs`,
    /// taken as the ask arrives: a read held and answered late keeps the
    /// document it started with, however a later read answers, so a test
    /// can finish two refreshes out of order.
    pub fn tickets_in_order(&self, docs: impl IntoIterator<Item = Value>) {
        self.tickets_next.lock().unwrap().extend(docs);
    }

    /// The first of the ordered reads of the tickets is held, unanswered,
    /// until [`tickets_answer`](Self::tickets_answer);
    /// [`tickets_running`](Self::tickets_running) says it is under way.
    pub fn tickets_hold(&self) {
        self.tickets_holds.store(true, Ordering::SeqCst);
    }

    /// Lets the held ordered read answer at last.
    pub fn tickets_answer(&self) {
        self.tickets_open.notify_waiters();
    }

    /// How many held ordered reads of the tickets are under way.
    pub fn tickets_running(&self) -> usize {
        self.tickets_running.load(Ordering::SeqCst)
    }

    /// Industry ends every stream it has open, as a connection that drops.
    pub fn hints_end(&self) {
        self.hints.lock().unwrap().clear();
    }

    pub async fn hint(&self, h: Hint) {
        let all = self.hints.lock().unwrap().clone();
        for tx in all {
            let _ = tx.send(h.clone()).await;
        }
    }

    /// Keeps the ask, and gives what is set for it, if anything is.
    fn hear(
        &self,
        ask: Ask,
        session: Option<&str>,
        factory: Option<&str>,
        sent: Sent,
    ) -> Option<Given> {
        self.seen.lock().unwrap().push(Seen {
            ask: ask.clone(),
            session: session.map(str::to_owned),
            factory: factory.map(str::to_owned),
            sent,
        });
        if session.is_some_and(|s| self.reads_over.lock().unwrap().contains(s)) {
            return Some(Given::Fail(Down::SignIn.into()));
        }
        self.given
            .lock()
            .unwrap()
            .get(&(factory.map(str::to_owned), ask))
            .cloned()
    }

    fn hear_on(&self, ask: Ask, on: On<'_>, sent: Sent) -> Option<Given> {
        self.hear(ask, Some(on.session), Some(on.factory), sent)
    }
}

impl Industry for FakeIndustry {
    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        Box::pin(async move {
            let sent = Sent::Code {
                code: code.to_owned(),
                verifier: verifier.to_owned(),
            };
            answer(self.hear(Ask::Take, None, None, sent), doc)
        })
    }

    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move { answer(self.hear(Ask::Me, Some(session), None, Sent::Nothing), doc) })
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        Box::pin(async move {
            answer(
                self.hear(Ask::SignOut, Some(session), None, Sent::Nothing),
                doc,
            )
        })
    }

    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Access, on, Sent::Nothing) {
                Some(Given::Hidden) => Ok(Access::Hidden),
                None => Ok(Access::NotServed),
                g => answer(g, granted),
            }
        })
    }

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move {
            let queued: Option<Value> = self.tickets_next.lock().unwrap().pop_front();
            if queued.is_some() && self.tickets_holds.swap(false, Ordering::SeqCst) {
                self.tickets_running.fetch_add(1, Ordering::SeqCst);
                self.tickets_open.notified().await;
                self.tickets_running.fetch_sub(1, Ordering::SeqCst);
            }
            let wait = *self.tickets_wait.lock().unwrap();
            tokio::time::sleep(wait).await;
            let g = self.hear_on(Ask::Tickets, on, Sent::Nothing);
            match queued {
                Some(given) => answer(Some(Given::Doc(given)), doc),
                None => answer(g, doc),
            }
        })
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Releases, on, Sent::Nothing) {
                Some(Given::NotPlanned) => Ok(Board::NotPlanned {
                    said: read::NO_RELEASES.to_owned(),
                }),
                g => answer(g, board),
            }
        })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>> {
        Box::pin(async move { answer(self.hear_on(Ask::Ticket(n), on, Sent::Nothing), ticket) })
    }

    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        Box::pin(
            async move { answer(self.hear_on(Ask::Console(n), on, Sent::Offset(offset)), doc) },
        )
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        Box::pin(async move { answer(self.hear_on(Ask::Flow(n), on, Sent::Nothing), doc) })
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        Box::pin(async move { answer(self.hear_on(Ask::MayReport, on, Sent::Nothing), doc) })
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>> {
        Box::pin(async move { answer(self.hear_on(Ask::Skills, on, Sent::Nothing), doc) })
    }

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        Box::pin(async move { answer(self.hear_on(Ask::Plan, on, Sent::Nothing), answered) })
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        Box::pin(async move {
            answer(
                self.hear_on(Ask::Apply, on, Sent::Apply(ask.clone())),
                answered,
            )
        })
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        Box::pin(async move {
            answer(
                self.hear_on(Ask::Move, on, Sent::Move(ask.clone())),
                answered,
            )
        })
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move { answer(self.hear_on(Ask::Prepare, on, Sent::Kind(kind)), answered) })
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move { answer(self.hear_on(Ask::Release, on, Sent::Kind(kind)), answered) })
    }

    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move {
            answer(
                self.hear_on(Ask::Press(n), on, Sent::Press(press.clone())),
                answered,
            )
        })
    }

    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a Close) -> Fut<'a, Result<Closed, Fail>> {
        Box::pin(async move {
            answer(
                self.hear_on(Ask::Close(n), on, Sent::Close(close.clone())),
                closed,
            )
        })
    }

    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        Box::pin(async move {
            answer(
                self.hear_on(Ask::AddPoint(n), on, Sent::Point(point.to_owned())),
                doc,
            )
        })
    }

    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        Box::pin(async move {
            answer(
                self.hear_on(Ask::Change(n), on, Sent::Change(ask.clone())),
                doc,
            )
        })
    }

    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>> {
        Box::pin(async move {
            let a = match self.hear_on(Ask::Comment(n), on, Sent::Comment(ask.clone())) {
                Some(Given::AskWaits(w)) => Ok(Comment::AskWaits(w)),
                Some(Given::OnWay) => Ok(Comment::OnWay),
                g => answer(g, posted),
            };
            // Industry keeps a keyed press: a repeat answers the first
            // press's url and posts nothing more. The fake scopes by the
            // ticket, factory and key; industry scopes by the login too,
            // which the fake does not resolve from a session.
            if let Some(key) = &ask.key {
                let held = format!("{n} {} {key}", on.factory);
                let mut once = self.key_posts.lock().unwrap();
                if let Some(done) = once.get(&held) {
                    return Ok(Comment::Posted(done.clone()));
                }
                if let Ok(Comment::Posted(c)) = &a {
                    once.insert(held, c.clone());
                }
            }
            a
        })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        Box::pin(async move {
            let a: Result<Filed, Fail> =
                answer(self.hear_on(Ask::File, on, Sent::File(ask.clone())), doc);
            // Industry dedups by the draft id: one draft files one item,
            // however often it is asked for one it already filed.
            let kept = match &a {
                Ok(filed) => {
                    let mut once = self.filed_once.lock().unwrap();
                    match once.get(&ask.draft) {
                        Some(kept) => Some(kept.clone()),
                        None => {
                            once.insert(ask.draft.clone(), filed.clone());
                            None
                        }
                    }
                }
                Err(_) => None,
            };
            let a = kept.map_or(a, Ok);
            let held = self.file_held.lock().unwrap().take();
            if let Some(held) = held {
                let _ = held.sem.acquire().await;
                held.reached.store(true, Ordering::SeqCst);
            }
            if self.file_panic.swap(false, Ordering::SeqCst) {
                panic!(
                    "fake industry: the filing died after industry's answer and before the writes"
                );
            }
            a
        })
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move {
            answer(
                self.hear_on(Ask::Report, on, Sent::Report(ask.clone())),
                doc,
            )
        })
    }

    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            self.streams.fetch_add(1, Ordering::SeqCst);
            let _running = Running::new(&self.hints_running);
            let asks = {
                let mut asks = self.hints_asks.lock().unwrap();
                asks.push(HintsAsk {
                    session: on.session.to_owned(),
                    at: tokio::time::Instant::now(),
                });
                asks.len()
            };
            let other = self.hints_of.lock().unwrap().clone();
            if let Some((other, polled)) = other {
                let mut ask = other.hints(on);
                return std::future::poll_fn(|cx| {
                    polled.send_modify(|n| *n += 1);
                    ask.as_mut().poll(cx)
                })
                .await;
            }
            if self.hints_for(on.session).is_some() && asks > HINTS_MOST {
                return std::future::pending().await;
            }
            while self.hints_for(on.session) == Some(HintsAs::Held) {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            match self.hints_for(on.session) {
                Some(HintsAs::Down(d)) => return Err(d),
                Some(_) => {
                    let (tx, rx) = mpsc::channel(16);
                    self.hints.lock().unwrap().push(tx);
                    return Ok(rx);
                }
                None => {}
            }
            while self.hints_held.load(Ordering::SeqCst) {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            if let Some(d) = *self.hints_down.lock().unwrap() {
                return Err(d);
            }
            let (tx, rx) = mpsc::channel(16);
            if self.hints_flap.load(Ordering::SeqCst) {
                let _ = tx.try_send(Hint::Queue);
                return Ok(rx);
            }
            self.hints.lock().unwrap().push(tx);
            Ok(rx)
        })
    }
}

/// How [`Script`] fails one ask, as the gateway would.
#[derive(Clone, Copy, Debug)]
pub enum ModelPlay {
    /// The model is busy (the gateway's 429 or 503).
    Busy,
    /// The model takes the ask and never answers: the gateway's own wait
    /// runs out, so the ask is `Failure::Other`.
    TimedOut,
    /// The model answers, and its answer cannot be read; it costs `tokens`.
    Unreadable { tokens: u64 },
}

/// A model that answers from a queue, and keeps what it was asked: each
/// round's messages and the tools on offer. A queue run dry fails the ask.
#[derive(Default)]
pub struct Script {
    answers: Mutex<VecDeque<Result<Answer, Failure>>>,
    /// When set, every call waits for it first: a turn held in flight.
    pub gate: Mutex<Option<Arc<tokio::sync::Notify>>>,
    pub asked: Mutex<Vec<Vec<Message>>>,
    pub tools: Mutex<Vec<Vec<ToolSpec>>>,
}

impl Script {
    pub fn push(&self, a: Answer) {
        self.answers.lock().unwrap().push_back(Ok(a));
    }

    /// The next ask fails as `p` plays it.
    pub fn fails(&self, p: ModelPlay) {
        let f = match p {
            ModelPlay::Busy => Failure::Busy,
            ModelPlay::TimedOut => Failure::Other,
            ModelPlay::Unreadable { tokens } => Failure::Unreadable { tokens },
        };
        self.answers.lock().unwrap().push_back(Err(f));
    }

    pub fn says(&self, text: &str) {
        self.push(says(text));
    }

    /// The names of the tools on offer, round by round.
    pub fn offered(&self) -> Vec<Vec<&'static str>> {
        let tools = self.tools.lock().unwrap();
        tools
            .iter()
            .map(|round| round.iter().map(|t| t.name).collect())
            .collect()
    }
}

/// The tools' results in `round`, in the order the model reads them.
pub fn results(round: &[Message]) -> Vec<&str> {
    round
        .iter()
        .filter_map(|m| match m {
            Message::Tool { result, .. } => Some(result.as_str()),
            _ => None,
        })
        .collect()
}

pub fn says(text: &str) -> Answer {
    Answer {
        text: Some(text.to_owned()),
        calls: vec![],
        tokens: 10,
        cut: false,
    }
}

pub fn calls(text: &str, list: &[(&str, Value)]) -> Answer {
    Answer {
        text: Some(text.to_owned()),
        calls: list
            .iter()
            .enumerate()
            .map(|(i, (name, args))| ToolCall {
                id: format!("c{i}"),
                name: (*name).to_owned(),
                args: Args::parse(&args.to_string()),
            })
            .collect(),
        tokens: 10,
        cut: false,
    }
}

impl Model for Script {
    fn ask<'a>(
        &'a self,
        messages: &'a [Message],
        tools: &'a [ToolSpec],
    ) -> Fut<'a, Result<Answer, Failure>> {
        Box::pin(async move {
            let gate = self.gate.lock().unwrap().clone();
            if let Some(g) = gate {
                g.notified().await;
            }
            self.asked.lock().unwrap().push(messages.to_vec());
            self.tools.lock().unwrap().push(tools.to_vec());
            self.answers
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Err(Failure::Other))
        })
    }
}

/// How [`FakeMemory`] fails, as `FakeIndustry` sets a failure per ask.
#[derive(Clone, Copy, Debug)]
pub enum MemoryPlay {
    /// Memory never answers: the adapter's own wait runs out, so the call
    /// is `Down`.
    Never,
    /// Memory answers, as it would, after the wait.
    Late(std::time::Duration),
    /// Memory answers in a shape it cannot read.
    Unreadable,
    /// Memory answers, and says no, as vipune does when it ends without
    /// success.
    Refused,
    /// The search by meaning is down, as when vipune cannot be started;
    /// every other call answers.
    MeaningDown,
}

/// The person's memory as the tests set it: the local index on the test's
/// stores, unless a play is set, which every call then plays.
pub struct FakeMemory {
    local: LocalMemory,
    play: Mutex<Option<MemoryPlay>>,
    /// How many calls memory heard.
    pub heard: AtomicUsize,
    /// What forgetting a chat, or everything, does first.
    pub at_forget: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl FakeMemory {
    pub fn new(index: Arc<dyn Index>) -> FakeMemory {
        FakeMemory {
            local: LocalMemory::new(index),
            play: Mutex::new(None),
            heard: AtomicUsize::new(0),
            at_forget: Mutex::new(None),
        }
    }

    fn reach_forget(&self) {
        let at = self.at_forget.lock().unwrap().clone();
        if let Some(f) = at {
            f();
        }
    }

    pub fn play(&self, p: MemoryPlay) {
        *self.play.lock().unwrap() = Some(p);
    }

    /// Memory answers again, as the local index does.
    pub fn answers(&self) {
        *self.play.lock().unwrap() = None;
    }

    /// What the play does before the local index answers.
    fn hear(&self) -> Result<(), memory::Fail> {
        self.heard.fetch_add(1, Ordering::SeqCst);
        match *self.play.lock().unwrap() {
            Some(MemoryPlay::Never) => Err(memory::Fail::Down),
            Some(MemoryPlay::Late(wait)) => {
                std::thread::sleep(wait);
                Ok(())
            }
            Some(MemoryPlay::Unreadable) => Err(memory::Fail::Unreadable),
            Some(MemoryPlay::Refused) => Err(memory::Fail::Refused),
            Some(MemoryPlay::MeaningDown) | None => Ok(()),
        }
    }
}

impl Memory for FakeMemory {
    fn kind(&self) -> memory::Kind {
        memory::Kind::Personal
    }

    fn add(&self, login: &str, doc: &Doc) -> Result<(), memory::Fail> {
        self.hear()?;
        self.local.add(login, doc)
    }

    fn search_words(
        &self,
        login: &str,
        words: &str,
        limit: usize,
    ) -> Result<Vec<Hit>, memory::Fail> {
        self.hear()?;
        self.local.search_words(login, words, limit)
    }

    fn search_meaning(
        &self,
        login: &str,
        words: &str,
        limit: usize,
    ) -> Result<Vec<Hit>, memory::Fail> {
        self.hear()?;
        if matches!(*self.play.lock().unwrap(), Some(MemoryPlay::MeaningDown)) {
            return Err(memory::Fail::Down);
        }
        self.local.search_meaning(login, words, limit)
    }

    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), memory::Fail> {
        self.reach_forget();
        self.hear()?;
        self.local.remove(login, factory, cid)
    }

    fn clear(&self, login: &str) -> Result<(), memory::Fail> {
        self.reach_forget();
        self.hear()?;
        self.local.clear(login)
    }
}

/// Which part of the store [`FakeStore`] fails, and how. Every row the
/// fake answers lives in its own memory (OB-77f, R7): a play is the only
/// way a test breaks it, as the plays of the other fakes are.
#[derive(Clone, Copy, Debug)]
pub enum StorePlay {
    /// The file every person shares fails its reads, and the sharing of
    /// a command, with this outcome.
    Shared(StoreFail),
    /// A person's own store cannot be opened, as when its file is busy,
    /// broken or not a store: every own part, memory's index and the
    /// opening gate all answer it.
    Person(StoreFail),
    /// The removal of a chat and the clearing of a history fail with this
    /// outcome; every read, and memory's index, still answer.
    Removal(StoreFail),
    /// The removal of a chat and the clearing of a history are committed,
    /// and a step after the commit fails with this outcome.
    AfterRemoval(StoreFail),
    /// A chat's debug records fail with this outcome, keeping and reading
    /// both: they are kept in the fake's memory, not in a file (OB-77b).
    Records(StoreFail),
}

/// One chat's debug records as the fake keeps them: each row (at, kind
/// word, data as written), as the real store keeps a row.
type RecordRows = Vec<(i64, String, String)>;

/// A chat row as the fake keeps it: the row itself, and the count of
/// turns under way the real file keeps beside it.
struct ChatRow {
    chat: Chat,
    waiting: u32,
}

/// A line row as the fake keeps it, its data as the real store keeps it:
/// written text read back through [`LineData::of`].
struct LineRow {
    at: i64,
    who: Speaker,
    text: String,
    data: Option<String>,
}

/// One of the person's own commands as the fake keeps it.
struct CommandRow {
    factory: String,
    name: String,
    text: String,
    shared: bool,
    cid: Option<String>,
}

/// A person's own rows as the fake keeps them, each part in the order
/// the real store's reads return it (OB-77f, R7): the chats as kept, so
/// the newest-first list and the helper naming see them as the file's
/// `rowid` order does, the lines of each chat in sequence, and the rest
/// of the person's file beside them.
#[derive(Default)]
struct OwnRows {
    chats: Vec<ChatRow>,
    lines: HashMap<String, Vec<LineRow>>,
    /// Attachments by file id: the chat it belongs to, its name, kind
    /// and size, as the file's `files` table keeps them.
    files: HashMap<String, (String, String, String, u64)>,
    commands: Vec<CommandRow>,
    anchors: HashMap<String, Anchors>,
    toured: bool,
    /// Recently opened tickets: (factory, issue, when).
    recent: Vec<(String, u64, i64)>,
    /// The uses the limits count: (when, the use's word, amount).
    uses: Vec<(i64, String, u64)>,
    /// The memory index's lines, as kept.
    memory: Vec<Doc>,
}

/// The rows of the file every person shares as the fake keeps them: the
/// people who have been here, in the order they were first seen, the
/// watch rows, and the shared commands in the order they were shared.
/// The store's file key is opaque to every caller, so the fake uses the
/// login itself for it: the round trip from `watchers` to `login_of`
/// stays inside the fake, as it does inside the store's files.
#[derive(Default)]
struct SharedRows {
    people: Vec<(String, String)>,
    /// (key, factory, issue, chat id).
    watch: Vec<(String, String, u64, String)>,
    /// (factory, name, author, text).
    commands: Vec<(String, String, String, String)>,
}

/// The fake's own rows for one person, held over the map that keeps
/// every person's rows (this toolchain's `MutexGuard::map` is unstable).
struct OwnGuard<'a> {
    all: std::sync::MutexGuard<'a, HashMap<String, OwnRows>>,
    login: String,
}

impl std::ops::Deref for OwnGuard<'_> {
    type Target = OwnRows;
    fn deref(&self) -> &OwnRows {
        self.all
            .get(&self.login)
            .expect("asked before the opening registered the person")
    }
}

impl std::ops::DerefMut for OwnGuard<'_> {
    fn deref_mut(&mut self) -> &mut OwnRows {
        self.all
            .get_mut(&self.login)
            .expect("asked before the opening registered the person")
    }
}

/// The store as the tests set it: rows in its own memory, and failures
/// only where a test plays one (OB-77f, R7). The real store is under
/// nothing: `World` asks the fake itself, and the worlds that must see
/// what the adapter cannot read ask the adapter, `World::over_real_store`.
pub struct FakeStore {
    play: Mutex<Option<StorePlay>>,
    /// How many times a person's own store was asked for, failed or not.
    pub opened: AtomicUsize,
    /// A person's own rows, by lower-cased login.
    own: Mutex<HashMap<String, OwnRows>>,
    shared: Mutex<SharedRows>,
    /// A chat's debug records, kept in memory since OB-77b: per login and
    /// chat, in the order they were kept.
    records: Mutex<HashMap<(String, String), RecordRows>>,
    /// Where the fake says a person's own folder is, for memory's `home`.
    home: PathBuf,
    /// Whether the world asks this fake: a world that serves the real
    /// adapter holds a fake no play may be set on.
    plugged: bool,
    /// What an upload, a removal or a clearing does first.
    pub at_files: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl FakeStore {
    pub fn new(home: &Path) -> FakeStore {
        FakeStore {
            play: Mutex::new(None),
            opened: AtomicUsize::new(0),
            own: Mutex::new(HashMap::new()),
            shared: Mutex::new(SharedRows::default()),
            records: Mutex::new(HashMap::new()),
            home: home.to_owned(),
            plugged: true,
            at_files: Mutex::new(None),
        }
    }

    fn reach_files(&self) {
        let at = self.at_files.lock().unwrap().clone();
        if let Some(f) = at {
            f();
        }
    }

    /// The fake of a world that asks the real store: it answers nothing
    /// and takes no play, so a play set on it says so instead of being
    /// quietly ignored.
    pub(super) fn unplugged() -> FakeStore {
        let mut f = FakeStore::new(Path::new("/nonexistent-obeya-fake"));
        f.plugged = false;
        f
    }

    pub fn play(&self, p: StorePlay) {
        assert!(
            self.plugged,
            "this world asks the real store: its plays are the file's"
        );
        *self.play.lock().unwrap() = Some(p);
    }

    /// The store answers again, as the real one does.
    pub fn answers(&self) {
        assert!(
            self.plugged,
            "this world asks the real store: its plays are the file's"
        );
        *self.play.lock().unwrap() = None;
    }

    /// The draft of a chat becomes a row that does not parse: `text` is
    /// kept as stored, as the real file keeps a damaged one, and reads
    /// unreadable, never absent (OB-73).
    pub fn corrupt_draft(&self, login: &str, cid: &str, text: &str) {
        self.set(login, cid, {
            let text = text.to_owned();
            move |c| c.draft = Some(StoredDraft::Unreadable(text))
        })
        .unwrap();
    }

    /// A kept file as the rows keep it, for the cap tests: the size is
    /// given, so a test fills the cap without making the bytes.
    pub fn seed_file(&self, login: &str, cid: &str, id: &str, name: &str, size: u64) {
        let mut rows = self.rows(login);
        rows.files.insert(
            id.to_owned(),
            (cid.to_owned(), name.to_owned(), String::new(), size),
        );
    }

    fn played(&self) -> Option<StorePlay> {
        *self.play.lock().unwrap()
    }

    fn shared_play(&self) -> Result<(), StoreFail> {
        match self.played() {
            Some(StorePlay::Shared(f)) => Err(f),
            _ => Ok(()),
        }
    }

    /// A call to a person's own part, heard once before any row is read
    /// or kept (the OB-77b lesson: no lock is held across it): the play
    /// of a person's store that cannot be opened, and the opening itself,
    /// which notes that the person has been here. `counted` is the
    /// opening gate's and memory's index's way, which counts the ask in
    /// `opened` as the old pass-through to the real store did.
    fn ask(&self, login: &str, counted: bool) -> Result<(), StoreFail> {
        if counted {
            self.opened.fetch_add(1, Ordering::SeqCst);
        }
        if let Some(StorePlay::Person(f)) = self.played() {
            return Err(f);
        }
        self.own
            .lock()
            .unwrap()
            .entry(login.to_lowercase())
            .or_default();
        // As the real opening does: a person seen gets a row in the file
        // every person shares, so `login_of` answers for the watchers.
        let key = login.to_lowercase();
        let mut shared = self.shared.lock().unwrap();
        if !shared.people.iter().any(|(k, _)| *k == key) {
            shared.people.push((key, login.to_lowercase()));
        }
        Ok(())
    }

    /// A removal or a clearing: the removal play first, then a person's
    /// store that cannot be opened, as the real removal opens it.
    fn removal(&self, login: &str) -> Result<(), StoreFail> {
        self.reach_files();
        if let Some(StorePlay::Removal(f)) = self.played() {
            return Err(f);
        }
        self.ask(login, false)
    }

    /// Record-keeping and record-reading answer with this outcome when the
    /// play names records, and as a person's own store does otherwise.
    fn records_play(&self, login: &str) -> Result<(), StoreFail> {
        if let Some(StorePlay::Records(f)) = self.played() {
            return Err(f);
        }
        self.ask(login, false)
    }

    /// The real removal's outcome, with the step after its commit failed
    /// when the play says so.
    fn after<T>(&self, mut r: Removal<T>) -> Removal<T> {
        if let Some(StorePlay::AfterRemoval(f)) = self.played() {
            r.after.get_or_insert(f);
        }
        r
    }

    /// The fake's own rows for a person, once the opening has been heard.
    fn rows(&self, login: &str) -> OwnGuard<'_> {
        OwnGuard {
            all: self.own.lock().unwrap(),
            login: login.to_lowercase(),
        }
    }

    /// Everything of one chat, out of the person's rows: the chat, its
    /// lines and attachments, the memory rows that name it, and the note
    /// the commands keep of it. As the real removal's one transaction,
    /// ownership first: those other rows are named by id alone, so the
    /// chat's own factory is checked before any of them is taken, and a
    /// call naming no chat of the factory leaves every row standing
    /// (OB-77g).
    fn drop_chat_rows(rows: &mut OwnRows, factory: &str, cid: &str) -> bool {
        if !rows
            .chats
            .iter()
            .any(|c| c.chat.factory == factory && c.chat.cid == cid)
        {
            return false;
        }
        rows.chats
            .retain(|c| !(c.chat.factory == factory && c.chat.cid == cid));
        rows.lines.remove(cid);
        rows.files.retain(|_, (chat, ..)| chat != cid);
        rows.memory.retain(|d| d.cid != cid);
        for c in &mut rows.commands {
            if c.cid.as_deref() == Some(cid) {
                c.cid = None;
            }
        }
        true
    }

    /// One field of a chat set, and its version up: a chat that is not
    /// there is a write that failed, as the file's missing row says.
    fn set(&self, login: &str, cid: &str, field: impl FnOnce(&mut Chat)) -> Result<u32, StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        let Some(c) = rows.chats.iter_mut().find(|c| c.chat.cid == cid) else {
            return Err(StoreFail::Unwritable);
        };
        field(&mut c.chat);
        c.chat.version += 1;
        Ok(c.chat.version)
    }

    /// Everything of a history, out of the person's rows, and what it
    /// removed. As the real clearing's one transaction: anchors and own
    /// commands stay, without the chats they were made in.
    fn clear_rows(rows: &mut OwnRows) -> Cleared {
        let out = Cleared {
            chats: rows.chats.len() as u64,
            drafts: rows
                .chats
                .iter()
                .filter(|c| c.chat.draft.is_some() && c.chat.filed.is_none())
                .count() as u64,
            pins: rows
                .chats
                .iter()
                .filter(|c| c.chat.pinned_at.is_some())
                .count() as u64,
            recent: rows.recent.len() as u64,
        };
        rows.chats.clear();
        rows.lines.clear();
        rows.files.clear();
        rows.memory.clear();
        rows.recent.clear();
        for c in &mut rows.commands {
            c.cid = None;
        }
        out
    }

    /// Every record of `login`, kept or to be read, out of the fake.
    fn drop_records(&self, login: &str, cid: Option<&str>) {
        let key = login.to_lowercase();
        self.records
            .lock()
            .unwrap()
            .retain(|(l, c), _| *l != key || cid.is_some_and(|want| *c != want));
    }

    fn line_of(seq: u64, row: &LineRow) -> Line {
        Line {
            seq,
            at: row.at,
            who: row.who.clone(),
            text: row.text.clone(),
            data: LineData::of(row.data.as_deref()),
        }
    }
}

/// Memory's index in the fake's own memory, behind the play of a person's
/// store (OB-77f, R7): a line is kept only while its chat is there, as
/// the real index's `remember` promises (AGENTS rule 3), a line's words
/// are matched as the port says, and the index's folder is the fake's.
impl Index for FakeStore {
    fn keep(&self, login: &str, doc: &Doc) -> Result<bool, memory::Fail> {
        self.ask(login, true).map_err(|_| memory::Fail::Down)?;
        let mut rows = self.rows(login);
        let there = rows
            .chats
            .iter()
            .any(|c| c.chat.factory == doc.factory && c.chat.cid == doc.cid);
        if there {
            rows.memory.push(doc.clone());
        }
        Ok(there)
    }

    fn find(&self, login: &str, find: &Find, limit: usize) -> Result<Vec<Doc>, memory::Fail> {
        self.ask(login, true).map_err(|_| memory::Fail::Down)?;
        let rows = self.rows(login);
        Ok(rows
            .memory
            .iter()
            .filter(|d| FakeIndex::matches(find, &d.text))
            .take(limit)
            .cloned()
            .collect())
    }

    fn kept(&self, login: &str) -> Result<Vec<Doc>, memory::Fail> {
        self.ask(login, true).map_err(|_| memory::Fail::Down)?;
        Ok(self.rows(login).memory.clone())
    }

    fn forget(&self, login: &str, factory: &str, cid: &str) -> Result<(), memory::Fail> {
        self.ask(login, true).map_err(|_| memory::Fail::Down)?;
        // The file drops the rows of one factory and one chat (OB-77g,
        // R7): a row of another factory with the same id stands.
        self.rows(login)
            .memory
            .retain(|d| !(d.factory == factory && d.cid == cid));
        Ok(())
    }

    fn forget_all(&self, login: &str) -> Result<(), memory::Fail> {
        self.ask(login, true).map_err(|_| memory::Fail::Down)?;
        self.rows(login).memory.clear();
        Ok(())
    }

    fn home(&self, login: &str) -> Result<PathBuf, memory::Fail> {
        self.ask(login, true).map_err(|_| memory::Fail::Down)?;
        Ok(self.home.join(login.to_lowercase()))
    }
}

/// The whole store as the port asks it (OB-77f, R2): the opening gate
/// counts the ask in `opened`, as the pass-through to the real store did.
impl Store for FakeStore {
    fn own(&self, login: &str) -> Result<(), StoreFail> {
        self.ask(login, true)
    }
}

/// The file every person shares (OB-77f, R2): the watch rows, the shared
/// commands and the people who have been here, in the fake's own memory.
/// The plays of the shared file are heard as the real reads and the
/// sharing of a command fail; noting a watch row answers on, as it did.
impl Shared for FakeStore {
    fn login_of(&self, key: &str) -> Result<Option<String>, StoreFail> {
        self.shared_play()?;
        Ok(self
            .shared
            .lock()
            .unwrap()
            .people
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, l)| l.clone()))
    }

    fn watch(&self, login: &str, factory: &str, issue: u64, cid: &str) -> Result<(), StoreFail> {
        let key = login.to_lowercase();
        let mut shared = self.shared.lock().unwrap();
        let row = (key.clone(), factory.to_owned(), issue, cid.to_owned());
        if !shared.watch.contains(&row) {
            shared.watch.push(row);
        }
        Ok(())
    }

    fn watchers(&self, factory: &str, issue: u64) -> Result<Vec<(String, String)>, StoreFail> {
        self.shared_play()?;
        Ok(self
            .shared
            .lock()
            .unwrap()
            .watch
            .iter()
            .filter(|(_, f, n, _)| f == factory && *n == issue)
            .map(|(k, _, _, cid)| (k.clone(), cid.clone()))
            .collect())
    }

    fn watched(&self, login: &str, factory: &str) -> Result<BTreeSet<u64>, StoreFail> {
        self.shared_play()?;
        let key = login.to_lowercase();
        Ok(self
            .shared
            .lock()
            .unwrap()
            .watch
            .iter()
            .filter(|(k, f, _, _)| *k == key && f == factory)
            .map(|(_, _, n, _)| *n)
            .collect())
    }

    fn shared_commands(&self, factory: &str) -> Result<Vec<Command>, StoreFail> {
        self.shared_play()?;
        Ok(self
            .shared
            .lock()
            .unwrap()
            .commands
            .iter()
            .filter(|(f, _, _, _)| f == factory)
            .map(|(_, name, by, text)| Command {
                name: name.clone(),
                text: text.clone(),
                by: Some(by.clone()),
                cid: None,
                shared: true,
                builtin: false,
            })
            .collect())
    }

    fn share_command(
        &self,
        factory: &str,
        name: &str,
        by: &str,
        text: Option<&str>,
        _at: i64,
    ) -> Result<(), StoreFail> {
        self.shared_play()?;
        let mut shared = self.shared.lock().unwrap();
        match text {
            Some(text) => {
                let row = (
                    factory.to_owned(),
                    name.to_owned(),
                    by.to_owned(),
                    text.to_owned(),
                );
                match shared
                    .commands
                    .iter_mut()
                    .find(|(f, n, b, _)| *f == row.0 && *n == row.1 && *b == row.2)
                {
                    // A re-sharing changes the text where the row stands,
                    // as the real file's update does: the order it was
                    // shared in is the order `shared_commands` reads.
                    Some(slot) => slot.3 = text.to_owned(),
                    None => shared.commands.push(row),
                }
            }
            None => shared
                .commands
                .retain(|(f, n, b, _)| !(f == factory && n == name && b == by)),
        }
        Ok(())
    }

    /// Removes one chat of `login` and everything of it, asking the
    /// fake's own chats, lines, records and ledger maps (OB-77f): the
    /// rows go as the real store's one transaction takes them, then the
    /// watch row, then the record rows.
    fn remove_chat(
        &self,
        login: &str,
        factory: &str,
        cid: &str,
    ) -> Result<Removal<bool>, StoreFail> {
        self.removal(login)?;
        let done = {
            let mut rows = self.rows(login);
            FakeStore::drop_chat_rows(&mut rows, factory, cid)
        };
        if done {
            self.drop_records(login, Some(cid));
            let key = login.to_lowercase();
            self.shared
                .lock()
                .unwrap()
                .watch
                .retain(|(k, _, _, c)| !(*k == key && *c == cid));
        }
        // The real store checkpoints after a removal that removed
        // something, and answers `after: None` for a removal of nothing
        // (shared.rs's `if out.done`, person.rs's `gone.then`).
        if !done {
            return Ok(Removal {
                done: false,
                after: None,
            });
        }
        Ok(self.after(Removal { done, after: None }))
    }

    /// Clears `login`'s history in every factory, asking the fake's own
    /// maps: what the real clearing takes and what it leaves is its
    /// `clear_rows`; the watch rows and the record rows go with it.
    fn clear(&self, login: &str) -> Result<Removal<Cleared>, StoreFail> {
        self.removal(login)?;
        let out = {
            let mut rows = self.rows(login);
            FakeStore::clear_rows(&mut rows)
        };
        self.drop_records(login, None);
        let key = login.to_lowercase();
        self.shared
            .lock()
            .unwrap()
            .watch
            .retain(|(k, ..)| *k != key);
        Ok(self.after(Removal {
            done: out,
            after: None,
        }))
    }

    fn people(&self) -> Result<Vec<(String, String)>, StoreFail> {
        self.shared_play()?;
        Ok(self.shared.lock().unwrap().people.clone())
    }
}

/// A person's chats (OB-77c, R2; the rows the fake's own since OB-77f,
/// R7): the play of a person's store that cannot be opened is heard once,
/// before any row is read or kept, and the rows answer from the fake's
/// memory, newest first as the file's `at DESC, rowid DESC` reads them.
impl Chats for FakeStore {
    fn chats(&self, login: &str, factory: &str) -> Result<Vec<Chat>, StoreFail> {
        self.ask(login, false)?;
        let rows = self.rows(login);
        let mut seen: Vec<(usize, Chat)> = rows
            .chats
            .iter()
            .enumerate()
            .filter(|(_, c)| c.chat.factory == factory)
            .map(|(i, c)| (i, c.chat.clone()))
            .collect();
        seen.sort_by(|(ia, a), (ib, b)| (a.at, *ia).cmp(&(b.at, *ib)).reverse());
        Ok(seen.into_iter().map(|(_, c)| c).collect())
    }

    fn chat(&self, login: &str, factory: &str, cid: &str) -> Result<Option<Chat>, StoreFail> {
        self.ask(login, false)?;
        Ok(self
            .rows(login)
            .chats
            .iter()
            .find(|c| c.chat.factory == factory && c.chat.cid == cid)
            .map(|c| c.chat.clone()))
    }

    fn chat_about(&self, login: &str, factory: &str, n: u64) -> Result<Option<Chat>, StoreFail> {
        self.ask(login, false)?;
        Ok(self
            .rows(login)
            .chats
            .iter()
            .filter(|c| {
                c.chat.factory == factory
                    && c.chat.ticket == Some(n)
                    && matches!(c.chat.kind, ChatKind::Ticket | ChatKind::Epic)
            })
            .max_by_key(|c| c.chat.at)
            .map(|c| c.chat.clone()))
    }

    fn has_cid(&self, login: &str, cid: &str) -> Result<bool, StoreFail> {
        self.ask(login, false)?;
        Ok(self.rows(login).chats.iter().any(|c| c.chat.cid == cid))
    }

    #[allow(clippy::too_many_arguments)] // the chat's own naming, as a chat is made.
    fn make_chat(
        &self,
        login: &str,
        factory: &str,
        cid: &str,
        kind: ChatKind,
        ticket: Option<u64>,
        title: Option<String>,
        at: i64,
    ) -> Result<Option<Chat>, StoreFail> {
        self.ask(login, false)?;
        if !obeya_core::decide::refs::is_chat_id(cid) {
            return Ok(None);
        }
        let mut rows = self.rows(login);
        if rows.chats.iter().any(|c| c.chat.cid == cid) {
            return Ok(None);
        }
        let used: Vec<&str> = rows
            .chats
            .iter()
            .filter(|c| c.chat.factory == factory)
            .map(|c| c.chat.helper.as_str())
            .collect();
        let c = Chat {
            helper: obeya_core::decide::naming::helper_name(cid, &used).to_owned(),
            cid: cid.to_owned(),
            factory: factory.to_owned(),
            title,
            kind,
            ticket,
            draft: None,
            kept: false,
            filed: None,
            pinned_at: None,
            unread: None,
            at,
            version: 1,
        };
        rows.chats.push(ChatRow {
            chat: c.clone(),
            waiting: 0,
        });
        Ok(Some(c))
    }

    fn add_chat(&self, login: &str, chat: &Chat) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        if rows.chats.iter().any(|c| c.chat.cid == chat.cid) {
            // The file's primary key is the one thing two chats of one
            // person can never share: keeping a second is a write that
            // failed, as the real insert's constraint error says.
            return Err(StoreFail::Unwritable);
        }
        rows.chats.push(ChatRow {
            chat: chat.clone(),
            waiting: 0,
        });
        Ok(())
    }

    fn turn_started(&self, login: &str, cid: &str) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        if let Some(c) = self
            .rows(login)
            .chats
            .iter_mut()
            .find(|c| c.chat.cid == cid)
        {
            c.waiting += 1;
        }
        Ok(())
    }

    fn turn_ended(&self, login: &str, cid: &str) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        if let Some(c) = self
            .rows(login)
            .chats
            .iter_mut()
            .find(|c| c.chat.cid == cid)
        {
            c.waiting = c.waiting.saturating_sub(1);
        }
        Ok(())
    }

    fn turns_under_way(&self, login: &str) -> Result<Vec<String>, StoreFail> {
        self.ask(login, false)?;
        let mut cids: Vec<String> = self
            .rows(login)
            .chats
            .iter()
            .filter(|c| c.waiting > 0)
            .map(|c| c.chat.cid.clone())
            .collect();
        cids.sort();
        Ok(cids)
    }

    fn bump(&self, login: &str, cid: &str, seen: u32) -> Result<Result<u32, Stale>, StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        let Some(c) = rows.chats.iter_mut().find(|c| c.chat.cid == cid) else {
            return Ok(Err(Stale::Gone));
        };
        if c.chat.version != seen {
            return Ok(Err(Stale::Changed(c.chat.version)));
        }
        c.chat.version += 1;
        Ok(Ok(c.chat.version))
    }

    fn set_title(&self, login: &str, cid: &str, title: &str) -> Result<u32, StoreFail> {
        let title = title.to_owned();
        self.set(login, cid, move |c| c.title = Some(title))
    }

    fn set_unread(&self, login: &str, cid: &str, unread: Option<&str>) -> Result<u32, StoreFail> {
        let unread = unread.map(str::to_owned);
        self.set(login, cid, move |c| c.unread = unread)
    }

    fn set_draft(&self, login: &str, cid: &str, draft: Option<&Draft>) -> Result<u32, StoreFail> {
        // As the real store keeps it: what is stored comes back, and a
        // row damaged by `corrupt_draft` reads unreadable, not absent.
        let draft = draft.cloned().map(StoredDraft::Draft);
        self.set(login, cid, move |c| c.draft = draft)
    }

    fn set_kept(&self, login: &str, cid: &str, kept: bool) -> Result<u32, StoreFail> {
        self.set(login, cid, move |c| c.kept = kept)
    }

    fn set_filed(&self, login: &str, cid: &str, n: u64) -> Result<u32, StoreFail> {
        self.set(login, cid, move |c| c.filed = Some(n))
    }

    fn set_pinned(&self, login: &str, cid: &str, at: Option<i64>) -> Result<u32, StoreFail> {
        self.set(login, cid, move |c| c.pinned_at = at)
    }

    fn pins(&self, login: &str, factory: &str) -> Result<Vec<String>, StoreFail> {
        self.ask(login, false)?;
        let mut pins: Vec<(Option<i64>, String)> = self
            .rows(login)
            .chats
            .iter()
            .filter(|c| c.chat.factory == factory && c.chat.pinned_at.is_some())
            .map(|c| (c.chat.pinned_at, c.chat.cid.clone()))
            .collect();
        pins.sort_by_key(|a| a.0);
        Ok(pins.into_iter().map(|(_, cid)| cid).collect())
    }
}

/// A person's lines (OB-77d, R2; the rows the fake's own since OB-77f,
/// R7): the play is heard once, then the lines answer from the fake's
/// memory, their data kept and read through the written JSON as the file
/// keeps it. A line of a chat that is not there is a write that failed,
/// as the file's missing chats row says.
impl Lines for FakeStore {
    fn lines(&self, login: &str, cid: &str) -> Result<Vec<Line>, StoreFail> {
        self.ask(login, false)?;
        Ok(self
            .rows(login)
            .lines
            .get(cid)
            .map(|rows| {
                rows.iter()
                    .enumerate()
                    .map(|(i, r)| FakeStore::line_of(i as u64 + 1, r))
                    .collect()
            })
            .unwrap_or_default())
    }

    fn line(&self, login: &str, cid: &str, seq: u64) -> Result<Option<Line>, StoreFail> {
        self.ask(login, false)?;
        // The file numbers lines from 1 (`WHERE seq = ?2`): seq 0 is a
        // line that is not there, never the first one.
        let Some(idx) = seq.checked_sub(1) else {
            return Ok(None);
        };
        Ok(self
            .rows(login)
            .lines
            .get(cid)
            .and_then(|rows| rows.get(idx as usize))
            .map(|r| FakeStore::line_of(seq, r)))
    }

    fn append(
        &self,
        login: &str,
        cid: &str,
        at: i64,
        who: Speaker,
        text: &str,
        data: LineData,
    ) -> Result<(Line, u32), StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        if !rows.chats.iter().any(|c| c.chat.cid == cid) {
            return Err(StoreFail::Unwritable);
        }
        let seq = rows.lines.get(cid).map_or(0, |l| l.len()) as u64 + 1;
        rows.lines.entry(cid.to_owned()).or_default().push(LineRow {
            at,
            who: who.clone(),
            text: text.to_owned(),
            data: data.stored(),
        });
        let Some(chat) = rows.chats.iter_mut().find(|c| c.chat.cid == cid) else {
            return Err(StoreFail::Unwritable);
        };
        chat.chat.at = at;
        chat.chat.version += 1;
        let version = chat.chat.version;
        Ok((
            Line {
                seq,
                at,
                who,
                text: text.to_owned(),
                data,
            },
            version,
        ))
    }

    fn set_line_data(
        &self,
        login: &str,
        cid: &str,
        seq: u64,
        data: &LineData,
    ) -> Result<u32, StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        if !rows.chats.iter().any(|c| c.chat.cid == cid) {
            return Err(StoreFail::Unwritable);
        }
        if let Some(idx) = seq.checked_sub(1)
            && let Some(r) = rows
                .lines
                .get_mut(cid)
                .and_then(|l| l.get_mut(idx as usize))
        {
            r.data = Some(data.written());
        }
        let Some(chat) = rows.chats.iter_mut().find(|c| c.chat.cid == cid) else {
            return Err(StoreFail::Unwritable);
        };
        chat.chat.version += 1;
        Ok(chat.chat.version)
    }

    fn append_all(
        &self,
        login: &str,
        cid: &str,
        at: i64,
        lines: &[(Speaker, &str, LineData)],
        draft: Option<(&Draft, Option<&str>)>,
    ) -> Result<Vec<Line>, StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        if !rows.chats.iter().any(|c| c.chat.cid == cid) {
            return Err(StoreFail::Unwritable);
        }
        let kept = rows.lines.entry(cid.to_owned()).or_default();
        let mut out = Vec::with_capacity(lines.len());
        for (who, text, data) in lines {
            let seq = kept.len() as u64 + 1;
            kept.push(LineRow {
                at,
                who: who.clone(),
                text: text.to_string(),
                data: data.stored(),
            });
            out.push(Line {
                seq,
                at,
                who: who.clone(),
                text: text.to_string(),
                data: data.clone(),
            });
        }
        let Some(chat) = rows.chats.iter_mut().find(|c| c.chat.cid == cid) else {
            return Err(StoreFail::Unwritable);
        };
        if let Some((d, title)) = draft {
            chat.chat.draft = Some(StoredDraft::Draft(d.clone()));
            chat.chat.kept = false;
            if let Some(t) = title {
                chat.chat.title = Some(t.to_owned());
            }
        }
        chat.chat.at = at;
        chat.chat.version += 1;
        Ok(out)
    }

    fn cut_turns(
        &self,
        login: &str,
        at: i64,
        line: (Speaker, &str, &LineData),
    ) -> Result<Vec<String>, StoreFail> {
        self.ask(login, false)?;
        let (who, text, data) = line;
        let mut rows = self.rows(login);
        let mut cids: Vec<String> = rows
            .chats
            .iter()
            .filter(|c| c.waiting > 0)
            .map(|c| c.chat.cid.clone())
            .collect();
        cids.sort();
        for cid in &cids {
            let kept = rows.lines.entry(cid.clone()).or_default();
            kept.push(LineRow {
                at,
                who: who.clone(),
                text: text.to_owned(),
                data: Some(data.written()),
            });
            let chat = rows
                .chats
                .iter_mut()
                .find(|c| c.chat.cid == *cid)
                .expect("listed above");
            chat.waiting = 0;
            chat.chat.unread = Some("a reply".to_owned());
            chat.chat.at = at;
            chat.chat.version += 1;
        }
        Ok(cids)
    }

    fn claim_choice(
        &self,
        login: &str,
        cid: &str,
        seen: u32,
        seq: u64,
        choice: &str,
    ) -> Result<Result<(Line, u32), Claim>, StoreFail> {
        self.ask(login, false)?;
        use obeya_core::decide::choices::{ChoicePress, LineFacts, choice_now, choice_press};
        let mut rows = self.rows(login);
        let Some(found) = rows.chats.iter().find(|c| c.chat.cid == cid) else {
            return Ok(Err(Claim::Gone));
        };
        let now = found.chat.version;
        let kept: Vec<Line> = rows
            .lines
            .get(cid)
            .map(|l| {
                l.iter()
                    .enumerate()
                    .map(|(i, r)| FakeStore::line_of(i as u64 + 1, r))
                    .collect()
            })
            .unwrap_or_default();
        let facts: Vec<LineFacts> = kept
            .iter()
            .map(|l| LineFacts {
                seq: l.seq,
                person: l.who == Speaker::Person,
                choices: l.data.choices.is_some(),
                chosen: l.data.choices.as_ref().is_some_and(|c| c.chosen.is_some()),
            })
            .collect();
        let at = choice_now(&facts, seq);
        match choice_press(seen, now, at) {
            ChoicePress::Go => {}
            ChoicePress::Closed => return Ok(Err(Claim::Closed)),
            ChoicePress::Stale => return Ok(Err(Claim::Stale(now))),
        }
        let Some(mut line) = kept.into_iter().find(|l| l.seq == seq) else {
            return Ok(Err(Claim::Closed));
        };
        let Some(choices) = line.data.choices.as_mut() else {
            return Ok(Err(Claim::Closed));
        };
        choices.chosen = Some(choice.to_owned());
        if let Some(idx) = seq.checked_sub(1)
            && let Some(r) = rows
                .lines
                .get_mut(cid)
                .and_then(|l| l.get_mut(idx as usize))
        {
            r.data = Some(line.data.written());
        }
        let Some(chat) = rows.chats.iter_mut().find(|c| c.chat.cid == cid) else {
            return Ok(Err(Claim::Gone));
        };
        chat.chat.version += 1;
        Ok(Ok((line, now + 1)))
    }

    fn add_file(
        &self,
        login: &str,
        cid: &str,
        id: &str,
        name: &str,
        kind: &str,
        bytes: &[u8],
        _at: i64,
    ) -> Result<(), StoreFail> {
        self.reach_files();
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        // The real store tries the row beside its chat before it writes
        // the bytes: an id kept twice, or no chat to hold it, is a write
        // that failed either way.
        if rows.files.contains_key(id) || !rows.chats.iter().any(|c| c.chat.cid == cid) {
            return Err(StoreFail::Unwritable);
        }
        rows.files.insert(
            id.to_owned(),
            (
                cid.to_owned(),
                name.to_owned(),
                kind.to_owned(),
                u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            ),
        );
        Ok(())
    }

    fn files(&self, login: &str, cid: &str, ids: &[String]) -> Result<Vec<File>, StoreFail> {
        self.ask(login, false)?;
        let rows = self.rows(login);
        let mut out = Vec::new();
        for id in ids {
            if let Some((c, name, kind, size)) = rows.files.get(id)
                && c == cid
            {
                out.push(File {
                    id: id.clone(),
                    name: name.clone(),
                    kind: kind.clone(),
                    size: *size,
                });
            }
        }
        Ok(out)
    }

    fn holding(&self, login: &str) -> Result<Holding, StoreFail> {
        self.ask(login, false)?;
        let rows = self.rows(login);
        Ok(Holding {
            files: rows.files.len() as u64,
            bytes: rows.files.values().map(|(_, _, _, size)| *size).sum(),
        })
    }
}

/// The rest of a person's own keeping (OB-77e, R2; the rows the fake's
/// own since OB-77f, R7): the play is heard once, then the anchors, the
/// tour mark, the recents, the person's own commands and the uses answer
/// from the fake's memory. The clearing that takes the recents with the
/// chats it clears is the fake's own `clear_rows`, so a use forgotten or
/// a recent cleared answers from the same rows a later read answers.
impl Ledger for FakeStore {
    fn anchors(&self, login: &str, factory: &str) -> Result<Anchors, StoreFail> {
        self.ask(login, false)?;
        Ok(self
            .rows(login)
            .anchors
            .get(factory)
            .copied()
            .unwrap_or_default())
    }

    fn set_anchors(&self, login: &str, factory: &str, anchors: &Anchors) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        self.rows(login)
            .anchors
            .insert(factory.to_owned(), *anchors);
        Ok(())
    }

    fn toured(&self, login: &str) -> Result<bool, StoreFail> {
        self.ask(login, false)?;
        Ok(self.rows(login).toured)
    }

    fn set_toured(&self, login: &str, at: Option<i64>) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        self.rows(login).toured = at.is_some();
        Ok(())
    }

    fn recent(&self, login: &str, factory: &str) -> Result<Vec<(u64, i64)>, StoreFail> {
        self.ask(login, false)?;
        let mut out: Vec<(i64, u64)> = self
            .rows(login)
            .recent
            .iter()
            .filter(|(f, _, _)| f == factory)
            .map(|(_, n, at)| (*at, *n))
            .collect();
        out.sort_by_key(|a| std::cmp::Reverse(a.0));
        Ok(out.into_iter().take(50).map(|(at, n)| (n, at)).collect())
    }

    fn opened(&self, login: &str, factory: &str, issue: u64, at: i64) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        match rows
            .recent
            .iter_mut()
            .find(|(f, n, _)| *f == factory && *n == issue)
        {
            Some(r) => r.2 = at,
            None => rows.recent.push((factory.to_owned(), issue, at)),
        }
        // Fifty per factory, newest first, as the file keeps them.
        rows.recent.sort_by_key(|a| std::cmp::Reverse(a.2));
        let mut kept = 0;
        rows.recent.retain(|(f, _, _)| {
            if *f == factory {
                kept += 1;
                return kept <= 50;
            }
            true
        });
        Ok(())
    }

    fn commands(&self, login: &str, factory: &str) -> Result<Vec<Command>, StoreFail> {
        self.ask(login, false)?;
        let login = login.to_lowercase();
        Ok(self
            .rows(login.as_str())
            .commands
            .iter()
            .filter(|c| c.factory == factory)
            .map(|c| Command {
                name: c.name.clone(),
                text: c.text.clone(),
                by: Some(login.clone()),
                cid: c.cid.clone(),
                shared: c.shared,
                builtin: false,
            })
            .collect())
    }

    fn save_command(
        &self,
        login: &str,
        factory: &str,
        command: &Command,
        _at: i64,
    ) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        match rows
            .commands
            .iter_mut()
            .find(|c| c.factory == factory && c.name == command.name)
        {
            // A re-saving changes the text where the row stands, keeping
            // when it was first saved: the order the file reads in.
            Some(c) => {
                c.text = command.text.clone();
                c.shared = command.shared;
                c.cid = command.cid.clone();
            }
            None => rows.commands.push(CommandRow {
                factory: factory.to_owned(),
                name: command.name.clone(),
                text: command.text.clone(),
                shared: command.shared,
                cid: command.cid.clone(),
            }),
        }
        Ok(())
    }

    fn remove_command(&self, login: &str, factory: &str, name: &str) -> Result<bool, StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        let before = rows.commands.len();
        rows.commands
            .retain(|c| !(c.factory == factory && c.name == name));
        Ok(rows.commands.len() != before)
    }

    fn used(&self, login: &str, what: Use, amount: u64, at: i64) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        let mut rows = self.rows(login);
        rows.uses.push((at, what.word().to_owned(), amount));
        // Kept two days, enough for a day's count, as the file keeps them.
        rows.uses.retain(|(u, _, _)| *u >= at - 2 * 86_400_000);
        Ok(())
    }

    fn forget_uses(&self, login: &str) -> Result<(), StoreFail> {
        self.ask(login, false)?;
        self.rows(login).uses.clear();
        Ok(())
    }

    fn uses_since(&self, login: &str, what: Use, since: i64) -> Result<u64, StoreFail> {
        self.ask(login, false)?;
        let word = what.word();
        Ok(self
            .rows(login)
            .uses
            .iter()
            .filter(|(u, w, _)| w == word && *u >= since)
            .map(|(_, _, n)| *n)
            .sum())
    }
}

/// The debug records of a chat (OB-77b, R7): rows in the fake's own
/// memory, no store under them. A row reads back as the real store reads
/// it, through the written JSON, and the rows come oldest first, those of
/// the same moment in the order they were kept, as the real store's
/// `ORDER BY at, rowid` reads them.
impl Records for FakeStore {
    fn record(&self, login: &str, cid: &str, at: i64, data: &RecordData) -> Result<(), StoreFail> {
        self.records_play(login)?;
        let Ok(written) = serde_json::to_string(data) else {
            return Err(StoreFail::Unwritable);
        };
        self.records
            .lock()
            .unwrap()
            .entry((login.to_lowercase(), cid.to_owned()))
            .or_default()
            .push((at, data.kind().word().to_owned(), written));
        Ok(())
    }

    fn records(&self, login: &str, cid: &str) -> Result<Vec<Record>, StoreFail> {
        self.records_play(login)?;
        let rows = self.records.lock().unwrap();
        let Some(rows) = rows.get(&(login.to_lowercase(), cid.to_owned())) else {
            return Ok(Vec::new());
        };
        let mut out: Vec<Record> = rows
            .iter()
            .map(|(at, word, stored)| {
                let kind = RecordKind::of(word);
                let data = RecordData::of(&kind, stored);
                Record {
                    at: *at,
                    kind,
                    data,
                }
            })
            .collect();
        out.sort_by_key(|r| r.at);
        Ok(out)
    }
}

/// Memory's index as a fake of its port, with no store under it: each
/// person's lines in a list, a line's words matched as the port says, and
/// a failure that every call plays once it is set. It keeps a line of any
/// chat, as it knows no chats.
#[derive(Default)]
pub struct FakeIndex {
    lines: Mutex<HashMap<String, Vec<Doc>>>,
    home: PathBuf,
    fail: Mutex<Option<memory::Fail>>,
    /// How many calls the index heard, failed or not.
    pub heard: AtomicUsize,
}

impl FakeIndex {
    /// An index whose people's folders are under `home`.
    pub fn new(home: &Path) -> FakeIndex {
        FakeIndex {
            home: home.to_owned(),
            ..FakeIndex::default()
        }
    }

    pub fn fail(&self, f: memory::Fail) {
        *self.fail.lock().unwrap() = Some(f);
    }

    fn hear(&self) -> Result<(), memory::Fail> {
        self.heard.fetch_add(1, Ordering::SeqCst);
        self.fail.lock().unwrap().map_or(Ok(()), Err)
    }

    fn words(text: &str) -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    }

    fn matches(find: &Find, text: &str) -> bool {
        let have = FakeIndex::words(text);
        match find {
            Find::Prefixes(want) => want
                .iter()
                .all(|w| have.iter().any(|h| h.starts_with(w.as_str()))),
            Find::AnyWord(want) => want.iter().any(|w| have.contains(w)),
        }
    }
}

impl Index for FakeIndex {
    fn keep(&self, login: &str, doc: &Doc) -> Result<bool, memory::Fail> {
        self.hear()?;
        let mut lines = self.lines.lock().unwrap();
        lines
            .entry(login.to_lowercase())
            .or_default()
            .push(doc.clone());
        Ok(true)
    }

    fn find(&self, login: &str, find: &Find, limit: usize) -> Result<Vec<Doc>, memory::Fail> {
        self.hear()?;
        let lines = self.lines.lock().unwrap();
        Ok(lines
            .get(&login.to_lowercase())
            .into_iter()
            .flatten()
            .filter(|d| FakeIndex::matches(find, &d.text))
            .take(limit)
            .cloned()
            .collect())
    }

    fn kept(&self, login: &str) -> Result<Vec<Doc>, memory::Fail> {
        self.hear()?;
        let lines = self.lines.lock().unwrap();
        Ok(lines
            .get(&login.to_lowercase())
            .cloned()
            .unwrap_or_default())
    }

    fn forget(&self, login: &str, factory: &str, cid: &str) -> Result<(), memory::Fail> {
        self.hear()?;
        let mut lines = self.lines.lock().unwrap();
        if let Some(l) = lines.get_mut(&login.to_lowercase()) {
            l.retain(|d| !(d.factory == factory && d.cid == cid));
        }
        Ok(())
    }

    fn forget_all(&self, login: &str) -> Result<(), memory::Fail> {
        self.hear()?;
        self.lines.lock().unwrap().remove(&login.to_lowercase());
        Ok(())
    }

    fn home(&self, login: &str) -> Result<PathBuf, memory::Fail> {
        self.hear()?;
        Ok(self.home.join(login.to_lowercase()))
    }
}

#[allow(dead_code)]
pub struct World {
    pub app: Arc<App>,
    pub industry: Arc<FakeIndustry>,
    pub memory: Arc<FakeMemory>,
    pub store: Arc<FakeStore>,
    pub model: Arc<Script>,
    pub clock: Arc<AtomicI64>,
    /// The server's log lines, in order.
    pub logged: Arc<Mutex<Vec<String>>>,
    pub dir: TestDir,
    /// The real store, when the world asks it (`World::over_real_store`):
    /// the tests that play what the adapter cannot read or keep corrupt
    /// its files, as the contract tests do. Public so a test may rebuild
    /// the world around its app without losing the store it asks.
    pub real: Option<Arc<SqliteStore>>,
}

/// The config of the Obeya the tests serve, as `config.json` names it.
pub fn site() -> Config {
    let factory = |dashboard: Option<&str>| Factory {
        dashboard: dashboard.map(str::to_owned),
    };
    Config {
        obeya: config::Obeya {
            listen: "127.0.0.1:8766".parse().unwrap(),
            url: URL.to_owned(),
            model: "fixture".to_owned(),
            pool: "fixture".to_owned(),
            limits: Limits::default(),
            attachments: true,
            memory: MemoryKind::Local,
            experimental: false,
        },
        gateway_url: "http://gateway.example.org".to_owned(),
        workshop: WorkshopReach {
            url: "http://industry.example.org".to_owned(),
            landing: "http://industry.example.org".to_owned(),
        },
        industry_version: "0.36.1".to_owned(),
        factories: [
            ("acme".to_owned(), factory(Some("http://acme.example.org"))),
            ("beta".to_owned(), factory(None)),
        ]
        .into_iter()
        .collect(),
    }
}

/// N3 for factory acme, in industry's own shape (its samples are in
/// `tests/industry-samples/`).
pub const TICKETS: &str = r#"{"factory": "acme", "managed": true, "generatedAt": "2026-11-18T12:00:00Z", "age": 1, "tickets": [{"issue": 418, "title": "Decide what a limit counts", "url": "u", "author": "alice", "createdAt": 1793781600, "state": {"kind": "question", "says": "Waiting on an answer", "tone": "go"}, "hold": null, "waits": [], "epic": {"epic": 415, "part": 1}, "isEpic": false, "parts": [], "release": "0.9.0", "queue": null, "place": null, "labels": [], "urgent": true, "pinned": false, "asked": true, "pulls": [], "preview": null}, {"issue": 415, "title": "Rate limits on the ticket API", "url": "u", "author": "bea", "createdAt": 1793781600, "state": {"kind": "queued", "says": "x", "tone": "go"}, "hold": null, "waits": [], "epic": null, "isEpic": true, "parts": [418, 419], "release": "0.9.0", "queue": null, "place": null, "labels": ["epic"], "urgent": false, "pinned": false, "asked": false, "pulls": [], "preview": null}, {"issue": 419, "title": "429 answer with Retry-After", "url": "u", "author": "bea", "createdAt": 1793781600, "state": {"kind": "running", "says": "Being worked on", "tone": "go"}, "hold": null, "waits": [], "epic": {"epic": 415, "part": 2}, "isEpic": false, "parts": [], "release": "0.9.0", "queue": null, "place": null, "labels": [], "urgent": false, "pinned": false, "asked": false, "pulls": [], "preview": null}, {"issue": 431, "title": "Index ticket titles and bodies", "url": "u", "author": "bea", "createdAt": 1793781600, "state": {"kind": "needs_person", "says": "Stopped, needs a person", "tone": "go"}, "hold": null, "waits": [], "epic": null, "isEpic": false, "parts": [], "release": "0.10.0", "queue": null, "place": null, "labels": [], "urgent": true, "pinned": false, "asked": false, "pulls": [], "preview": null}, {"issue": 440, "title": "Footer overlaps the chat on phones", "url": "u", "author": "alice", "createdAt": 1793781600, "state": {"kind": "running", "says": "Being worked on", "tone": "go"}, "hold": null, "waits": [], "epic": null, "isEpic": false, "parts": [], "release": "0.11.0", "queue": null, "place": null, "labels": [], "urgent": false, "pinned": false, "asked": false, "pulls": [], "preview": null}, {"issue": 457, "title": "Faster first load of the console", "url": "u", "author": "bea", "createdAt": 1793781600, "state": {"kind": "queued", "says": "Assigned to be worked on", "tone": "go"}, "hold": null, "waits": [], "epic": null, "isEpic": false, "parts": [], "release": null, "queue": null, "place": null, "labels": [], "urgent": false, "pinned": false, "asked": false, "pulls": [], "preview": null}]}"#;

/// R1 for factory acme: where each of [`TICKETS`] is.
pub const RELEASES: &str = r#"{"slots": [{"slot": "current", "number": 5, "title": "0.9 Ripeä Ilves", "version": "0.9", "open": 2, "cap": null, "units": [{"pin": {"epic": 415}, "title": "Rate limits on the ticket API", "fixed": true, "frozen": true, "urgent": true, "pinned": false, "tickets": [{"issue": 418, "title": "Decide what a limit counts", "stage": "open", "urgent": true, "chosen": false}, {"issue": 419, "title": "429 answer with Retry-After", "stage": "underway", "urgent": false, "chosen": false}]}]}, {"slot": "next", "number": 6, "title": "0.10 Utelias Saukko", "version": "0.10", "open": 1, "cap": 10, "units": [{"pin": {"issue": 431}, "title": "Index ticket titles and bodies", "fixed": false, "frozen": false, "urgent": true, "pinned": false, "tickets": [{"issue": 431, "title": "Index ticket titles and bodies", "stage": "open", "urgent": true, "chosen": false}]}]}, {"slot": "backlog", "number": 7, "title": "0.11 Kirkas Kettu", "version": "0.11", "open": 2, "cap": null, "units": [{"pin": {"issue": 440}, "title": "Footer overlaps the chat on phones", "fixed": true, "frozen": true, "urgent": false, "pinned": false, "tickets": [{"issue": 440, "title": "Footer overlaps the chat on phones", "stage": "underway", "urgent": false, "chosen": false}]}, {"pin": {"issue": 457}, "title": "Faster first load of the console", "fixed": false, "frozen": false, "urgent": false, "pinned": false, "tickets": [{"issue": 457, "title": "Faster first load of the console", "stage": "open", "urgent": false, "chosen": false}]}]}], "basis": "0123456789abcdef", "generatedAt": "2026-11-18T12:00:00Z"}"#;

pub fn tickets() -> Value {
    serde_json::from_str(TICKETS).unwrap()
}

/// A ticket's view as industry answers N6 and N7 act, with `kind` and
/// `actions`: the fields of its sample `ticket.json`, nothing left out.
pub fn view(issue: u64, kind: &str, says: &str, actions: Value) -> Value {
    json!({
        "factory": "acme", "issue": issue, "title": format!("Ticket {issue}"),
        "url": format!("https://tracker.example/acme/issues/{issue}"), "you": "alice",
        "managed": true, "state": {"says": says, "tone": "ask", "kind": kind},
        "lock": null, "waits": null, "question": null, "actions": actions, "chat": [],
        "assistant": {"on": false, "thinking": false}, "logbook": [], "progress": null,
        "walk": {"may_withdraw": false, "may_change": false}, "text": "",
        "millwright": {"ask": null, "acts": []}, "pending": null,
    })
}

pub fn releases() -> Value {
    serde_json::from_str(RELEASES).unwrap()
}

/// Where each of [`TICKETS`] is, from [`RELEASES`].
pub fn places() -> obeya_core::decide::releases::Places {
    places_in(&releases())
}

/// The places in industry's R1 answer `v` as the port reads it; none when
/// it does not read.
pub fn places_in(v: &Value) -> obeya_core::decide::releases::Places {
    obeya_core::answers::read(v)
        .map(|r| obeya_core::decide::releases::Places::from_releases(&r))
        .unwrap_or_default()
}

/// Obeya's tickets in industry's N3 answer `v` as the port reads it; none
/// when it does not read as N3.
pub fn tickets_in(
    v: &Value,
    places: &obeya_core::decide::releases::Places,
) -> Option<(Vec<obeya_core::decide::tickets::Ticket>, Option<String>)> {
    obeya_core::answers::read(v).map(|t| obeya_core::decide::tickets::tickets_from(&t, places))
}

/// Industry as every test starts it: a sign-in, alice's standing in acme
/// and beta, and acme's tickets and releases ([`TICKETS`], [`RELEASES`]).
pub fn signed_in_industry() -> Arc<FakeIndustry> {
    let industry = Arc::new(FakeIndustry::default());
    industry.set(Ask::Take, json!({"session": "frame-alice"}));
    industry.set(Ask::Me, json!({"login": "Alice"}));
    for f in ["acme", "beta"] {
        industry.set_on(
            f,
            Ask::Access,
            json!({"login": "alice", "can_read": true, "can_file": true, "visibility": "private", "allowed": true}),
        );
    }
    industry.set(Ask::Tickets, tickets());
    industry.set(Ask::Releases, releases());
    industry
}

impl World {
    pub fn new() -> World {
        World::with_site(site())
    }

    /// An Obeya with `site` instead of the usual config, asking the fake.
    pub fn with_site(site: Config) -> World {
        let dir = TestDir::new();
        let store = Arc::new(FakeStore::new(&dir.path().join("state")));
        let stores: Arc<dyn Store> = store.clone();
        World::build(dir, store, stores, None, site, None)
    }

    /// An Obeya with the shared memory on (`obeya.memory = "vipune"`),
    /// which is `shared`, of the shared kind.
    pub fn with_shared_memory(shared: Arc<dyn Memory>) -> World {
        let dir = TestDir::new();
        let store = Arc::new(FakeStore::new(&dir.path().join("state")));
        let stores: Arc<dyn Store> = store.clone();
        World::build(dir, store, stores, None, site(), Some(shared))
    }

    /// An Obeya that asks the real store under its folder (OB-77f): the
    /// tests that play what the adapter cannot read or keep corrupt its
    /// files there, as the contract tests do. Its fake takes no play:
    /// `w.store.play` on such a world says so instead of being ignored.
    pub fn over_real_store() -> World {
        World::over_real_site(site())
    }

    /// As [`World::over_real_store`], with `site` instead of the usual
    /// config.
    pub fn over_real_site(site: Config) -> World {
        let dir = TestDir::new();
        let real =
            Arc::new(SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap());
        let stores: Arc<dyn Store> = real.clone();
        World::build(
            dir,
            Arc::new(FakeStore::unplugged()),
            stores,
            Some(real),
            site,
            None,
        )
    }

    /// The real store this world asks, when it asks one.
    pub fn real(&self) -> &SqliteStore {
        self.real.as_ref().expect("this world asks the fake")
    }

    fn build(
        dir: TestDir,
        store: Arc<FakeStore>,
        stores: Arc<dyn Store>,
        real: Option<Arc<SqliteStore>>,
        site: Config,
        shared: Option<Arc<dyn Memory>>,
    ) -> World {
        let industry = signed_in_industry();
        let model = Arc::new(Script::default());
        let clock = Arc::new(AtomicI64::new(NOW));
        let c = Arc::clone(&clock);
        let memory = Arc::new(FakeMemory::new(stores.clone()));
        let app = App::new(
            site,
            industry.clone(),
            // The stream's policy is the adapter's, composed here as
            // `main.rs` composes it over the real industry.
            |i| Arc::new(Keeper::new(i)),
            model.clone(),
            memory.clone(),
            stores,
            Some(obeya_port::Secret::new(KEY)),
        )
        .with_bridge_header(obeya_adapters::industry::http::KEY_HEADER)
        .with_clock(move || c.load(Ordering::SeqCst));
        let logged = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&logged);
        let app = app.with_log(move |said| {
            eprintln!("{said}");
            into.lock().unwrap().push(said.to_string());
        });
        let app = match shared {
            Some(m) => app.with_shared_memory(m),
            None => app,
        };
        World {
            app: Arc::new(app),
            industry,
            memory,
            store,
            model,
            clock,
            logged,
            dir,
            real,
        }
    }

    /// The server's log lines that hold `part`.
    pub fn logged(&self, part: &str) -> Vec<String> {
        let all = self.logged.lock().unwrap();
        all.iter().filter(|l| l.contains(part)).cloned().collect()
    }

    /// The world's app serving in process on a free local port, with this
    /// grace, until the stop is sent: the stop, the serve and its address.
    pub async fn serving(
        &self,
        grace: std::time::Duration,
    ) -> (
        tokio::sync::oneshot::Sender<()>,
        tokio::task::JoinHandle<()>,
        std::net::SocketAddr,
    ) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let stopped = async {
            let _ = stopped.await;
        };
        let serve = tokio::spawn(Arc::clone(&self.app).serve(listener, stopped, grace));
        (stop, serve, at)
    }

    /// Signs `login` in through the fake industry; their cookie.
    pub async fn sign_in(&self, login: &str) -> String {
        self.sign_in_with(login, &format!("frame-{login}")).await
    }

    /// As `sign_in`, with industry's session `frame`.
    pub async fn sign_in_with(&self, login: &str, frame: &str) -> String {
        self.industry.set(Ask::Take, json!({"session": frame}));
        self.industry.set(Ask::Me, json!({"login": login}));
        let r = self
            .call(
                Method::POST,
                "/api/session",
                Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
                None,
            )
            .await;
        assert_eq!(r.status, 200, "{}", r.body);
        let cookie = r
            .headers
            .get("set-cookie")
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        cookie.split(';').next().unwrap().to_owned()
    }

    /// Asks to remove the person's chat `cid` in factory acme, with a
    /// logbook entry when `log`.
    pub async fn remove_chat(&self, cookie: &str, cid: &str, log: bool) -> Got {
        self.call(
            Method::DELETE,
            &format!("/api/f/acme/chats/{cid}"),
            Some(json!({"log": log, "answers_ask": false})),
            Some(cookie),
        )
        .await
    }

    /// Asks to clear the person's history, confirmed.
    pub async fn clear_history(&self, cookie: &str) -> Got {
        self.call(
            Method::POST,
            "/api/history/clear",
            Some(json!({"confirm": "clear"})),
            Some(cookie),
        )
        .await
    }

    pub async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        cookie: Option<&str>,
    ) -> Got {
        self.call_with(method, path, body, cookie, Some(URL)).await
    }

    pub async fn call_with(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        cookie: Option<&str>,
        origin: Option<&str>,
    ) -> Got {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "obeya.example.org");
        if let Some(c) = cookie {
            req = req.header("cookie", c);
        }
        if let Some(o) = origin {
            req = req.header("origin", o);
        }
        let b = body.map(|b| b.to_string()).unwrap_or_default();
        let req = req.body(Full::new(Bytes::from(b))).unwrap();
        let r = Arc::clone(&self.app).handle(req).await;
        let status = r.status().as_u16();
        let headers = r.headers().clone();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let body = serde_json::from_str(&text).unwrap_or(Value::Null);
        Got {
            status,
            headers,
            body,
            text,
        }
    }
}

/// One event of the live stream as a page's reader of server-sent events
/// hands it on: its name, and its data read as JSON.
#[derive(Debug)]
pub struct Heard {
    pub event: String,
    pub data: Value,
}

/// Reads the live stream's server-sent events from its body, a chunk at a
/// time, as the page does: a field a line, an event at each blank line, a
/// comment skipped. Only `event` and `data` are written, so any other
/// field fails the test.
#[derive(Default)]
pub struct Frames {
    rest: String,
    event: Option<String>,
    data: Option<String>,
}

impl Frames {
    /// The events `chunk` ends, with what came before it.
    pub fn read(&mut self, chunk: &[u8]) -> Vec<Heard> {
        self.rest
            .push_str(std::str::from_utf8(chunk).expect("the stream is UTF-8"));
        let mut heard = Vec::new();
        while let Some(at) = self.rest.find('\n') {
            let line: String = self.rest.drain(..=at).collect();
            let line = &line[..at];
            if line.is_empty() {
                if let Some(data) = self.data.take() {
                    let event = self.event.take().expect("each event is named");
                    let data = serde_json::from_str(&data)
                        .unwrap_or_else(|e| panic!("{event}: data that is not JSON: {e}"));
                    heard.push(Heard { event, data });
                }
                continue;
            }
            if line.starts_with(':') {
                continue;
            }
            let (field, value) = line.split_once(": ").unwrap_or((line, ""));
            match field {
                "event" => self.event = Some(value.to_owned()),
                "data" => {
                    assert!(self.data.is_none(), "an event's data is one line: {line}");
                    self.data = Some(value.to_owned());
                }
                _ => panic!("a field the stream does not write: {line}"),
            }
        }
        heard
    }
}

pub struct Got {
    pub status: u16,
    pub headers: hyper::HeaderMap,
    pub body: Value,
    pub text: String,
}

/// A config that has no problem.
pub fn good_config() -> Value {
    json!({
        "obeya": {
            "listen": "0.0.0.0:8493",
            "url": "http://obeya.tehas",
            "model": "qwen3.8-flash-next",
            "pool": "main",
            "attachments": false,
            "memory": "local",
            "limits": {"messages_per_10_minutes": 30, "tokens_per_person_per_day": 2000000}
        },
        "gateway_url": "http://10.0.3.1:8480",
        "workshop": {"url": "http://10.0.3.1", "landing": "http://industry.tehas"},
        "industry_version": "0.36.1",
        "factories": {"acme-web": {"dashboard": "http://acme-web.tehas"}, "beta": {"dashboard": null}}
    })
}

/// The recorded `vipune` samples' folder and their `MANIFEST`'s value for
/// `key` (`vipune`, `model`, `revision`).
pub const VIPUNE_SAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vipune-samples");

pub fn vipune_manifest(key: &str) -> String {
    let manifest = std::fs::read_to_string(Path::new(VIPUNE_SAMPLES).join("MANIFEST")).unwrap();
    manifest
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key} ")))
        .unwrap_or_else(|| panic!("MANIFEST names no {key}"))
        .to_owned()
}

/// A model cache under `dir` laid out as the Hugging Face hub lays out
/// the model and revision the samples' `MANIFEST` names, with empty
/// files: enough for Obeya to see the model placed, and for a stand-in
/// `vipune`, which reads no model.
pub fn vipune_models(dir: &Path) -> PathBuf {
    let models = dir.join("vipune-models");
    let repo = models.join("hub").join(format!(
        "models--{}",
        vipune_manifest("model").replace('/', "--")
    ));
    let revision = vipune_manifest("revision");
    let snapshot = repo.join("snapshots").join(&revision);
    std::fs::create_dir_all(snapshot.join("onnx")).unwrap();
    std::fs::create_dir_all(repo.join("refs")).unwrap();
    std::fs::write(repo.join("refs").join(&revision), &revision).unwrap();
    std::fs::write(snapshot.join("onnx/model.onnx"), b"").unwrap();
    std::fs::write(snapshot.join("tokenizer.json"), b"").unwrap();
    models
}

/// A stand-in `vipune mcp`: it answers MCP over standard input and output
/// as `vipune` 0.20.3 does in the recorded samples, one JSON message a
/// line, keeps each line it is given in its home, one a line, and answers
/// a search with all of it. Every start's arguments are kept in `args`,
/// every message in `sent`, every query in `asked` and its `VIPUNE_` and
/// `HF_` settings in `env`, so a test sees that no words were among the
/// arguments and which model cache it was given. It reads Obeya's messages as
/// Obeya writes them, keys in the order of the samples, and keeps a line
/// as the message spells it.
pub const VIPUNE: &str = r#"#!/bin/sh
store="$HOME/kept"
printf '%s\n' "$*" >> "$HOME/args"
env | grep -E '^(VIPUNE|HF)_' | sort > "$HOME/env"
while IFS= read -r msg; do
  printf '%s\n' "$msg" >> "$HOME/sent"
  id=$(printf '%s' "$msg" | sed -n 's/^{"jsonrpc":"2.0","id":\([0-9]*\),.*/\1/p')
  [ -n "$id" ] || continue
  case "$msg" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"vipune","version":"0.20.3"}}}\n' "$id" ;;
    *'"name":"store_memory"'*)
      words=$(printf '%s' "$msg" | sed 's/.*{"text":"\(.*\)","memory_type":"fact","force":true}}}$/\1/')
      printf '%s\n' "$words" >> "$store"
      printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"{\\"id\\":\\"m%s\\",\\"status\\":\\"added\\"}"}],"isError":false}}\n' "$id" "$id" ;;
    *'"name":"search_memories"'*)
      printf '%s\n' "$msg" | sed 's/.*"query":"\(.*\)","limit":.*/\1/' >> "$HOME/asked"
      found='['
      if [ -f "$store" ]; then
        while IFS= read -r line; do
          [ "$found" = '[' ] || found="$found,"
          found="$found{\"content\":\"$line\",\"similarity\":0.5}"
        done < "$store"
      fi
      found=$(printf '%s]' "$found" | sed 's/\\/\\\\/g; s/"/\\"/g')
      printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"%s"}],"isError":false}}\n' "$id" "$found" ;;
  esac
done
"#;

/// The line in [`VIPUNE`] that keeps a line, for a test that changes what
/// it does with it.
pub const VIPUNE_KEEPS: &str = r#"printf '%s\n' "$words" >> "$store""#;
