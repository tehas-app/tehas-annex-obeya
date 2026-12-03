//! The HTTP side: the page shell, its files, the page API, the live stream
//! and the bridge fragment (spec sections 3 to 6). No framework: hyper 1
//! with one task per connection, and [`App::handle`] public so tests call
//! it without a socket.

mod api;
mod chat;
mod file_calls;
mod recall;
mod requests;
mod sharing;

pub use recall::{Reader, Recalled};

pub(crate) use chat::newest_press;

use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::body::Body;
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use serde_json::json;
use tokio::sync::mpsc;

use obeya_core::plain::SIGN_IN;

use crate::assets;
use crate::config::Config;
use crate::live::{Event, Hub, News};
use crate::session::{Sessions, Standing};
use obeya_core::answers::{
    self, Access, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow, Hint,
    LeftOut, Me, Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken,
    TextAdded, Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press, ReleaseKind, ReportAsk,
};
use obeya_core::bridge;
use obeya_core::decide::standing::{Heard, Shut};
use obeya_core::decide::{self, tickets::Ticket};
use obeya_core::outcomes::{Down, Fail, Why};
use obeya_port::industry::{Industry, On, Stream};
use obeya_port::memory::{Hit, Kind, Memory};
use obeya_port::model::Model;
use obeya_port::random::Random;
use obeya_port::store::{Chat, Draft, Line, LineData, Speaker, Store, Summary};
use obeya_port::{Fut, Secret};

pub type Out = BoxBody<Bytes, Infallible>;

/// A response as served: a live stream's body ends when the stop comes,
/// since a page's stream never ends by itself; any other is as it was.
struct Cut {
    body: Out,
    stop: Option<Fut<'static, ()>>,
}

/// Whether `r` is a live stream: only the page API's `live` route answers
/// one, to a signed-in person with standing on the factory.
fn streams(r: &Response<Out>) -> bool {
    r.headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes() == crate::kinds::STREAM.as_bytes())
}

impl Cut {
    fn live(r: Response<Out>, mut stopped: tokio::sync::watch::Receiver<bool>) -> Response<Self> {
        let streams = streams(&r);
        r.map(|body| Self {
            body,
            stop: streams.then(|| -> Fut<'static, ()> {
                Box::pin(async move {
                    let _ = stopped.wait_for(|s| *s).await;
                })
            }),
        })
    }
}

impl Body for Cut {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<hyper::body::Frame<Bytes>, Infallible>>> {
        if let Some(stop) = self.stop.as_mut()
            && stop.as_mut().poll(cx).is_ready()
        {
            return std::task::Poll::Ready(None);
        }
        std::pin::Pin::new(&mut self.body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> hyper::body::SizeHint {
        self.body.size_hint()
    }
}

/// The sample world `serve --fixture` runs on, as the program sees it. The
/// fixture implements it; the program names nothing else of the fixture.
pub trait Fixture: Send + Sync {
    /// The one person, signed in everywhere.
    fn login(&self) -> &str;
    /// Whether the debug output is on in this world (D17).
    fn experimental(&self) -> bool;
    /// How long a chosen answer takes to go on.
    fn choice_time(&self) -> Duration;
    /// The sample news, counted from the first live connection after a
    /// reset.
    fn news_start(self: Arc<Self>);
    /// A reset as the oracle asks for it: the world set from the route's
    /// body, its debug and search settings too, `now` (ms) being when.
    /// True for a first sign-in.
    fn reset_from(&self, asked: &[u8], now: i64) -> bool;
    /// The person's store and memory as the prototype seeds them.
    fn seed(
        &self,
        stores: &dyn Store,
        memory: &dyn Memory,
        first: bool,
        now: i64,
    ) -> Result<(), String>;
}

const COOKIE: &str = "obeya_session";
const SECURE_COOKIE: &str = "__Host-obeya_session";

/// How long a body may take as a whole, from the first byte read to the
/// last. The family it belongs to: industry answers in 60 s, the gateway in
/// 120 s, headers in 30 s. A body that trickles is not waited on: one of
/// these is a press of some thousands of bytes, a report or an upload the
/// page holds whole already, so a trickle is a stalled client and a stalled
/// client is let go rather than held (R6: the limit sits in the serving
/// code, and one named outcome comes out of it). The answer is a plain 408.
/// One body may take longer: a file's upload that keeps coming at a steady
/// rate, in one of [`SLOW_UPLOADS`] places, within the limits of
/// [`decide::limits::upload_end`] (F3), so a whole file is not refused on a
/// slow line. It too ends 30 s after its last data, and never before 30 s.
const BODY_LIMIT: Duration = Duration::from_millis(decide::limits::BODY_MS);

/// How many uploads may be read past [`BODY_LIMIT`] at once, for the whole
/// Obeya: a judgement, not a measurement. Each holds a connection and up to
/// a body's 14 MiB for at most the upload's cap (254 s), so eight hold at
/// most eight of [`MAX_CONNS`] and 112 MiB. Past them an upload is read
/// within [`BODY_LIMIT`], as every body was before: never refused, never
/// queued.
const SLOW_UPLOADS: usize = 8;

/// Which time limit a body is read within.
enum Within {
    /// [`BODY_LIMIT`]: every body but a steady upload's.
    Body,
    /// An upload's longer limit ([`decide::limits::upload_end`]), in one of
    /// the [`SLOW_UPLOADS`] places. The place is held as long as this is,
    /// so it is given back when the read ends, however it ends: a panic and
    /// a request that goes away drop it too.
    Upload(tokio::sync::OwnedSemaphorePermit),
}

/// Why a body was not read.
enum Unread {
    /// More than its route takes, or a read that failed: one answer for
    /// both, as before F3.
    TooLarge,
    /// Past its time limit: for an upload's longer one, how long it was
    /// read and the rule that ended it.
    Late(Option<(Duration, decide::limits::UploadCut)>),
}

/// How many connections Obeya serves at once besides live streams. Each
/// takes one of these places as it is accepted, before anything is known of
/// it, so connections that never sign in are bounded here. A browser's six
/// connections to one origin do not bound what reaches Obeya: behind an
/// HTTP/2 proxy (Caddy) each tab's live stream is a connection of its own.
/// So a connection that serves a live stream moves to [`LIVE_CONNS`] and
/// gives its place back (the blind review's finding C). Past the cap a new
/// connection is refused plainly and never queued: fail closed.
const MAX_CONNS: usize = 128;

/// The places for connections that serve a live stream, which only a
/// signed-in person with standing on the factory is given. With all of
/// them taken, a connection keeps its place under [`MAX_CONNS`]. Together
/// with the others, Obeya's inbound connections stay well within a default
/// limit of 1024 open files. That bound, 128 + 512 + 32, counts inbound
/// connections only: the outbound streams to industry, the stores' files
/// and the other calls come on top.
const LIVE_CONNS: usize = 512;

/// How many connections past [`MAX_CONNS`] are answered at once; one past
/// these too is closed unanswered.
const REFUSALS: usize = 32;

/// How long a refused connection's request is read before the 503 is
/// written, and how long what it sends after is read and dropped. A socket
/// closed with bytes unread answers with a reset, which can lose the 503
/// before the client reads it.
const REFUSAL_READ: Duration = Duration::from_millis(500);
const REFUSAL_LINGER: Duration = Duration::from_secs(1);

/// What a connection past [`MAX_CONNS`] is answered with.
const TOO_MANY: &str = "Too many are asking at once. Try again soon.";

/// The place a connection holds: one of [`MAX_CONNS`], or one of
/// [`LIVE_CONNS`] once it has served a live stream. It is given back when
/// the connection ends, however it ends.
struct Place {
    permit: tokio::sync::OwnedSemaphorePermit,
    live: bool,
}

impl Place {
    /// Moves to a place for live streams, if one is free, and gives the
    /// general place back. A connection keeps it for as long as it is open.
    fn go_live(&mut self, live: &Arc<tokio::sync::Semaphore>) {
        if self.live {
            return;
        }
        if let Ok(permit) = Arc::clone(live).try_acquire_owned() {
            self.permit = permit;
            self.live = true;
        }
    }
}

/// A connection past [`MAX_CONNS`], answered plainly: its request is read
/// until its headers end, within [`REFUSAL_READ`], then the 503 is written,
/// and what comes after is read and dropped within [`REFUSAL_LINGER`]
/// before the connection is let go. `_turn` is its place among
/// [`REFUSALS`], given back as this ends.
async fn refuse(
    mut stream: tokio::net::TcpStream,
    refusal: Bytes,
    _turn: tokio::sync::OwnedSemaphorePermit,
) {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let mut buf = [0u8; 4096];
    let asked = async {
        // The last bytes read, so headers that end across two reads are seen.
        let mut tail: Vec<u8> = Vec::new();
        while let Ok(n) = stream.read(&mut buf).await {
            if n == 0 {
                break;
            }
            tail.extend_from_slice(&buf[..n]);
            if tail.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
            let keep = tail.len().saturating_sub(3);
            tail.drain(..keep);
        }
    };
    let _ = tokio::time::timeout(REFUSAL_READ, asked).await;
    if tokio::time::timeout(REFUSAL_READ, stream.write_all(&refusal))
        .await
        .is_err()
    {
        return;
    }
    let _ = stream.shutdown().await;
    let rest = async { while matches!(stream.read(&mut buf).await, Ok(n) if n > 0) {} };
    let _ = tokio::time::timeout(REFUSAL_LINGER, rest).await;
}

/// What a page shows while industry's stream cannot be reached.
const UNREACHABLE: &str = "Live updates cannot be reached; trying again.";

const WENT_WRONG: &str = "Something went wrong on Obeya's side. Try again soon.";
const NOT_FROM_PAGE: &str = "This press must come from the page itself.";
const NO_READ: &str = "You cannot read this factory's tickets.";
const NO_OBEYA: &str = "There is no Obeya here.";
const DOWN: &str = "Obeya cannot reach the factory's records just now. Try again soon.";
const NOT_HERE: &str = "This chat is not here.";
/// Memory forgets before the store removes (hard rule 3), so a store that
/// fails after it leaves the chat or the history kept but no longer found.
const CHAT_FORGOTTEN: &str =
    "This chat is gone from search, but it could not be removed. Try again soon.";
const HISTORY_FORGOTTEN: &str =
    "Your history is gone from search, but it could not be cleared. Try again soon.";
pub const STALE: &str = "This chat changed in another window. It is shown as it is now.";

/// The factory's tickets as Obeya last read them.
#[derive(Clone, Debug)]
struct Cache {
    pub list: Vec<Ticket>,
    pub generated: Option<String>,
    /// The tickets industry could not read (OB-66), each why plain.
    pub left_out: Vec<LeftOut>,
    /// Whether the releases could not be read, so no ticket has its place
    /// (OB-57).
    pub places_unread: bool,
    pub at: i64,
    /// The number this read took when it began: a kept snapshot with a
    /// higher one read after this, and this one must not step it back
    /// (#461).
    started: u64,
}

/// The factory's tickets, the ones left out and whether the releases were
/// unread, all from one read of the cache (OB-118, hard rule 4): a refresh
/// between two reads never pairs one read's rows with another's flag.
#[derive(Clone, Debug, Default)]
pub(crate) struct TicketsRead {
    pub list: Vec<Ticket>,
    pub left_out: Vec<LeftOut>,
    pub places_unread: bool,
}

impl TicketsRead {
    pub(crate) fn ticket(&self, n: u64) -> Option<&Ticket> {
        self.list.iter().find(|t| t.n == n)
    }
}

/// Who is asking, once their session is known.
#[derive(Clone)]
pub struct Who {
    pub login: String,
    /// The cookie's session id.
    pub id: String,
    /// Industry's frame session.
    pub industry: String,
}

// The sessions are left out, as `Session`'s are: they never reach a log.
impl std::fmt::Debug for Who {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Who")
            .field("login", &self.login)
            .finish_non_exhaustive()
    }
}

pub struct App {
    /// The parsed `config.json`: what the page and the API are told about
    /// this Obeya.
    pub config: Config,
    pub industry: Arc<dyn Industry>,
    /// Industry's stream of hints, kept up by the industry adapter with
    /// its own retries and waits (R6, OB-77g).
    pub stream: Arc<dyn Stream>,
    pub model: Arc<dyn Model>,
    /// The person's memory, of the personal kind: no call reads across
    /// logins.
    pub memory: Arc<dyn Memory>,
    /// The shared memory, of the shared kind, when the config turns it on
    /// (`obeya.memory = "vipune"`): shared, non-personal items alone. It
    /// is read only through `recall`, by a reader of one factory.
    shared_memory: Option<Arc<dyn Memory>>,
    pub stores: Arc<dyn Store>,
    pub sessions: Arc<Sessions>,
    pub hub: Hub,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    /// The secure source of session, chat and file ids.
    random: Arc<dyn Random>,
    /// Where the server's log lines go: stderr, or a test's list. Shared
    /// with the shared memory's writer, which says its failures there.
    log: Arc<Log>,
    tickets: Mutex<HashMap<String, Cache>>,
    pending: Mutex<HashMap<String, usize>>,
    turn_locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    pressed: Mutex<HashMap<(String, u64), i64>>,
    /// How long each finished ticket's work took, by factory and number:
    /// it does not change once the ticket is finished, so it never expires.
    took: Mutex<HashMap<(String, u64), Option<i64>>>,
    filing: Mutex<HashSet<String>>,
    upstreams: Mutex<HashSet<(String, String)>>,
    /// Whether industry's stream is out of reach, by factory and person,
    /// once it has been: what a page opened since is told after its hello.
    /// Taken first: then hub, sessions or upstreams, and never this while
    /// holding any of them.
    reach: Mutex<HashMap<(String, String), bool>>,
    /// What the hints every person's stream carries have had told
    /// (`chat::Told`). Taken first: a note written while it is held takes
    /// `pending`, the hub's and the store's own, and nothing takes this
    /// while holding any of them.
    told: Mutex<chat::Told>,
    tasks: Arc<AtomicUsize>,
    /// Each refresh takes the next number as its read begins, so the cache
    /// can tell a newer snapshot from an older one out of order (#461).
    refresh_seq: AtomicU64,
    /// The places for calls that change a person's files (`file_calls`).
    file_calls: Arc<tokio::sync::Semaphore>,
    /// The [`SLOW_UPLOADS`] places for uploads read past [`BODY_LIMIT`].
    slow_uploads: Arc<tokio::sync::Semaphore>,
    key: Option<Secret>,
    /// The header industry's calls to the bridge carry the key in. Without
    /// it the bridge admits no one.
    bridge_header: Option<&'static str>,
    fixture: Option<Arc<dyn Fixture>>,
    /// How long a canned helper takes, in the fixture.
    delay: Duration,
}

/// Industry, as every part of Obeya calls it: whatever asks, a 401 for a
/// person's session ends every Obeya session that holds it, there and then,
/// so a tracker that no longer takes the person's sign-in signs them out of
/// every page and every task in the background at once.
struct Ending {
    inner: Arc<dyn Industry>,
    sessions: Arc<Sessions>,
}

impl Ending {
    /// A lost sign-in ends every session that holds it; a factory the
    /// person may no longer read forgets their standing on it. Only a
    /// factory's route says the second, so `factory` is none elsewhere.
    fn heard(&self, session: &str, factory: Option<&str>, d: Down) {
        match (d, factory) {
            (Down::SignIn, _) => self.sessions.end_industry(session),
            (Down::NotReader, Some(f)) => self.sessions.forget_standing(session, f),
            _ => {}
        }
    }

