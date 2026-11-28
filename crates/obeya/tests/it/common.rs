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
    Ledger, Line, LineData, Lines, Record, RecordData, RecordKind, Records, Removal, Speaker,
    Stale, Use,
};
use obeya_store::{Person, SqliteStore, Store};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::sync::mpsc;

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
    /// How long each read of the tickets takes, as industry slow to answer.
    tickets_wait: Mutex<std::time::Duration>,
}

impl FakeIndustry {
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

    /// Each read of the tickets takes `wait` from now on, as industry slow
    /// to answer; zero answers at once.
    pub fn tickets_take(&self, wait: std::time::Duration) {
        *self.tickets_wait.lock().unwrap() = wait;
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
            let wait = *self.tickets_wait.lock().unwrap();
            tokio::time::sleep(wait).await;
            answer(self.hear_on(Ask::Tickets, on, Sent::Nothing), doc)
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
            match self.hear_on(Ask::Comment(n), on, Sent::Comment(ask.clone())) {
                Some(Given::AskWaits(w)) => Ok(Comment::AskWaits(w)),
                g => answer(g, posted),
            }
        })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        Box::pin(async move { answer(self.hear_on(Ask::File, on, Sent::File(ask.clone())), doc) })
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move {
            answer(
                self.hear_on(Ask::Report, on, Sent::Report(ask.clone())),
                doc,
            )
        })
    }

    fn hints<'a>(&'a self, _on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            self.streams.fetch_add(1, Ordering::SeqCst);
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
}

impl FakeMemory {
    pub fn new(index: Arc<dyn Index>) -> FakeMemory {
        FakeMemory {
            local: LocalMemory::new(index),
            play: Mutex::new(None),
            heard: AtomicUsize::new(0),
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
        self.hear()?;
        self.local.remove(login, factory, cid)
    }

    fn clear(&self, login: &str) -> Result<(), memory::Fail> {
        self.hear()?;
        self.local.clear(login)
    }
}

/// Which part of the store [`FakeStore`] fails, and how.
#[derive(Clone, Copy, Debug)]
pub enum StorePlay {
    /// The file every person shares fails its reads with this outcome.
    Shared(StoreFail),
    /// A person's own store cannot be opened, as when its file is busy,
    /// broken or not a store.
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

/// The store as the tests set it: a real store in the test's folder,
/// unless a play is set, which the part it names then plays.
pub struct FakeStore {
    real: SqliteStore,
    play: Mutex<Option<StorePlay>>,
    /// How many times a person's own store was asked for, failed or not.
    pub opened: AtomicUsize,
    /// A chat's debug records, kept in memory since OB-77b: per login and
    /// chat, in the order they were kept.
    records: Mutex<HashMap<(String, String), RecordRows>>,
}

impl FakeStore {
    pub fn new(real: SqliteStore) -> FakeStore {
        FakeStore {
            real,
            play: Mutex::new(None),
            opened: AtomicUsize::new(0),
            records: Mutex::new(HashMap::new()),
        }
    }

    pub fn play(&self, p: StorePlay) {
        *self.play.lock().unwrap() = Some(p);
    }

    /// The store answers again, as the real one does.
    pub fn answers(&self) {
        *self.play.lock().unwrap() = None;
    }

    fn shared(&self) -> Result<(), StoreFail> {
        match *self.play.lock().unwrap() {
            Some(StorePlay::Shared(f)) => Err(f),
            _ => Ok(()),
        }
    }

    fn own(&self) -> Result<(), StoreFail> {
        match *self.play.lock().unwrap() {
            Some(StorePlay::Person(f)) => Err(f),
            _ => Ok(()),
        }
    }

    fn removal(&self) -> Result<(), StoreFail> {
        let play = *self.play.lock().unwrap();
        match play {
            Some(StorePlay::Removal(f)) => Err(f),
            _ => self.own(),
        }
    }

    /// Record-keeping and record-reading answer with this outcome when the
    /// play names records, and as a person's own store does otherwise.
    fn records_play(&self) -> Result<(), StoreFail> {
        let play = *self.play.lock().unwrap();
        match play {
            Some(StorePlay::Records(f)) => Err(f),
            _ => self.own(),
        }
    }

    /// The real removal's outcome, with the step after its commit failed
    /// when the play says so.
    fn after<T>(&self, mut r: Removal<T>) -> Removal<T> {
        let play = *self.play.lock().unwrap();
        if let Some(StorePlay::AfterRemoval(f)) = play {
            r.after.get_or_insert(f);
        }
        r
    }
}

/// Memory's index in the real store, behind the same play as a person's
/// own store: it is kept in their file.
impl Index for FakeStore {
    fn keep(&self, login: &str, doc: &Doc) -> Result<(), memory::Fail> {
        self.person(login).map_err(|_| memory::Fail::Down)?;
        self.real.keep(login, doc)
    }

