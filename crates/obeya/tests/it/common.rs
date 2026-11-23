//! What the tests share: a folder that goes away, a fake industry, a
//! scripted model, and an Obeya built on them, called without a socket.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::{Method, Request};
use obeya::Fut;
use obeya::answers::{
    Access, Answered, Applied, AskWaits, Board, Changed, Closed, Comment, Console, Filed, Flow,
    HintKind, Me, Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken,
    TextAdded, Ticket, Tickets, View,
};
use obeya::asks::{
    ApplyAsk, AsCame, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press, PressKind,
    ReleaseKind, ReportAsk,
};
use obeya::config::Limits;
use obeya::industry::{Answer as Reply, Down, Fail, Hint, Industry, On, read};
use obeya::memory::LocalMemory;
use obeya::model::{Answer, Args, Failure, Message, Model, ToolCall, ToolSpec};
use obeya::store::Stores;
use obeya::web::{App, Site};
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
            obeya::now_ms()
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
            act: AsCame::of(&act),
        })
    }
}

/// One ask industry heard.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Seen {
    pub ask: Ask,
    pub session: Option<String>,
    pub factory: Option<String>,
    pub sent: Sent,
}

/// An answer as a test sets it: by outcome, never by status.
#[derive(Clone)]
enum Given {
    /// Industry's yes with this document, read by the method's decoder.
    Doc(Value),
    Fail(Fail),
    NotPlanned,
    Hidden,
    NoSkills,
    /// A comment's answer: the millwright waits on this ask.
    AskWaits(AskWaits),
}

impl Given {
    /// The answer as the method's own decoder reads it.
    fn read<T>(self, decode: fn(u16, &[u8]) -> Result<T, Fail>) -> Result<T, Fail> {
        match self {
            Given::Doc(v) => decode(200, &serde_json::to_vec(&v).unwrap()),
            Given::Fail(f) => Err(f),
            _ => panic!("not an answer of this ask"),
        }
    }
}

/// One call industry was asked by path, for the asks not typed yet.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Heard {
    pub method: Method,
    pub path: String,
    pub session: Option<String>,
    pub body: Option<Value>,
}

/// Industry by path: an answer per method and path (without the query),
/// and every call kept. The typed fake falls back to it until step O2.3.
#[derive(Default)]
struct Paths {
    answers: Mutex<HashMap<(String, String), Result<Reply, Down>>>,
    heard: Mutex<Vec<Heard>>,
}

impl Industry for Paths {
    fn call<'a>(
        &'a self,
        method: Method,
        path: &'a str,
        session: Option<&'a str>,
        body: Option<Value>,
    ) -> Fut<'a, Result<Reply, Down>> {
        Box::pin(async move {
            self.heard.lock().unwrap().push(Heard {
                method: method.clone(),
                path: path.to_owned(),
                session: session.map(str::to_owned),
                body: body.clone(),
            });
            let bare = path.split('?').next().unwrap_or(path);
            let answers = self.answers.lock().unwrap();
            answers
                .get(&(method.to_string(), path.to_owned()))
                .or_else(|| answers.get(&(method.to_string(), bare.to_owned())))
                .cloned()
                .unwrap_or(Ok(Reply {
                    status: 404,
                    body: json!({"error": "not set"}),
                }))
        })
    }

    fn events<'a>(
        &'a self,
        _session: &'a str,
        _factory: &'a str,
    ) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async { Err(Down::Unreachable) })
    }
}

/// Industry as the tests set it: an answer per ask, set by outcome on
/// factory "acme" unless a test names another, and every ask kept. An ask
/// not set answers as by path, and by path, unset, as industry's 404.
#[derive(Default)]
pub struct FakeIndustry {
    given: Mutex<HashMap<(Option<String>, Ask), Given>>,
    pub seen: Mutex<Vec<Seen>>,
    paths: Paths,
    /// One sender per open upstream stream.
    hints: Mutex<Vec<mpsc::Sender<HintKind>>>,
    /// How many upstream streams were opened.
    pub streams: AtomicUsize,
}