    /// The answer of a factory's method, watched.
    fn watch<T>(&self, on: On<'_>, r: Result<T, Fail>) -> Result<T, Fail> {
        if let Err(Fail::Down(d)) = &r {
            self.heard(on.session, Some(on.factory), *d);
        }
        r
    }

    /// The answer of a person's method, watched for the sign-in alone.
    fn watch_person<T>(&self, session: &str, r: Result<T, Fail>) -> Result<T, Fail> {
        if let Err(Fail::Down(d)) = &r {
            self.heard(session, None, *d);
        }
        r
    }
}

// Every method forwards to the inner industry, watched.
impl Industry for Ending {
    // ---- the person

    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        // No session yet, so nothing to end.
        self.inner.take(code, verifier)
    }

    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move { self.watch_person(session, self.inner.me(session).await) })
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        Box::pin(async move { self.watch_person(session, self.inner.sign_out(session).await) })
    }

    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        // Not a factory's route: a 403 there is an answer, not a lost reader.
        Box::pin(async move { self.watch_person(on.session, self.inner.access(on).await) })
    }

    // ---- the factory's records

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.tickets(on).await) })
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.releases(on).await) })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<answers::Ticket, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.ticket(on, n).await) })
    }

    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.console(on, n, offset).await) })
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.flow(on, n).await) })
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.may_report(on).await) })
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.skills(on).await) })
    }

    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            let r = self.inner.hints(on).await;
            if let Err(d) = &r {
                self.heard(on.session, Some(on.factory), *d);
            }
            r
        })
    }

    // ---- the releases

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.plan(on).await) })
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.apply(on, ask).await) })
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.move_unit(on, ask).await) })
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.prepare(on, kind).await) })
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.release(on, kind).await) })
    }

    // ---- a ticket

    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.press(on, n, press).await) })
    }

    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a Close) -> Fut<'a, Result<Closed, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.close(on, n, close).await) })
    }

    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.add_point(on, n, point).await) })
    }

    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.change(on, n, ask).await) })
    }

    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.comment(on, n, ask).await) })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.file(on, ask).await) })
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.report(on, ask).await) })
    }
}