    fn find(&self, login: &str, find: &Find, limit: usize) -> Result<Vec<Doc>, memory::Fail> {
        self.person(login).map_err(|_| memory::Fail::Down)?;
        self.real.find(login, find, limit)
    }

    fn kept(&self, login: &str) -> Result<Vec<Doc>, memory::Fail> {
        self.person(login).map_err(|_| memory::Fail::Down)?;
        self.real.kept(login)
    }

    fn forget(&self, login: &str, factory: &str, cid: &str) -> Result<(), memory::Fail> {
        self.person(login).map_err(|_| memory::Fail::Down)?;
        self.real.forget(login, factory, cid)
    }

    fn forget_all(&self, login: &str) -> Result<(), memory::Fail> {
        self.person(login).map_err(|_| memory::Fail::Down)?;
        self.real.forget_all(login)
    }

    fn home(&self, login: &str) -> Result<PathBuf, memory::Fail> {
        self.person(login).map_err(|_| memory::Fail::Down)?;
        self.real.home(login)
    }
}

impl Store for FakeStore {
    fn person(&self, login: &str) -> Result<Arc<Person>, StoreFail> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        self.own()?;
        self.real.person(login)
    }

    fn login_of(&self, key: &str) -> Result<Option<String>, StoreFail> {
        self.shared()?;
        self.real.login_of(key)
    }

    fn watch(&self, login: &str, factory: &str, issue: u64, cid: &str) -> Result<(), StoreFail> {
        self.real.watch(login, factory, issue, cid)
    }

    fn watchers(&self, factory: &str, issue: u64) -> Result<Vec<(String, String)>, StoreFail> {
        self.shared()?;
        self.real.watchers(factory, issue)
    }

    fn watched(&self, login: &str, factory: &str) -> Result<BTreeSet<u64>, StoreFail> {
        self.shared()?;
        self.real.watched(login, factory)
    }

    fn shared_commands(&self, factory: &str) -> Result<Vec<Command>, StoreFail> {
        self.shared()?;
        self.real.shared_commands(factory)
    }

    fn share_command(
        &self,
        factory: &str,
        name: &str,
        by: &str,
        text: Option<&str>,
        at: i64,
    ) -> Result<(), StoreFail> {
        self.real.share_command(factory, name, by, text, at)
    }

    fn remove_chat(
        &self,
        login: &str,
        factory: &str,
        cid: &str,
    ) -> Result<Removal<bool>, StoreFail> {
        self.removal()?;
        self.real
            .remove_chat(login, factory, cid)
            .map(|r| self.after(r))
    }

    fn clear(&self, login: &str) -> Result<Removal<Cleared>, StoreFail> {
        self.removal()?;
        self.real.clear(login).map(|r| self.after(r))
    }

    fn people(&self) -> Result<Vec<(String, String)>, StoreFail> {
        self.shared()?;
        self.real.people()
    }
}

/// A person's chats (OB-77c, R2): the fake answers its port by opening
/// the person's own store, as its `Store` pass-through does, and reading
/// and keeping the rows there. The rows stay in the real file until the
/// lines part answers its port (OB-77d): its SQL moves the chats row with
/// every line (the version, `at`, `unread`, `waiting`, the draft), so a
/// row kept only in the fake's memory would answer a stale version for
/// any chat a line had come to, and `append_all` reads no chats row as
/// a failed keeping. The play of a person's store that cannot be opened
/// is heard here as it was: `own` answers it before the person is opened.
impl Chats for FakeStore {
    fn chats(&self, login: &str, factory: &str) -> Result<Vec<Chat>, StoreFail> {
        self.own()?;
        self.real.person(login)?.chats(factory)
    }

    fn chat(&self, login: &str, factory: &str, cid: &str) -> Result<Option<Chat>, StoreFail> {
        self.own()?;
        self.real.person(login)?.chat(factory, cid)
    }

    fn chat_about(&self, login: &str, factory: &str, n: u64) -> Result<Option<Chat>, StoreFail> {
        self.own()?;
        self.real.person(login)?.chat_about(factory, n)
    }

    fn has_cid(&self, login: &str, cid: &str) -> Result<bool, StoreFail> {
        self.own()?;
        self.real.person(login)?.has_cid(cid)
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
        self.own()?;
        self.real
            .person(login)?
            .make_chat(factory, cid, kind, ticket, title, at)
    }

    fn add_chat(&self, login: &str, chat: &Chat) -> Result<(), StoreFail> {
        self.own()?;
        self.real.person(login)?.add_chat(chat)
    }

    fn turn_started(&self, login: &str, cid: &str) -> Result<(), StoreFail> {
        self.own()?;
        self.real.person(login)?.turn_started(cid)
    }