impl FakeIndustry {
    fn give(&self, factory: Option<&str>, ask: Ask, g: Given) {
        let factory = match factory {
            Some(f) => Some(f.to_owned()),
            None => ask.of_factory().then(|| "acme".to_owned()),
        };
        self.given.lock().unwrap().insert((factory, ask), g);
    }

    /// Industry's yes with document `doc`, on factory "acme": read by the
    /// method's decoder at 200, so a malformed `doc` is `Unreadable` as
    /// with the real industry.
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

    /// An industry without the plugin skills.
    pub fn no_skills(&self) {
        self.give(None, Ask::Skills, Given::NoSkills);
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
        self.seen.lock().unwrap().len() + self.paths.heard.lock().unwrap().len()
    }

    pub async fn hint(&self, h: HintKind) {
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
    fn call<'a>(
        &'a self,
        method: Method,
        path: &'a str,
        session: Option<&'a str>,
        body: Option<Value>,
    ) -> Fut<'a, Result<Reply, Down>> {
        self.paths.call(method, path, session, body)
    }

    // Obeya asks `hints`; the old form goes from the trait in step O4.9.
    fn events<'a>(
        &'a self,
        _session: &'a str,
        _factory: &'a str,
    ) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async { Err(Down::Unreachable) })
    }

    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        Box::pin(async move {
            let sent = Sent::Code {
                code: code.to_owned(),
                verifier: verifier.to_owned(),
            };
            match self.hear(Ask::Take, None, None, sent) {
                Some(g) => g.read(read::take),
                None => self.paths.take(code, verifier).await,
            }
        })
    }

    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move {
            match self.hear(Ask::Me, Some(session), None, Sent::Nothing) {
                Some(g) => g.read(read::me),
                None => self.paths.me(session).await,
            }
        })
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        Box::pin(async move {
            match self.hear(Ask::SignOut, Some(session), None, Sent::Nothing) {
                Some(g) => g.read(read::sign_out),
                None => self.paths.sign_out(session).await,
            }
        })
    }

    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Access, on, Sent::Nothing) {
                Some(Given::Hidden) => Ok(Access::Hidden),
                Some(g) => g.read(read::access),
                None => self.paths.access(on).await,
            }
        })
    }

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Tickets, on, Sent::Nothing) {
                Some(g) => g.read(read::tickets),
                None => self.paths.tickets(on).await,
            }
        })
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Releases, on, Sent::Nothing) {
                Some(Given::NotPlanned) => Ok(Board::NotPlanned),
                Some(g) => g.read(read::releases),
                None => self.paths.releases(on).await,
            }
        })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Ticket(n), on, Sent::Nothing) {
                Some(g) => g.read(read::ticket),
                None => self.paths.ticket(on, n).await,
            }
        })
    }

    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Console(n), on, Sent::Offset(offset)) {
                Some(g) => g.read(read::console),
                None => self.paths.console(on, n, offset).await,
            }
        })
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Flow(n), on, Sent::Nothing) {
                Some(g) => g.read(read::flow),
                None => self.paths.flow(on, n).await,
            }
        })
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::MayReport, on, Sent::Nothing) {
                Some(g) => g.read(read::may_report),
                None => self.paths.may_report(on).await,
            }
        })
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Option<Skills>, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Skills, on, Sent::Nothing) {
                Some(Given::NoSkills) => Ok(None),
                Some(g) => g.read(read::skills),
                None => self.paths.skills(on).await,
            }
        })
    }

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Plan, on, Sent::Nothing) {
                Some(g) => g.read(read::plan),
                None => self.paths.plan(on).await,
            }
        })
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Apply, on, Sent::Apply(ask.clone())) {
                Some(g) => g.read(read::apply),
                None => self.paths.apply(on, ask).await,
            }
        })
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Move, on, Sent::Move(ask.clone())) {
                Some(g) => g.read(read::move_unit),
                None => self.paths.move_unit(on, ask).await,
            }
        })
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Prepare, on, Sent::Kind(kind)) {
                Some(g) => g.read(read::release_pressed),
                None => self.paths.prepare(on, kind).await,
            }
        })
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Release, on, Sent::Kind(kind)) {
                Some(g) => g.read(read::release_pressed),
                None => self.paths.release(on, kind).await,
            }
        })
    }

    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Press(n), on, Sent::Press(press.clone())) {
                Some(g) => g.read(read::press),
                None => self.paths.press(on, n, press).await,
            }
        })
    }

    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a Close) -> Fut<'a, Result<Closed, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Close(n), on, Sent::Close(close.clone())) {
                Some(g) => g.read(read::close),
                None => self.paths.close(on, n, close).await,
            }
        })
    }

    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::AddPoint(n), on, Sent::Point(point.to_owned())) {
                Some(g) => g.read(read::add_point),
                None => self.paths.add_point(on, n, point).await,
            }
        })
    }

    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Change(n), on, Sent::Change(ask.clone())) {
                Some(g) => g.read(read::change),
                None => self.paths.change(on, n, ask).await,
            }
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
                Some(g) => g.read(read::comment),
                None => self.paths.comment(on, n, ask).await,
            }
        })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::File, on, Sent::File(ask.clone())) {
                Some(g) => g.read(read::file),
                None => self.paths.file(on, ask).await,
            }
        })
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move {
            match self.hear_on(Ask::Report, on, Sent::Report(ask.clone())) {
                Some(g) => g.read(read::report),
                None => self.paths.report(on, ask).await,
            }
        })
    }

    fn hints<'a>(&'a self, _on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<HintKind>, Down>> {
        Box::pin(async move {
            self.streams.fetch_add(1, Ordering::SeqCst);
            let (tx, rx) = mpsc::channel(16);
            self.hints.lock().unwrap().push(tx);
            Ok(rx)
        })
    }
}