/// Counts a background task while it runs, even through a panic.
struct Running(Arc<AtomicUsize>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Where the server's log lines go, set by `App::with_log` whenever it
/// comes: the parts that write beside the app hold the same.
struct Log(RwLock<Say>);

/// What writes one line of the server's log.
type Say = Box<dyn Fn(std::fmt::Arguments<'_>) + Send + Sync>;

impl Log {
    fn say(&self, said: std::fmt::Arguments<'_>) {
        (self.0.read().unwrap_or_else(|e| e.into_inner()))(said);
    }
}

fn kit(mut r: Response<Out>) -> Response<Out> {
    let h = r.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static(
            "default-src 'none'; frame-ancestors 'none'",
        ));
    r
}

fn body(bytes: impl Into<Bytes>) -> Out {
    Full::new(bytes.into()).map_err(|e| match e {}).boxed()
}

fn reply(status: StatusCode, kind: &'static str, b: impl Into<Bytes>) -> Response<Out> {
    let mut r = Response::new(body(b));
    *r.status_mut() = status;
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    r
}

fn json_reply<T: serde::Serialize + ?Sized>(status: StatusCode, v: &T) -> Response<Out> {
    match serde_json::to_string(v) {
        Ok(text) => reply(status, crate::kinds::JSON, text),
        // Not seen: what Obeya answers is JSON already, or plain fields.
        // Half an answer is never sent.
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, WENT_WRONG),
    }
}

fn ok<T: serde::Serialize + ?Sized>(v: &T) -> Response<Out> {
    json_reply(StatusCode::OK, v)
}

fn error(status: StatusCode, why: &str) -> Response<Out> {
    json_reply(status, &Said::why(why))
}

/// What a refusal answers: its `error`, and only the extra keys that say
/// something. Every refusal body is built from here, so each key is
/// written once (#427).
#[derive(serde::Serialize)]
struct Said {
    error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    stale: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sign_in: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    planned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ask: Option<SaidAsk>,
}

/// The open ask a refusal hands the page, so the person can answer it
/// where they stand.
#[derive(serde::Serialize)]
struct SaidAsk {
    question: String,
    options: Vec<String>,
}

impl Said {
    /// A refusal that only says why.
    fn why(error: impl Into<String>) -> Said {
        Said {
            error: error.into(),
            stale: None,
            version: None,
            limit: None,
            sign_in: None,
            planned: None,
            ask: None,
        }
    }
}

/// A store that cannot be read: a failure the page shows, never
/// "gone".
fn store_failed() -> Response<Out> {
    error(StatusCode::INTERNAL_SERVER_ERROR, WENT_WRONG)
}

fn sign_in() -> Response<Out> {
    let mut said = Said::why(SIGN_IN);
    said.sign_in = Some(true);
    json_reply(StatusCode::UNAUTHORIZED, &said)
}

fn not_found() -> Response<Out> {
    reply(
        StatusCode::NOT_FOUND,
        crate::kinds::page_kind("txt").expect("the page txt row went from the kind table"),
        "Not found.\n",
    )
}

/// An upload's body, read frame by frame within `max` and within its
/// longer time limit, which [`decide::limits::upload_end`] works out again
/// after each frame with data in it: a frame with none is not progress.
/// It keeps only the bytes that came, so a length the request claims sets
/// nothing aside. A size failure or a read error is [`Unread::TooLarge`],
/// as a body read whole says it.
async fn upload_body<B>(body: B, max: usize) -> Result<Bytes, Unread>
where
    B: Body,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    use bytes::Buf as _;
    let limit = u64::try_from(max).unwrap_or(u64::MAX);
    let mut body = std::pin::pin!(Limited::new(body, max));
    let start = tokio::time::Instant::now();
    let mut got: u64 = 0;
    let mut parts: Vec<Bytes> = Vec::new();
    let mut end = decide::limits::upload_end(0, got, limit);
    loop {
        // A deadline past what the clock can hold is no deadline.
        let deadline = start.checked_add(Duration::from_millis(end.0));
        let late = async {
            match deadline {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        let frame = tokio::select! {
            biased;
            () = late => return Err(Unread::Late(Some((start.elapsed(), end.1)))),
            frame = body.frame() => frame,
        };
        let data = match frame {
            None => break,
            Some(Err(_)) => return Err(Unread::TooLarge),
            Some(Ok(frame)) => match frame.into_data() {
                Ok(data) => data,
                Err(_) => continue,
            },
        };
        let n = data.remaining();
        if n == 0 {
            continue;
        }
        let mut data = data;
        parts.push(data.copy_to_bytes(n));
        got = got.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
        end = decide::limits::upload_end(ms_up(start.elapsed()), got, limit);
    }
    Ok(match parts.len() {
        1 => parts.swap_remove(0),
        _ => {
            let mut all = bytes::BytesMut::with_capacity(usize::try_from(got).unwrap_or(max));
            for part in parts {
                all.extend_from_slice(&part);
            }
            all.freeze()
        }
    })
}

/// A time in whole milliseconds, rounded up, so the 30 s with no data are
/// never counted from before the data came.
fn ms_up(d: Duration) -> u64 {
    let ms = d.as_millis() + u128::from(!d.subsec_nanos().is_multiple_of(1_000_000));
    u64::try_from(ms).unwrap_or(u64::MAX)
}

/// Which limit ended an upload's read, as the log says it.
fn cut_words(cut: decide::limits::UploadCut) -> String {
    use decide::limits::{UPLOAD_RATE, UploadCut};
    match cut {
        UploadCut::Quiet => format!("no data for {}s", BODY_LIMIT.as_secs()),
        UploadCut::Slow => format!("slower than {} kbit/s", UPLOAD_RATE * 8 / 1024),
        UploadCut::Cap => "at the most an upload may take".to_owned(),
    }
}

fn segments(path: &str) -> Vec<&str> {
    path.strip_prefix('/').unwrap_or(path).split('/').collect()
}

/// One query parameter, percent-decoded.
fn query(q: Option<&str>, name: &str) -> Option<String> {
    q?.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (k == name).then(|| percent_decode(v))
    })
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            (k == name).then(|| v.to_owned())
        })
}

impl App {
    pub fn new(
        config: Config,
        industry: Arc<dyn Industry>,
        // Who keeps the stream of hints up, made over the watched industry:
        // the industry adapter's `Keeper`, named by the one that composes
        // the app (R8), as `HttpIndustry` is.
        keep_stream: fn(Arc<dyn Industry>) -> Arc<dyn Stream>,
        model: Arc<dyn Model>,
        memory: Arc<dyn Memory>,
        stores: Arc<dyn Store>,
        key: Option<Secret>,
    ) -> App {
        // One port, two kinds: the person's memory is never a shared one.
        assert_eq!(
            memory.kind(),
            Kind::Personal,
            "a person's memory must be of the personal kind"
        );
        let sessions = Arc::new(Sessions::default());
        let ending: Arc<dyn Industry> = Arc::new(Ending {
            inner: industry,
            sessions: Arc::clone(&sessions),
        });
        // The stream's asks go through the same watched industry as every
        // other ask, and are re-made by the adapter's policy (R6).
        let stream = keep_stream(Arc::clone(&ending));
        App {
            config,
            industry: ending,
            stream,
            model,
            memory,
            shared_memory: None,
            stores,
            sessions,
            hub: Hub::default(),
            clock: Box::new(crate::clock::now_ms),
            random: Arc::new(crate::random::System),
            log: Arc::new(Log(RwLock::new(Box::new(|said| eprintln!("{said}"))))),
            tickets: Mutex::new(HashMap::new()),
            pending: Mutex::new(HashMap::new()),
            turn_locks: Mutex::new(HashMap::new()),
            pressed: Mutex::new(HashMap::new()),
            took: Mutex::new(HashMap::new()),
            filing: Mutex::new(HashSet::new()),
            upstreams: Mutex::new(HashSet::new()),
            reach: Mutex::new(HashMap::new()),
            told: Mutex::new(chat::Told::default()),
            tasks: Arc::new(AtomicUsize::new(0)),
            refresh_seq: AtomicU64::new(0),
            file_calls: Arc::new(tokio::sync::Semaphore::new(file_calls::PLACES)),
            slow_uploads: Arc::new(tokio::sync::Semaphore::new(SLOW_UPLOADS)),
            key,
            bridge_header: None,
            fixture: None,
            delay: Duration::ZERO,
        }
    }

    /// The same with another clock, in milliseconds. For tests.
    pub fn with_clock(mut self, f: impl Fn() -> i64 + Send + Sync + 'static) -> App {
        self.clock = Box::new(f);
        self
    }

    /// The same with another secure source. For tests, to pin an id.
    pub fn with_random(mut self, from: Arc<dyn Random>) -> App {
        self.random = from;
        self
    }