    fn turn_ended(&self, login: &str, cid: &str) -> Result<(), StoreFail> {
        self.own()?;
        self.real.person(login)?.turn_ended(cid)
    }

    fn turns_under_way(&self, login: &str) -> Result<Vec<String>, StoreFail> {
        self.own()?;
        self.real.person(login)?.turns_under_way()
    }

    fn bump(&self, login: &str, cid: &str, seen: u32) -> Result<Result<u32, Stale>, StoreFail> {
        self.own()?;
        self.real.person(login)?.bump(cid, seen)
    }

    fn set_title(&self, login: &str, cid: &str, title: &str) -> Result<u32, StoreFail> {
        self.own()?;
        self.real.person(login)?.set_title(cid, title)
    }

    fn set_unread(&self, login: &str, cid: &str, unread: Option<&str>) -> Result<u32, StoreFail> {
        self.own()?;
        self.real.person(login)?.set_unread(cid, unread)
    }

    fn set_draft(&self, login: &str, cid: &str, draft: Option<&Draft>) -> Result<u32, StoreFail> {
        self.own()?;
        self.real.person(login)?.set_draft(cid, draft)
    }

    fn set_kept(&self, login: &str, cid: &str, kept: bool) -> Result<u32, StoreFail> {
        self.own()?;
        self.real.person(login)?.set_kept(cid, kept)
    }

    fn set_filed(&self, login: &str, cid: &str, n: u64) -> Result<u32, StoreFail> {
        self.own()?;
        self.real.person(login)?.set_filed(cid, n)
    }

    fn set_pinned(&self, login: &str, cid: &str, at: Option<i64>) -> Result<u32, StoreFail> {
        self.own()?;
        self.real.person(login)?.set_pinned(cid, at)
    }

    fn pins(&self, login: &str, factory: &str) -> Result<Vec<String>, StoreFail> {
        self.own()?;
        self.real.person(login)?.pins(factory)
    }
}

/// A person's lines (OB-77d, R2): the fake answers its port as its chats
/// do, the play of a person's store that cannot be opened heard first, the
/// rows kept and read in the person's own file. The line rows cannot yet
/// rest in the fake's memory the way the records do: the lines' SQL moves
/// the chats row with every line it keeps (the version, at, unread,
/// waiting, the draft), and `append_all` reads a missing chats row as a
/// failed keeping. The tehas-8d ruling of 2026-11-28 keeps the chats rows
/// delegated to the real store in this part as in OB-77c, so keeping the
/// line rows in the fake's own memory alone would answer a stale version
/// for any chat a line had come to: behaviour (R10) settles it, and the
/// line rows move with the chats rows into the fake's own memory in
/// OB-77f, where the removals ask the fake's maps.
impl Lines for FakeStore {
    fn lines(&self, login: &str, cid: &str) -> Result<Vec<Line>, StoreFail> {
        self.own()?;
        self.real.lines(login, cid)
    }

    fn line(&self, login: &str, cid: &str, seq: u64) -> Result<Option<Line>, StoreFail> {
        self.own()?;
        self.real.line(login, cid, seq)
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
        self.own()?;
        self.real.append(login, cid, at, who, text, data)
    }

    fn set_line_data(
        &self,
        login: &str,
        cid: &str,
        seq: u64,
        data: &LineData,
    ) -> Result<u32, StoreFail> {
        self.own()?;
        self.real.set_line_data(login, cid, seq, data)
    }

    fn append_all(
        &self,
        login: &str,
        cid: &str,
        at: i64,
        lines: &[(Speaker, &str, LineData)],
        draft: Option<(&Draft, Option<&str>)>,
    ) -> Result<Vec<Line>, StoreFail> {
        self.own()?;
        self.real.append_all(login, cid, at, lines, draft)
    }

    fn cut_turns(
        &self,
        login: &str,
        at: i64,
        line: (Speaker, &str, &LineData),
    ) -> Result<Vec<String>, StoreFail> {
        self.own()?;
        self.real.cut_turns(login, at, line)
    }

    fn claim_choice(
        &self,
        login: &str,
        cid: &str,
        seen: u32,
        seq: u64,
        choice: &str,
    ) -> Result<Result<(Line, u32), Claim>, StoreFail> {
        self.own()?;
        self.real.claim_choice(login, cid, seen, seq, choice)
    }

    fn add_file(
        &self,
        login: &str,
        cid: &str,
        id: &str,
        name: &str,
        kind: &str,
        bytes: &[u8],
        at: i64,
    ) -> Result<(), StoreFail> {
        self.own()?;
        self.real.add_file(login, cid, id, name, kind, bytes, at)
    }