/// A model that answers from a queue, and keeps what it was asked: each
/// round's messages and the tools on offer.
#[derive(Default)]
pub struct Script {
    answers: Mutex<VecDeque<Answer>>,
    /// When set, every call waits for it first: a turn held in flight.
    pub gate: Mutex<Option<Arc<tokio::sync::Notify>>>,
    pub asked: Mutex<Vec<Vec<Message>>>,
    pub tools: Mutex<Vec<Vec<ToolSpec>>>,
}

impl Script {
    pub fn push(&self, a: Answer) {
        self.answers.lock().unwrap().push_back(a);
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
                .ok_or(Failure::Other)
        })
    }
}

#[allow(dead_code)]
pub struct World {
    pub app: Arc<App>,
    pub industry: Arc<FakeIndustry>,
    pub model: Arc<Script>,
    pub clock: Arc<AtomicI64>,
    pub dir: TestDir,
}

pub fn site() -> Site {
    Site {
        url: URL.to_owned(),
        landing: "http://industry.example.org".to_owned(),
        version: "0.36.1".to_owned(),
        attachments: true,
        experimental: false,
        limits: Limits::default(),
        factories: [
            (
                "acme".to_owned(),
                Some("http://acme.example.org".to_owned()),
            ),
            ("beta".to_owned(), None),
        ]
        .into_iter()
        .collect(),
    }
}