    /// The same with its log lines written to `f`, not stderr. For tests.
    pub fn with_log(self, f: impl Fn(std::fmt::Arguments<'_>) + Send + Sync + 'static) -> App {
        *self.log.0.write().unwrap_or_else(|e| e.into_inner()) = Box::new(f);
        self
    }

    /// A line in the server's log.
    fn warn(&self, said: std::fmt::Arguments<'_>) {
        self.log.say(said);
    }

    /// A write to chat `cid` beside the answer, which its caller does not
    /// stop on: a failure is said, never taken for one kept, and never
    /// tried again.
    pub(crate) fn unkept<T, E: std::fmt::Display>(&self, cid: &str, what: &str, r: Result<T, E>) {
        if let Err(e) = r {
            self.warn(format_args!(
                "tehas-obeya: chat {cid}: {what} was not kept: {e}"
            ));
        }
    }

    /// The same with the shared memory, which must be of the shared kind:
    /// a person's memory is never handed out as the shared one. What a
    /// ticket's view and the releases board answer is written there from
    /// now on (`sharing`), and nothing of a person's.
    pub fn with_shared_memory(mut self, shared: Arc<dyn Memory>) -> App {
        assert_eq!(
            shared.kind(),
            Kind::Shared,
            "the shared memory must be of the shared kind"
        );
        self.industry = Arc::new(sharing::Sharing::new(
            Arc::clone(&self.industry),
            Arc::clone(&shared),
            Arc::clone(&self.log),
            Arc::clone(&self.tasks),
        ));
        self.shared_memory = Some(shared);
        self
    }

    /// The header the bridge reads the key from, named by the composer so
    /// the program does not know industry's wire.
    pub fn with_bridge_header(mut self, name: &'static str) -> App {
        self.bridge_header = Some(name);
        self
    }

    /// The fixture's Obeya: everyone is its person, signed in, and canned
    /// helpers take `delay`.
    pub fn with_fixture(mut self, world: Arc<impl Fixture + 'static>, delay: Duration) -> App {
        self.fixture = Some(world);
        self.delay = delay;
        self
    }

    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    /// The secure source ids are made from.
    pub fn random(&self) -> &dyn Random {
        &*self.random
    }

    /// Whether the experimental parts are on (D17): `[obeya] experimental`,
    /// or in the fixture, its world's.
    pub(crate) fn experimental(&self) -> bool {
        match &self.fixture {
            Some(w) => w.experimental(),
            None => self.config.obeya.experimental,
        }
    }

    pub(crate) fn fixture(&self) -> Option<&Arc<dyn Fixture>> {
        self.fixture.as_ref()
    }

    /// Runs `fut` in the background, counted for [`App::settled`].
    fn spawn(self: &Arc<Self>, fut: impl Future<Output = ()> + Send + 'static) {
        self.tasks.fetch_add(1, Ordering::SeqCst);
        let guard = Running(Arc::clone(&self.tasks));
        tokio::spawn(async move {
            let _guard = guard;
            fut.await;
        });
    }

    /// Waits until no background task runs: for the stop, and for tests.
    pub async fn settled(&self) {
        while self.tasks.load(Ordering::SeqCst) > 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Forgets what the fixture changes: tickets read, turns, presses.
    fn forget(&self) {
        self.tickets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.pressed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    /// Serves until `stop` comes, then stops gracefully: the live streams
    /// end at once, the other open requests and the background work
    /// ([`App::spawn`]) are let finish within one `grace`, and it returns,
    /// whether they did or not.
    pub async fn serve(
        self: Arc<Self>,
        listener: tokio::net::TcpListener,
        stop: impl Future<Output = ()>,
        grace: Duration,
    ) {
        let (stopping, stopped) = tokio::sync::watch::channel(false);
        // The open connections; those left at the end of the grace are cut
        // when the set is dropped.
        let mut conns = tokio::task::JoinSet::new();
        let places = Arc::new(tokio::sync::Semaphore::new(MAX_CONNS));
        let live = Arc::new(tokio::sync::Semaphore::new(LIVE_CONNS));
        let refusing = Arc::new(tokio::sync::Semaphore::new(REFUSALS));
        // The whole refusal for a connection past the cap, ready to write
        // once what was asked is read, within its short time (`refuse`).
        let refusal: Bytes = {
            let said =
                serde_json::to_string(&Said::why(TOO_MANY)).unwrap_or_else(|_| "{}".to_owned());
            format!(
                "HTTP/1.1 503 Service Unavailable\r\n\
                 content-type: {}\r\n\
                 content-length: {}\r\n\
                 cache-control: no-store\r\n\
                 x-content-type-options: nosniff\r\n\
                 connection: close\r\n\r\n{said}",
                crate::kinds::JSON,
                said.len()
            )
            .into_bytes()
            .into()
        };
        tokio::pin!(stop);
        loop {
            // The stop first: nothing is accepted once it has come.
            let accepted = tokio::select! {
                biased;
                () = &mut stop => break,
                Some(_) = conns.join_next(), if !conns.is_empty() => continue,
                a = listener.accept() => a,
            };
            let Ok((stream, _)) = accepted else {
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            };
            let Ok(permit) = Arc::clone(&places).try_acquire_owned() else {
                // Past the cap nothing is queued: a plain no, then the
                // connection is let go. Past the refusals too, it is let go
                // at once.
                if let Ok(turn) = Arc::clone(&refusing).try_acquire_owned() {
                    conns.spawn(refuse(stream, Bytes::clone(&refusal), turn));
                }
                continue;
            };
            let place = Arc::new(Mutex::new(Place {
                permit,
                live: false,
            }));
            let live = Arc::clone(&live);
            let app = Arc::clone(&self);
            let mut ending = stopped.clone();
            let stopped = stopped.clone();
            conns.spawn(async move {
                let io = hyper_util::rt::TokioIo::new(stream);
                let service = hyper::service::service_fn(move |req| {
                    let app = Arc::clone(&app);
                    let stopped = stopped.clone();
                    let (place, live) = (Arc::clone(&place), Arc::clone(&live));
                    async move {
                        let r = app.handle(req).await;
                        if streams(&r) {
                            place
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .go_live(&live);
                        }
                        Ok::<_, Infallible>(Cut::live(r, stopped))
                    }
                });
                // A client that never finishes its headers is let go.
                let conn = hyper::server::conn::http1::Builder::new()
                    .timer(hyper_util::rt::TokioTimer::new())
                    .header_read_timeout(Duration::from_secs(30))
                    .keep_alive(true)
                    .serve_connection(io, service);
                tokio::pin!(conn);
                tokio::select! {
                    _ = &mut conn => {}
                    () = async { let _ = ending.wait_for(|s| *s).await; } => {
                        conn.as_mut().graceful_shutdown();
                        let _ = conn.await;
                    }
                }
            });
        }
        drop(listener);
        let _ = stopping.send(true);
        // One deadline for both: requests first, since one may start work.
        let ended = async {
            while conns.join_next().await.is_some() {}
            self.settled().await;
        };
        let _ = tokio::time::timeout(grace, ended).await;
    }

    /// Answers one request.
    pub async fn handle<B>(self: Arc<Self>, req: Request<B>) -> Response<Out>
    where
        B: Body + Send + 'static,
        B::Data: Send,
        B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        let method = req.method().clone();
        let path = req.uri().path().to_owned();
        let q = req.uri().query().map(str::to_owned);
        let headers = req.headers().clone();
        let segs: Vec<String> = segments(&path).into_iter().map(str::to_owned).collect();
        let s: Vec<&str> = segs.iter().map(String::as_str).collect();
        // A body is read only by the arms below that take one, each to its
        // own cap: the fixture's reset here, and the page API in
        // `api::route` after the person and standing have answered (audit
        // F3), to the cap of its route (`api::body_max`).
        let r = match (&method, s.as_slice()) {
            (&Method::GET, ["health"]) => {
                let kind = crate::kinds::page_kind("txt")
                    .expect("the page txt row went from the kind table");
                reply(StatusCode::OK, kind, "ok")
            }
            (&Method::GET, ["f", f]) if self.config.factories.contains_key(*f) => {
                let kind = crate::kinds::page_kind("txt")
                    .expect("the page txt row went from the kind table");
                let mut r = reply(StatusCode::PERMANENT_REDIRECT, kind, "");
                if let Ok(v) = HeaderValue::from_str(&decide::refs::page_base(f)) {
                    r.headers_mut().insert(header::LOCATION, v);
                }
                r
            }
            (&Method::GET, ["f", f, ""]) => self.page(f, true, &headers).await,
            (&Method::GET, ["f", f, "c", cid]) => {
                self.page(f, decide::refs::is_chat_id(cid), &headers).await
            }
            (&Method::GET, ["f", f, "t", n]) => {
                self.page(f, decide::refs::ticket_number(n).is_some(), &headers)
                    .await
            }
            (&Method::GET, ["assets", rest @ ..]) => return asset(&rest.join("/"), &headers),
            (&Method::GET, ["bridge", file]) => self.bridge(file, &headers),
            (&Method::POST, ["fixture", "reset"]) if self.fixture.is_some() => {
                let raw = match self
                    .body(req.into_body(), api::BODY_MAX, Within::Body)
                    .await
                {
                    Ok(raw) => raw,
                    Err(r) => return kit(r),
                };
                if !self.reset(&raw).await {
                    return kit(store_failed());
                }
                ok(&json!({"reset": true}))
            }
            (_, ["api", rest @ ..]) => {
                let rest: Vec<String> = rest.iter().map(|x| (*x).to_owned()).collect();
                api::route(
                    &self,
                    &method,
                    &rest,
                    q.as_deref(),
                    &headers,
                    req.into_body(),
                )
                .await
            }
            _ => not_found(),
        };
        kit(r)
    }

    /// The time limit for an upload that may be slow: the longer one while
    /// one of the [`SLOW_UPLOADS`] places is free, taken without waiting,
    /// and [`BODY_LIMIT`] when none is.
    fn upload_limit(&self) -> Within {
        Arc::clone(&self.slow_uploads)
            .try_acquire_owned()
            .map_or(Within::Body, Within::Upload)
    }

    /// One request's body, read whole within `max` and within the time
    /// limit `within`, or the answer to give instead: too large, or too
    /// slow. Effects at the edge (R3): everything that decides on a body
    /// reads the bytes handed here, so no route can buffer past its cap,
    /// which goes by the route's method and shape (`api::body_max`), and
    /// none can wait on a stalled client.
    async fn body<B>(&self, body: B, max: usize, within: Within) -> Result<Bytes, Response<Out>>
    where
        B: Body + Send + 'static,
        B::Data: Send,
        B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        let read = match within {
            Within::Body => {
                let read = async {
                    Limited::new(body, max)
                        .collect()
                        .await
                        .map(|b| b.to_bytes())
                        .map_err(|_| Unread::TooLarge)
                };
                tokio::time::timeout(BODY_LIMIT, read)
                    .await
                    .unwrap_or(Err(Unread::Late(None)))
            }
            Within::Upload(place) => {
                let read = upload_body(body, max).await;
                drop(place);
                read
            }
        };
        match read {
            Ok(raw) => Ok(raw),
            Err(Unread::TooLarge) => Err(error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "That is more than one press may send.",
            )),
            Err(Unread::Late(how)) => {
                match how {
                    None => self.warn(format_args!(
                        "a read stopped within {}s",
                        BODY_LIMIT.as_secs()
                    )),
                    Some((after, cut)) => self.warn(format_args!(
                        "an upload's read stopped after {}s: {}",
                        after.as_secs(),
                        cut_words(cut)
                    )),
                }
                Err(error(
                    StatusCode::REQUEST_TIMEOUT,
                    "That took too long to send.",
                ))
            }
        }
    }