    fn files(&self, login: &str, cid: &str, ids: &[String]) -> Result<Vec<File>, StoreFail> {
        self.own()?;
        self.real.files(login, cid, ids)
    }
}

/// The rest of a person's own keeping (OB-77e, R2): the fake answers its
/// port as its chats and lines do, the play of a person's store that
/// cannot be opened heard first, the rows kept and read in the person's
/// own file. The ledger rows cannot yet rest in the fake's memory the way
/// the records do: the removals are still the real store's, and
/// `Person::clear` takes the recents with the chats, the drafts and the
/// memory index it clears, while `forget_uses` and the fixture's reset
/// lean on that clearing reaching the same rows a later read answers.
/// Rows kept in the fake's own memory beside a real clearing would stand
/// on after it, answering what the real store no longer has, so the
/// tehas-8d ruling of 2026-11-28 (cross-session, the session ledger)
/// accepts the delegation to the real store here as in OB-77c and OB-77d:
/// behaviour (R10) settles it, and the ledger rows move into the fake's
/// own memory in OB-77f, where the removals ask the fake's maps. The
/// play is heard once, before the person is opened, as everywhere else.
impl Ledger for FakeStore {
    fn anchors(&self, login: &str, factory: &str) -> Result<Anchors, StoreFail> {
        self.own()?;
        self.real.anchors(login, factory)
    }

    fn set_anchors(&self, login: &str, factory: &str, anchors: &Anchors) -> Result<(), StoreFail> {
        self.own()?;
        self.real.set_anchors(login, factory, anchors)
    }

    fn toured(&self, login: &str) -> Result<bool, StoreFail> {
        self.own()?;
        self.real.toured(login)
    }

    fn set_toured(&self, login: &str, at: Option<i64>) -> Result<(), StoreFail> {
        self.own()?;
        self.real.set_toured(login, at)
    }

    fn recent(&self, login: &str, factory: &str) -> Result<Vec<(u64, i64)>, StoreFail> {
        self.own()?;
        self.real.recent(login, factory)
    }

    fn opened(&self, login: &str, factory: &str, issue: u64, at: i64) -> Result<(), StoreFail> {
        self.own()?;
        self.real.opened(login, factory, issue, at)
    }

    fn commands(&self, login: &str, factory: &str) -> Result<Vec<Command>, StoreFail> {
        self.own()?;
        self.real.commands(login, factory)
    }

    fn save_command(
        &self,
        login: &str,
        factory: &str,
        command: &Command,
        at: i64,
    ) -> Result<(), StoreFail> {
        self.own()?;
        self.real.save_command(login, factory, command, at)
    }

    fn remove_command(&self, login: &str, factory: &str, name: &str) -> Result<bool, StoreFail> {
        self.own()?;
        self.real.remove_command(login, factory, name)
    }

    fn used(&self, login: &str, what: Use, amount: u64, at: i64) -> Result<(), StoreFail> {
        self.own()?;
        self.real.used(login, what, amount, at)
    }

    fn forget_uses(&self, login: &str) -> Result<(), StoreFail> {
        self.own()?;
        self.real.forget_uses(login)
    }

    fn uses_since(&self, login: &str, what: Use, since: i64) -> Result<u64, StoreFail> {
        self.own()?;
        self.real.uses_since(login, what, since)
    }
}

/// The debug records of a chat (OB-77b, R7): rows in the fake's own
/// memory, no store under them. A row reads back as the real store reads
/// it, through the written JSON, and the rows come oldest first, those of
/// the same moment in the order they were kept, as the real store's
/// `ORDER BY at, rowid` reads them.
impl Records for FakeStore {
    fn record(&self, login: &str, cid: &str, at: i64, data: &RecordData) -> Result<(), StoreFail> {
        self.records_play()?;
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
        self.records_play()?;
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
    fn keep(&self, login: &str, doc: &Doc) -> Result<(), memory::Fail> {
        self.hear()?;
        let mut lines = self.lines.lock().unwrap();
        lines
            .entry(login.to_lowercase())
            .or_default()
            .push(doc.clone());
        Ok(())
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

    /// An Obeya with `site` instead of the usual config.
    pub fn with_site(site: Config) -> World {
        let dir = TestDir::new();
        let store = Arc::new(FakeStore::new(
            SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap(),
        ));
        let stores: Arc<dyn Store> = store.clone();
        let industry = signed_in_industry();
        let model = Arc::new(Script::default());
        let clock = Arc::new(AtomicI64::new(NOW));
        let c = Arc::clone(&clock);
        let memory = Arc::new(FakeMemory::new(stores.clone()));
        let app = App::new(
            site,
            industry.clone(),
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
        World {
            app: Arc::new(app),
            industry,
            memory,
            store,
            model,
            clock,
            logged,
            dir,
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
        self.industry
            .set(Ask::Take, json!({"session": format!("frame-{login}")}));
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