/// N3 for factory acme, in industry's own shape (its samples are in
/// `tests/industry-samples/`).
pub const TICKETS: &str = r#"{"factory": "acme", "managed": true, "generatedAt": "2026-11-18T12:00:00Z", "age": 1, "tickets": [{"issue": 418, "title": "Decide what a limit counts", "url": "u", "author": "alice", "createdAt": 1793781600, "state": {"kind": "question", "says": "Waiting on an answer", "tone": "go"}, "hold": null, "waits": [], "epic": {"epic": 415, "part": 1}, "isEpic": false, "parts": [], "release": "0.9.0", "queue": null, "place": null, "labels": [], "urgent": true, "pinned": false, "asked": true}, {"issue": 415, "title": "Rate limits on the ticket API", "url": "u", "author": "bea", "createdAt": 1793781600, "state": {"kind": "queued", "says": "x", "tone": "go"}, "hold": null, "waits": [], "epic": null, "isEpic": true, "parts": [418, 419], "release": "0.9.0", "queue": null, "place": null, "labels": ["epic"], "urgent": false, "pinned": false, "asked": false}, {"issue": 419, "title": "429 answer with Retry-After", "url": "u", "author": "bea", "createdAt": 1793781600, "state": {"kind": "running", "says": "Being worked on", "tone": "go"}, "hold": null, "waits": [], "epic": {"epic": 415, "part": 2}, "isEpic": false, "parts": [], "release": "0.9.0", "queue": null, "place": null, "labels": [], "urgent": false, "pinned": false, "asked": false}, {"issue": 431, "title": "Index ticket titles and bodies", "url": "u", "author": "bea", "createdAt": 1793781600, "state": {"kind": "needs_person", "says": "Stopped, needs a person", "tone": "go"}, "hold": null, "waits": [], "epic": null, "isEpic": false, "parts": [], "release": "0.10.0", "queue": null, "place": null, "labels": [], "urgent": true, "pinned": false, "asked": false}, {"issue": 440, "title": "Footer overlaps the chat on phones", "url": "u", "author": "alice", "createdAt": 1793781600, "state": {"kind": "running", "says": "Being worked on", "tone": "go"}, "hold": null, "waits": [], "epic": null, "isEpic": false, "parts": [], "release": "0.11.0", "queue": null, "place": null, "labels": [], "urgent": false, "pinned": false, "asked": false}, {"issue": 457, "title": "Faster first load of the console", "url": "u", "author": "bea", "createdAt": 1793781600, "state": {"kind": "queued", "says": "Assigned to be worked on", "tone": "go"}, "hold": null, "waits": [], "epic": null, "isEpic": false, "parts": [], "release": null, "queue": null, "place": null, "labels": [], "urgent": false, "pinned": false, "asked": false}]}"#;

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
        "millwright": {"ask": null, "acts": []},
    })
}

pub fn releases() -> Value {
    serde_json::from_str(RELEASES).unwrap()
}

/// Where each of [`TICKETS`] is, from [`RELEASES`].
pub fn places() -> obeya::decide::Places {
    places_in(&releases())
}

/// The places in industry's R1 answer `v` as the port reads it; none when
/// it does not read.
pub fn places_in(v: &Value) -> obeya::decide::Places {
    obeya::answers::read(v)
        .map(|r| obeya::decide::Places::from_releases(&r))
        .unwrap_or_default()
}

/// Obeya's tickets in industry's N3 answer `v` as the port reads it; none
/// when it does not read as N3.
pub fn tickets_in(
    v: &Value,
    places: &obeya::decide::Places,
) -> Option<(Vec<obeya::decide::Ticket>, Option<String>)> {
    obeya::answers::read(v).map(|t| obeya::decide::tickets_from(&t, places))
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

    /// An Obeya with `site` instead of the usual one.
    pub fn with_site(site: Site) -> World {
        let dir = TestDir::new();
        let stores = Arc::new(Stores::open(&dir.path().join("state")).unwrap());
        let industry = signed_in_industry();
        let model = Arc::new(Script::default());
        let clock = Arc::new(AtomicI64::new(NOW));
        let c = Arc::clone(&clock);
        let memory = Arc::new(LocalMemory::new(Arc::clone(&stores)));
        let app = App::new(
            site,
            industry.clone(),
            model.clone(),
            memory,
            stores,
            Some(obeya::Secret::new(KEY)),
        )
        .with_clock(move || c.load(Ordering::SeqCst));
        World {
            app: Arc::new(app),
            industry,
            model,
            clock,
            dir,
        }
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