    /// A factory's page. It holds no data until the person signs in; once
    /// they have, it is served only to a person industry says may read the
    /// factory (fail closed: an answer that cannot be had serves no page).
    async fn page(
        self: &Arc<Self>,
        factory: &str,
        well_formed: bool,
        headers: &HeaderMap,
    ) -> Response<Out> {
        let Some(named) = self.config.factories.get(factory) else {
            return page_missing(NO_OBEYA);
        };
        if !well_formed {
            return page_missing("This address names nothing here.");
        }
        if let Ok(who) = self.who(headers)
            && let Err(shut) = self.standing(&who, factory).await
        {
            match shut {
                // Signed out since: the page asks for a sign-in.
                Shut::SignIn => {}
                Shut::NotReader => return page_said(StatusCode::FORBIDDEN, NO_READ),
                Shut::NoObeya => return page_missing(NO_OBEYA),
                Shut::Down => return page_said(StatusCode::BAD_GATEWAY, DOWN),
            }
        }
        let html = assets::shell(
            factory,
            &self.config.workshop.landing,
            &self.config.industry_version,
            self.config.obeya.attachments,
        );
        let ancestors = named.dashboard.as_deref().unwrap_or("'none'");
        let policy = format!(
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; \
             font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; \
             form-action 'self'; frame-src http: https:; frame-ancestors {ancestors}"
        );
        let mut r = reply(StatusCode::OK, crate::kinds::HTML, html);
        if let Ok(v) = HeaderValue::from_str(&policy) {
            r.headers_mut().insert(header::CONTENT_SECURITY_POLICY, v);
        }
        r
    }

    fn bridge(&self, file: &str, headers: &HeaderMap) -> Response<Out> {
        let Some(factory) = file.strip_suffix(".json") else {
            return not_found();
        };
        let given = self
            .bridge_header
            .and_then(|name| headers.get(name))
            .map(HeaderValue::as_bytes)
            .unwrap_or_default();
        let admitted = match &self.key {
            Some(k) => !given.is_empty() && crate::secrets::same(given, k.text().as_bytes()),
            None => false,
        };
        if !admitted {
            return error(StatusCode::UNAUTHORIZED, "Obeya's key is missing or wrong.");
        }
        if !self.config.factories.contains_key(factory) {
            return error(StatusCode::NOT_FOUND, NO_OBEYA);
        }
        let watched = self.hub.watching(factory) > 0;
        let now = self.now();
        let cache = self.tickets.lock().unwrap_or_else(|e| e.into_inner());
        let tickets = cache
            .get(factory)
            .filter(|c| bridge::notes_fresh(now - c.at, watched))
            .map(|c| c.list.as_slice());
        ok(&bridge::fragment(
            factory,
            &self.config.obeya.url,
            self.now(),
            tickets,
        ))
    }

    /// The fixture's world reset as `asked`, what it changed forgotten,
    /// and the person's store seeded again. False when the seed, which
    /// clears the store, has no place to run: nothing has changed.
    async fn reset(self: &Arc<Self>, asked: &[u8]) -> bool {
        let Some(world) = self.fixture.clone() else {
            return true;
        };
        let Some(place) = self.file_place().await else {
            return false;
        };
        let first = world.reset_from(asked, self.now());
        self.forget();
        let app = Arc::clone(self);
        let seed = move || world.seed(&*app.stores, &*app.memory, first, app.now());
        let _ = file_calls::blocking(place, seed).await;
        true
    }

    // ------------------------------------------------------------ people

    /// The person a request is from, or the answer to give instead.
    fn who(&self, headers: &HeaderMap) -> Result<Who, Response<Out>> {
        if let Some(w) = &self.fixture {
            return Ok(Who {
                login: w.login().to_owned(),
                id: "fixture".to_owned(),
                industry: "fixture".to_owned(),
            });
        }
        // Over https the plain name is never read: a sibling host or a
        // plain-http answer could toss it, and the `__Host-` prefix exists
        // to stop exactly that. Over http nothing changes: the plain name
        // is what the cookie is set under, and is read as today.
        let id = if self.config.obeya.url.starts_with("https://") {
            cookie(headers, SECURE_COOKIE)
        } else {
            cookie(headers, SECURE_COOKIE).or_else(|| cookie(headers, COOKIE))
        }
        .ok_or_else(sign_in)?;
        let s = self.sessions.get(&id, self.now()).ok_or_else(sign_in)?;
        Ok(Who {
            login: s.login,
            id,
            industry: s.industry,
        })
    }

    /// Whether a write comes from Obeya's own page.
    fn is_from_page(&self, headers: &HeaderMap) -> bool {
        let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
        match &self.fixture {
            Some(_) => {
                let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
                origin.is_some() && origin.map(str::to_owned) == host.map(|h| format!("http://{h}"))
            }
            None => origin == Some(self.config.obeya.url.as_str()),
        }
    }

    /// The session cookie that holds `id`.
    fn cookie(&self, id: &str, max_age: Option<u32>) -> String {
        let age = max_age.map_or(String::new(), |a| format!("; Max-Age={a}"));
        if self.config.obeya.url.starts_with("https://") {
            format!("{SECURE_COOKIE}={id}; Path=/; HttpOnly; SameSite=Lax; Secure{age}")
        } else {
            format!("{COOKIE}={id}; Path=/; HttpOnly; SameSite=Lax{age}")
        }
    }

    /// What `who` may do on `factory`, from industry, kept a minute, or why
    /// they are not let in.
    async fn standing(&self, who: &Who, factory: &str) -> Result<Standing, Shut> {
        if !self.config.factories.contains_key(factory) {
            return Err(Shut::NoObeya);
        }
        let now = self.now();
        if let Some(st) = self.sessions.standing(&who.id, factory, now) {
            return gate(st);
        }
        let on = On {
            session: &who.industry,
            factory,
        };
        let read = match decide::standing::heard(self.industry.access(on).await) {
            Heard::Granted(read) => read,
            Heard::Last => return self.last_standing(who, factory),
            Heard::Hidden => {
                self.sessions.forget_standing(&who.industry, factory);
                return Err(Shut::NotReader);
            }
            Heard::Shut(shut) => {
                if shut == Shut::SignIn {
                    self.sessions.end_industry(&who.industry);
                }
                return Err(shut);
            }
        };
        let st = Standing {
            can_read: read.can_read,
            can_file: read.can_file,
            allowed: read.allowed,
        };
        self.sessions
            .keep_standing(&who.id, factory, st.clone(), now);
        gate(st)
    }

    fn last_standing(&self, who: &Who, factory: &str) -> Result<Standing, Shut> {
        match self.sessions.last_standing(&who.id, factory) {
            Some(st) => gate(st),
            None => Err(Shut::Down),
        }
    }

    /// The answer to a call industry did not answer: sign in again, or
    /// try again soon.
    fn down(&self, who: &Who, d: Down) -> Response<Out> {
        match d {
            Down::SignIn => {
                self.sessions.end_industry(&who.industry);
                sign_in()
            }
            Down::Unreachable | Down::Unheard => error(StatusCode::BAD_GATEWAY, DOWN),
            Down::NotReader => error(StatusCode::FORBIDDEN, NO_READ),
        }
    }

    /// Industry's no, in the one answer (#428): out of reach reads as
    /// down, and a refusal as a conflict that says why in its own words,
    /// or `when_silent` when it said none. A size refusal is a conflict
    /// too: trying again would not change it. Only what industry did not
    /// answer at all reads as its being out of reach. Handlers keep just
    /// the arms they mean differently.
    pub(crate) fn failed(&self, who: &Who, f: Fail, when_silent: &str) -> Response<Out> {
        match f {
            Fail::Down(d) => self.down(who, d),
            Fail::Unreadable => error(StatusCode::BAD_GATEWAY, DOWN),
            Fail::Refused(r) => match r.why {
                Why::Missing => error(StatusCode::NOT_FOUND, decide::text::NO_SUCH_OPEN_TICKET),
                Why::Invalid | Why::Forbidden | Why::Conflict | Why::TooLarge => {
                    error(StatusCode::CONFLICT, &r.sentence_or(when_silent))
                }
                _ => error(StatusCode::BAD_GATEWAY, DOWN),
            },
        }
    }

    /// A live industry session of `login`, for work in the background.
    pub(crate) fn session_of(&self, login: &str) -> Option<String> {
        if self.fixture.is_some() {
            return Some("fixture".to_owned());
        }
        self.sessions.any_of(login, self.now())
    }

    // ----------------------------------------------------------- tickets

    /// The factory's tickets as last read.
    pub(crate) fn tickets_of(&self, factory: &str) -> Vec<Ticket> {
        self.tickets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(factory)
            .map(|c| c.list.clone())
            .unwrap_or_default()
    }

    /// The last read of the factory's tickets, whole, under one lock.
    pub(crate) fn tickets_read_of(&self, factory: &str) -> TicketsRead {
        self.tickets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(factory)
            .map(|c| TicketsRead {
                list: c.list.clone(),
                left_out: c.left_out.clone(),
                places_unread: c.places_unread,
            })
            .unwrap_or_default()
    }

    pub(crate) fn ticket(&self, factory: &str, n: u64) -> Option<Ticket> {
        self.tickets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(factory)
            .and_then(|c| c.list.iter().find(|t| t.n == n).cloned())
    }

    /// Whether ticket `n` is frozen, read now rather than guessed from an
    /// old list: the factory is asked fresh, so a hold never runs on a
    /// stale or empty cache. A factory that cannot answer now answers
    /// `Down`; a ticket that is not in the read is not frozen.
    pub(crate) async fn frozen_now(
        self: &Arc<Self>,
        factory: &str,
        session: &str,
        n: u64,
    ) -> Result<bool, Down> {
        self.tickets_fresh(factory, session, decide::limits::TICKETS_FRESH_MS)
            .await?;
        Ok(self.ticket(factory, n).is_some_and(|t| t.frozen))
    }

    /// The planning plus production seconds of the factory's last finished
    /// tickets, newest last, at most [`decide::frozen::ESTIMATE_PAST_MAX`]: the
    /// highest numbers stand for the newest. Factory data only, read as
    /// `session`; a view that cannot be read is left out and read again
    /// next time.
    pub(crate) async fn past_durations(&self, factory: &str, session: &str) -> Vec<i64> {
        let mut done: Vec<u64> = self
            .tickets_of(factory)
            .iter()
            .filter(|t| !t.is_epic && t.stage == Some(decide::state::Stage::Ship))
            .map(|t| t.n)
            .collect();
        done.sort_unstable_by(|a, b| b.cmp(a));
        done.truncate(decide::frozen::ESTIMATE_PAST_MAX);
        let mut out = Vec::new();
        for n in done {
            let key = (factory.to_owned(), n);
            let known = self
                .took
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&key)
                .copied();
            let span = match known {
                Some(s) => s,
                None => match self.industry.ticket(On { session, factory }, n).await {
                    // Read as it came, whether or not it reads as a view.
                    Ok(t) => match t.doc.finished() {
                        Some(f) => {
                            self.took
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .insert(key, f.took);
                            f.took
                        }
                        None => None,
                    },
                    Err(_) => None,
                },
            };
            out.extend(span);
        }
        out.reverse();
        out
    }

    fn cache_age(&self, factory: &str) -> Option<i64> {
        self.tickets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(factory)
            .map(|c| self.now() - c.at)
    }

    /// Reads the factory's tickets from industry as `session`, keeps them,
    /// and tells what changed: the pages, the chats about a ticket whose
    /// stage moved, and those about a ready ticket whose preview came up.
    async fn refresh(self: &Arc<Self>, factory: &str, session: &str) -> Result<Cache, Down> {
        // Where each ticket is comes from the releases: the list names only
        // the version of its milestone.
        let on = On { session, factory };
        // The number says when this read began: a refresh started later
        // takes a higher one, and the cache keeps the higher (#461).
        let started = self.refresh_seq.fetch_add(1, Ordering::SeqCst);
        let (a, r) = tokio::join!(self.industry.tickets(on), self.industry.releases(on));
        // A list that is not N3's shape, or any no, is industry not answering.
        let a = match a {
            Ok(a) => a,
            Err(Fail::Down(d)) => return Err(d),
            Err(_) => return Err(Down::Unreachable),
        };
        let places = decide::releases::Places::read(&r)?;
        let places_unread = places.is_none();
        let (list, generated) = decide::tickets::tickets_from(&a, &places.unwrap_or_default());
        let fresh = Cache {
            list,
            generated,
            left_out: a.left_out,
            places_unread,
            at: self.now(),
            started,
        };
        let (changes, previews, moved, changed) = {
            let mut cache = self.tickets.lock().unwrap_or_else(|e| e.into_inner());
            // A read that began after this one may already be kept: this
            // one came from before it, so it neither replaces that nor
            // tells its news, and hands back the kept snapshot instead,
            // one consistent read for the caller (OB-118, #461).
            if let Some(kept) = cache.get(factory).filter(|o| o.started > started).cloned() {
                return Ok(kept);
            }
            let old = cache.get(factory);
            let changes = old
                .map(|o| decide::news::changes(&o.list, &fresh.list))
                .unwrap_or_default();
            let previews = old
                .map(|o| decide::news::previews_up(&o.list, &fresh.list))
                .unwrap_or_default();
            let moved = old
                .map(|o| decide::news::moved(&o.list, &fresh.list))
                .unwrap_or_default();
            let changed = old.is_none_or(|o| {
                o.list != fresh.list
                    || o.left_out != fresh.left_out
                    || o.places_unread != fresh.places_unread
            });
            cache.insert(factory.to_owned(), fresh.clone());
            (changes, previews, moved, changed)
        };
        if changed {
            self.hub.to_factory(
                factory,
                News::TicketsChanged {
                    tickets: fresh.list.clone(),
                    generated_at: fresh.generated.clone(),
                    left_out: fresh.left_out.clone(),
                    places_unread: fresh.places_unread,
                },
            );
        }
        // Industry's sync pass sends no hint of a ticket, only of the list:
        // an open view reads its ticket again on this news. After a ticket
        // hint it is said twice, and the second is needed: the view's freeze
        // is read from this list, which the first read saw before it moved.
        for n in moved {
            self.hub.to_factory(factory, News::TicketChanged { n });
        }
        for (n, from, to) in changes {
            let pressed = self.pressed_lately(factory, n);
            chat::status_change(self, factory, n, &from, &to);
            // Moved without a press here: the millwright may have done it.
            if !pressed {
                let app = Arc::clone(self);
                let (factory, session) = (factory.to_owned(), session.to_owned());
                self.spawn(async move {
                    chat::millwright_round(&app, &factory, &session, n).await;
                });
            }
        }
        for (n, link) in previews {
            chat::preview_up(self, factory, n, &link);
        }
        Ok(fresh)
    }

    /// The tickets, read again when older than `max_age` milliseconds.
    async fn tickets_fresh(
        self: &Arc<Self>,
        factory: &str,
        session: &str,
        max_age: i64,
    ) -> Result<Cache, Down> {
        if self.cache_age(factory).is_some_and(|a| a < max_age) {
            let cache = self.tickets.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = cache.get(factory) {
                return Ok(c.clone());
            }
        }
        self.refresh(factory, session).await
    }

    fn note_press(&self, factory: &str, n: u64) {
        self.pressed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((factory.to_owned(), n), self.now());
    }

    /// Whether a person pressed on `n` in the last minute, so a change now
    /// is theirs.
    fn pressed_lately(&self, factory: &str, n: u64) -> bool {
        self.pressed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&(factory.to_owned(), n))
            .is_some_and(|at| self.now() - at < 60_000)
    }

    // ------------------------------------------------------------- chats

    fn key(login: &str, cid: &str) -> String {
        format!("{login}/{cid}")
    }

    pub(crate) fn turn_lock(&self, login: &str, cid: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut map = self.turn_locks.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(map.entry(Self::key(login, cid)).or_default())
    }

    fn busy(&self, login: &str, cid: &str) -> bool {
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&Self::key(login, cid))
            .is_some_and(|n| *n > 0)
    }

    fn pending_add(&self, login: &str, cid: &str, by: isize) {
        let mut map = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let k = Self::key(login, cid);
        let n = map.entry(k.clone()).or_insert(0);
        *n = n.saturating_add_signed(by);
        if *n == 0 {
            map.remove(&k);
        }
    }

    /// The page's view of one chat. None, and the server logs why, when
    /// its lines cannot be read: never a chat with no open question.
    fn summary(&self, login: &str, c: &Chat) -> Option<Summary> {
        let lines = self.stores.lines(login, &c.cid);
        match lines {
            Ok(l) => Some(c.summary(self.busy(login, &c.cid), open_choice(&l))),
            Err(e) => {
                eprintln!("tehas-obeya: chat {}: {e}", c.cid);
                None
            }
        }
    }

    /// Tells the person's pages that a chat changed. A chat that cannot be
    /// read is not told; the server logs why.
    fn send_chat(&self, login: &str, factory: &str, cid: &str) {
        let chat = self.stores.chat(login, factory, cid);
        match chat {
            Ok(Some(c)) => {
                if let Some(chat) = self.summary(login, &c) {
                    self.hub
                        .to_person(login, factory, News::ChatChanged { chat });
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("tehas-obeya: chat {cid}: {e}"),
        }
    }

    /// What needs the person on `factory`, from the tickets as last read.
    /// None, and the server logs why, when the person's chats or watches
    /// cannot be read: needs are never guessed from part of them, and never
    /// nothing.
    fn needs(&self, login: &str, factory: &str) -> Option<Vec<decide::needs::Need>> {
        let tickets = self.tickets_of(factory);
        let read = || -> Result<_, String> {
            let watched = self.stores.watched(login, factory)?;
            let chats = self.stores.chats(login, factory)?;
            let open = chats
                .iter()
                .map(|c| self.stores.lines(login, &c.cid).map(|l| open_choice(&l)))
                .collect::<Result<Vec<bool>, _>>()?;
            Ok((watched, chats, open))
        };
        let (watched, chats, open) = match read() {
            Ok(r) => r,
            Err(e) => {
                eprintln!("tehas-obeya: needs: {e}");
                return None;
            }
        };
        let facts: Vec<decide::needs::ChatFacts> = chats
            .iter()
            .zip(&open)
            .map(|(c, open)| decide::needs::ChatFacts {
                cid: &c.cid,
                title: c.title.as_deref().unwrap_or("A new chat"),
                open_choice: *open,
                unread: c.unread.is_some(),
                at: c.at,
            })
            .collect();
        Some(decide::needs::needs(login, &tickets, &watched, &facts))
    }

    /// Tells the person's pages what needs them; needs that cannot be read
    /// are not told, so the pages keep the last they heard.
    fn send_needs(&self, login: &str, factory: &str) {
        if let Some(needs) = self.needs(login, factory) {
            self.hub
                .to_person(login, factory, News::NeedsChanged { needs });
        }
    }

    /// A line at the end of one of `login`'s chats: kept, remembered, and
    /// sent to their pages.
    pub(crate) fn append(
        &self,
        login: &str,
        factory: &str,
        cid: &str,
        who: Speaker,
        text: &str,
        data: LineData,
    ) -> Result<Line, String> {
        let (line, _) = self
            .stores
            .append(login, cid, self.now(), who, text, data)?;
        self.kept(login, factory, cid, &line);
        self.send_chat(login, factory, cid);
        Ok(line)
    }

    /// Lines at the end of one of `login`'s chats, and the draft they show,
    /// kept all or none, then remembered and sent to their pages.
    pub(crate) fn append_all(
        &self,
        login: &str,
        factory: &str,
        cid: &str,
        lines: &[(Speaker, &str, LineData)],
        draft: Option<(&Draft, Option<&str>)>,
    ) -> Result<Vec<Line>, String> {
        let kept = self
            .stores
            .append_all(login, cid, self.now(), lines, draft)?;
        for line in &kept {
            self.kept(login, factory, cid, line);
        }
        self.send_chat(login, factory, cid);
        Ok(kept)
    }

    /// A kept line remembered for search and sent to the person's pages.
    fn kept(&self, login: &str, factory: &str, cid: &str, line: &Line) {
        if line.who != Speaker::Status {
            let doc = obeya_port::memory::Doc {
                factory: factory.to_owned(),
                cid: cid.to_owned(),
                seq: line.seq,
                at: line.at,
                who: line.who.as_str().to_owned(),
                text: line.text.clone(),
            };
            if let Err(e) = self.memory.add(login, &doc) {
                eprintln!("tehas-obeya: memory: {e}");
            }
        }
        self.hub.to_person(
            login,
            factory,
            News::LineAdded {
                cid: cid.to_owned(),
                line: Box::new(line.clone()),
            },
        );
    }

    /// A line's data changed: kept and sent.
    pub(crate) fn update_line(&self, login: &str, factory: &str, cid: &str, line: &Line) {
        // A line not kept is not sent, and its failure is said.
        match self.stores.set_line_data(login, cid, line.seq, &line.data) {
            Ok(_) => self.send_line(login, factory, cid, line),
            Err(e) => self.unkept(cid, "a change to a line", Err::<(), _>(e)),
        }
    }

    /// A line as kept now, and its chat, sent to the person's pages.
    fn send_line(&self, login: &str, factory: &str, cid: &str, line: &Line) {
        self.hub.to_person(
            login,
            factory,
            News::LineAdded {
                cid: cid.to_owned(),
                line: Box::new(line.clone()),
            },
        );
        self.send_chat(login, factory, cid);
    }

    /// Runs helper work for a chat in the background: the chat shows it is
    /// busy, and when it is done it is marked unread, and the pages hear.
    fn work<F>(self: &Arc<Self>, login: &str, factory: &str, cid: &str, fut: F)
    where
        F: Future<Output = bool> + Send + 'static,
    {
        self.pending_add(login, cid, 1);
        // Kept in the file too, so a restart that cuts the work short says
        // so in the chat instead of leaving it busy.
        let opened = match self.stores.own(login) {
            Ok(..) => {
                self.unkept(
                    cid,
                    "the mark of a turn started",
                    self.stores.turn_started(login, cid),
                );
                true
            }
            Err(e) => {
                self.unkept(cid, "the mark of a turn started", Err::<(), _>(e));
                false
            }
        };
        self.send_chat(login, factory, cid);
        let app = Arc::clone(self);
        let (login, factory, cid) = (login.to_owned(), factory.to_owned(), cid.to_owned());
        self.spawn(async move {
            let decision = fut.await;
            if opened {
                app.unkept(
                    &cid,
                    "the mark of a turn ended",
                    app.stores.turn_ended(&login, &cid),
                );
            }
            app.pending_add(&login, &cid, -1);
            if !app.busy(&login, &cid) {
                app.unkept(
                    &cid,
                    "the unread mark of a reply",
                    app.stores.set_unread(&login, &cid, Some("a reply")),
                );
                app.hub.to_person(
                    &login,
                    &factory,
                    News::TurnEnded {
                        cid: cid.clone(),
                        decision,
                    },
                );
            }
            app.send_chat(&login, &factory, &cid);
            app.send_needs(&login, &factory);
        });
    }

    /// The person's messages that a search finds in `factory`: by words,
    /// then by meaning, marked related. Only chats that are still there.
    /// None when the store or the search by words cannot be read: never
    /// nothing found. A search by meaning that fails leaves out only the
    /// related hits, since the words were found without it.
    pub fn search_messages(
        &self,
        login: &str,
        factory: &str,
        words: &str,
        limit: usize,
    ) -> Option<Vec<Hit>> {
        // Fail closed, as the comment above promises: a person whose store
        // cannot be opened is None before anything is asked, not an empty
        // list that reads as nothing found. The gate is the point.
        self.stores.own(login).ok()?;
        let mut out: Vec<Hit> = Vec::new();
        let exact = self.memory.search_words(login, words, limit * 2).ok()?;
        let near = self
            .memory
            .search_meaning(login, words, limit * 2)
            .unwrap_or_else(|e| {
                eprintln!("tehas-obeya: memory: {e}");
                Vec::new()
            });
        let mut alive: HashMap<String, bool> = HashMap::new();
        for h in exact.into_iter().chain(near) {
            if h.factory != factory || out.iter().any(|o| o.cid == h.cid && o.seq == h.seq) {
                continue;
            }
            let here = match alive.get(&h.cid) {
                Some(here) => *here,
                None => {
                    let here = self.stores.chat(login, factory, &h.cid).ok()?.is_some();
                    alive.insert(h.cid.clone(), here);
                    here
                }
            };
            if here {
                out.push(h);
            }
        }
        out.truncate(limit);
        Some(out)
    }

    /// Keeps one upstream stream from industry for `factory` and `login`
    /// while the person has a page open, and turns its hints into reads.
    /// Called by `listen` with the reach lock held (`_held`), as its end
    /// takes the same lock: a page that opens as an upstream ends either
    /// finds it still running or starts the next one.
    fn upstream(
        self: &Arc<Self>,
        _held: &HashMap<(String, String), bool>,
        factory: &str,
        login: &str,
    ) {
        let k = (factory.to_owned(), login.to_owned());
        {
            let mut ups = self.upstreams.lock().unwrap_or_else(|e| e.into_inner());
            if !ups.insert(k.clone()) {
                return;
            }
        }
        let app = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                let ended = chat::upstream(&app, &k.0, &k.1).await;
                // All that follows is done in one hold of the reach lock,
                // the one that `listen` takes to subscribe a page and to
                // start its upstream. So a page either listens by now, and
                // is counted below, or comes after it and starts the next.
                let mut map = app.reach.lock().unwrap_or_else(|e| e.into_inner());
                // Somebody may have signed in since the end was decided,
                // and their page found this one still running. The
                // fixture's session is always live, so it shows nothing.
                let signed_out = ended == chat::Ended::SignedOut;
                let live = signed_out && app.fixture.is_none() && app.session_of(&k.1).is_some();
                // Starting again keeps the key and the reach state, which a
                // page may have been told, and tells nobody. After an end
                // with nobody signed in, each start needs a session that
                // did not exist or was not live when the old ones were
                // found to be over: a sign-in, which asks industry first,
                // or a clock set back over the idle limit.
                let idle = ended == chat::Ended::Idle;
                if (idle || live) && app.hub.listening(&k.1) > 0 {
                    continue;
                }
                // The key goes before any page is told, and no page is told
                // "back": nothing has reached industry. An idle end keeps
                // the reach state, as it stands. Any other drops it, so a
                // page opened later is told nothing of it.
                app.upstreams
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&k);
                if !idle {
                    map.remove(&k);
                }
                // With nobody signed in, the pages are told so, once, and
                // their streams end. Somebody can still sign in after the
                // look above. Their new page comes after this hold and is
                // not told. One that listened before it is, and must
                // connect again; its own session was not live at the look,
                // unless the clock has been set back over the idle limit
                // since, or a request of that session's read the clock
                // just before the limit and comes to the sessions after the
                // look: its older time keeps the session, and that page has
                // been told all the same. Nobody has seen a sign-in race
                // this end in unmodified code, and no run shows how often
                // one would.
                // No longer a reader, the pages are woken once, so each
                // ends now, not at its next keep-alive.
                let news = match ended {
                    chat::Ended::SignedOut if !live => Some(News::SessionEnded { error: SIGN_IN }),
                    chat::Ended::NotReader => Some(News::Refused),
                    chat::Ended::SignedOut | chat::Ended::Idle => None,
                };
                if let Some(news) = news {
                    app.hub.to_person(&k.1, &k.0, news);
                }
                break;
            }
        });
    }

    /// Tells `login`'s pages on `factory` that industry's stream went out of
    /// reach, or came back, once on each change and not on every retry. The
    /// pages are told under the lock that `listen` takes, so a page opening
    /// meanwhile hears the change once: in its hello's wake or as it happens.
    /// The state is kept once the stream has been out of reach, so a page
    /// that reconnected and missed the change hears it after its hello; an
    /// empty reason takes only the standing note away, never a passing one.
    fn reach(&self, factory: &str, login: &str, up: bool) {
        let mut map = self.reach.lock().unwrap_or_else(|e| e.into_inner());
        let k = (factory.to_owned(), login.to_owned());
        let away = map.get(&k).copied().unwrap_or(false);
        if away == up {
            map.insert(k, !up);
            // Once on each change, with no person in the line.
            eprintln!(
                "tehas-obeya: live updates for {factory}: {}",
                if up { "back" } else { "out of reach" }
            );
            let error = if up { "" } else { UNREACHABLE };
            self.hub.to_person(login, factory, News::Reach { error });
        }
    }

    /// The person's events from now, and what a page opening now is told of
    /// industry's stream after its hello: nothing if it has never been out
    /// of reach, else whether it is now. The person's upstream for the
    /// factory runs from here on.
    fn listen(
        self: &Arc<Self>,
        factory: &str,
        login: &str,
    ) -> (tokio::sync::broadcast::Receiver<Event>, Option<News>) {
        let map = self.reach.lock().unwrap_or_else(|e| e.into_inner());
        let mine = self.hub.listen_person(login);
        let told = Self::reach_told(&map, factory, login);
        self.upstream(&map, factory, login);
        (mine, told)
    }

    /// What the page is told of industry's stream now, if it has ever been
    /// out of reach.
    fn reach_told(
        map: &HashMap<(String, String), bool>,
        factory: &str,
        login: &str,
    ) -> Option<News> {
        map.get(&(factory.to_owned(), login.to_owned()))
            .map(|&away| News::Reach {
                error: if away { UNREACHABLE } else { "" },
            })
    }

    /// The same, for a page's stream that missed an event.
    fn reach_now(&self, factory: &str, login: &str) -> Option<News> {
        let map = self.reach.lock().unwrap_or_else(|e| e.into_inner());
        Self::reach_told(&map, factory, login)
    }

    fn filing_start(&self, key: &str) -> bool {
        self.filing
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_owned())
    }

    fn filing_end(&self, key: &str) {
        self.filing
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key);
    }

    /// The filing key for `key`, or None when a filing already holds it.
    /// Keep the guard alive for the whole filing: it releases the key
    /// when its holder ends, on every path.
    fn filing_take(self: &Arc<Self>, key: String) -> Option<FilingKey> {
        self.filing_start(&key).then(|| FilingKey {
            app: Arc::clone(self),
            key,
        })
    }

    fn delay(&self) -> Duration {
        self.delay
    }
}

/// The holder of one filing key: it releases the key when it ends, on
/// every path, so a filing that dies with its caller cannot hold it.
struct FilingKey {
    app: Arc<App>,
    key: String,
}

impl Drop for FilingKey {
    fn drop(&mut self) {
        self.app.filing_end(&self.key);
    }
}

/// Whether the helper's last question in a chat is still open.
fn open_choice(lines: &[Line]) -> bool {
    lines
        .iter()
        .rev()
        .find(|l| l.data.choices.is_some())
        .is_some_and(Line::open_question)
}

fn gate(st: Standing) -> Result<Standing, Shut> {
    decide::standing::gate(st.can_read).map(|()| st)
}

/// The API's answer to a person not let into a factory.
fn shut(s: Shut) -> Response<Out> {
    match s {
        Shut::SignIn => sign_in(),
        Shut::NotReader => error(StatusCode::FORBIDDEN, NO_READ),
        Shut::NoObeya => error(StatusCode::NOT_FOUND, NO_OBEYA),
        Shut::Down => error(StatusCode::BAD_GATEWAY, DOWN),
    }
}

fn page_missing(why: &str) -> Response<Out> {
    page_said(StatusCode::NOT_FOUND, why)
}

/// A page of one sentence, framed by no one.
fn page_said(status: StatusCode, why: &str) -> Response<Out> {
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Tehas obeya</title></head>\
         <body><p>{}</p></body></html>",
        crate::html::escape(why)
    );
    let mut r = reply(status, crate::kinds::HTML, html);
    r.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
    );
    r
}

static PACKED: Mutex<Option<HashMap<&'static str, Option<Bytes>>>> = Mutex::new(None);

fn accepts_gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|item| {
            let mut parts = item.split(';');
            let coding = parts.next().unwrap_or("").trim().to_ascii_lowercase();
            let weight = parts
                .find_map(|p| p.trim().strip_prefix("q="))
                .map_or(1.0, |q| q.trim().parse::<f32>().unwrap_or(0.0));
            (coding == "gzip" || coding == "x-gzip") && weight > 0.0
        })
}

/// A page file read live, for the fixture's `--live`: never kept, so a
/// reload always brings what is on disk.
fn live_asset(bytes: Bytes, kind: &'static str) -> Response<Out> {
    let mut r = Response::new(body(bytes));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

fn gzip(bytes: &[u8]) -> Option<Bytes> {
    use std::io::Write as _;
    let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    out.write_all(bytes).ok()?;
    let out = out.finish().ok()?;
    (out.len() < bytes.len()).then(|| Bytes::from(out))
}

fn asset(path: &str, headers: &HeaderMap) -> Response<Out> {
    let Some((a, hashed)) = assets::find(path) else {
        return match assets::new_file(path) {
            Some((bytes, kind)) => live_asset(Bytes::from(bytes), kind),
            None => kit(not_found()),
        };
    };
    if assets::live() {
        return live_asset(Bytes::from(assets::bytes_now(a).into_owned()), a.kind);
    }
    let mut r = Response::new(body(Bytes::from_static(a.bytes)));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(a.kind));
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
    );
    if hashed {
        h.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
        h.insert(header::VARY, HeaderValue::from_static("accept-encoding"));
        if accepts_gzip(headers) {
            let packed = {
                let mut map = PACKED.lock().unwrap_or_else(|e| e.into_inner());
                map.get_or_insert_with(HashMap::new)
                    .entry(a.path)
                    .or_insert_with(|| gzip(a.bytes))
                    .clone()
            };
            if let Some(g) = packed {
                *r.body_mut() = body(g);
                r.headers_mut()
                    .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
            }
        }
    } else {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    r
}
