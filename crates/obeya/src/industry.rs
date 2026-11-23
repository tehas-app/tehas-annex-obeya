//! Industry, as Obeya asks it: the `/obeya/*` routes on the landing site.
//! Every call names the landing site's host while it goes to the workshop's
//! address on this machine, carries Obeya's key and, for a person, their
//! frame session. Industry holds the person's tracker token and writes as
//! them; Obeya never holds one.
//!
//! The key and the session go in headers marked sensitive, and in no error,
//! log line or URL.

use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::header::{self, HeaderValue};
use hyper::{Method, Request};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::{HttpConnector, capture_connection};
use hyper_util::rt::TokioExecutor;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::answers::{
    Access, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow, HintKind, Me,
    Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken, TextAdded,
    Ticket, Tickets, Verbatim, View,
};
use crate::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Place, Press, ReleaseKind, ReportAsk,
};
use crate::{Fut, Secret};

pub mod read;

pub use read::{KEY_REFUSED, NOT_READER};

pub const KEY_HEADER: &str = "x-industry-obeya";
pub const SESSION_HEADER: &str = "x-industry-session";
/// Filing and presses wait on the tracker through industry.
const TIMEOUT: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const ANSWER_MAX: usize = 4 << 20;
/// The longest one event of industry's stream may be.
const EVENT_MAX: usize = 256 << 10;
/// The longest title of a debug output filed as an issue (D17), in
/// characters, as industry takes it.
pub const REPORT_TITLE_MAX: usize = 200;
/// What a person says in each of the two answers of a filing, at most, in
/// characters.
pub const REPORT_SAID_MAX: usize = 4000;
/// The most a debug output filed may be, in bytes.
pub const REPORT_OUTPUT_MAX: usize = 2 << 20;

/// What industry answered: its status and its JSON, or `{}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
}

impl Answer {
    /// Industry's own sentence, when it gave one.
    pub fn error(&self) -> Option<&str> {
        self.body["error"].as_str()
    }

    pub fn ok(&self) -> bool {
        self.status == 200 || self.status == 201
    }
}

/// Why a call has no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    /// Industry said the session is over.
    SignIn,
    /// Industry could not be reached, or refused Obeya's own key.
    Unreachable,
    /// The ask went out and no whole answer came: the connection was lost,
    /// or industry did not answer in time. What was asked may have been
    /// done. Everywhere but an answer to a
    /// question (D26) it reads as `Unreachable`.
    Unheard,
    /// The person may not read the factory: industry refused a factory's
    /// route with 403 because the tracker hides its repository from them.
    NotReader,
}

/// Why an ask came to nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    Down(Down),
    /// Industry answered, and said no.
    Refused(Refusal),
    /// Industry said yes in a shape Obeya cannot read: never guessed.
    Unreadable,
}

impl From<Down> for Fail {
    fn from(d: Down) -> Fail {
        Fail::Down(d)
    }
}

impl From<Refusal> for Fail {
    fn from(r: Refusal) -> Fail {
        Fail::Refused(r)
    }
}

/// Industry's no: what kind of no, and its own sentence, if it gave one.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub why: Why,
    pub said: Option<String>,
    /// For `Display` alone.
    status: u16,
    /// The body as it came, for `reads_as` and for the millwright's ask in
    /// a comment's 409.
    body: Verbatim,
}

/// The kinds of no Obeya tells apart. Only `industry::read` maps statuses
/// to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// 400: the ask is not one industry takes.
    Invalid,
    /// 401 on `take`, the one call made with no session: the code was not
    /// taken.
    Denied,
    /// 403, other than a factory the person may not read.
    Forbidden,
    /// 404: no such ticket or route, or Obeya not on for the factory.
    Missing,
    /// 409: it changed, or it waits on something first.
    Conflict,
    /// 413.
    TooLarge,
    /// 500 or above but 504, so the standing a person had stays.
    Failed,
    /// 504: industry did not hear back from the factory in time. What was
    /// asked may have been done, and the ticket shows it on its next look.
    /// The standing a person had stays, as for `Failed`.
    Late,
    /// Any other status that is not 200 or 201.
    Other,
}

impl Refusal {
    /// A refusal as the fixture and the fakes play it. The status for
    /// `Display` follows `why`.
    pub fn new(why: Why, said: Option<&str>) -> Refusal {
        let status = match why {
            Why::Invalid => 400,
            Why::Denied => 401,
            Why::Forbidden => 403,
            Why::Missing => 404,
            Why::Conflict => 409,
            Why::TooLarge => 413,
            Why::Failed => 503,
            Why::Late => 504,
            Why::Other => 418,
        };
        let body = match said {
            Some(s) => json!({ "error": s }),
            None => json!({}),
        };
        Refusal {
            why,
            said: said.map(str::to_owned),
            status,
            body: Verbatim::parse(body.to_string().as_bytes()),
        }
    }

    /// Industry's sentence in Obeya's words, or `otherwise`.
    pub fn sentence_or(&self, otherwise: &str) -> String {
        self.said
            .as_deref()
            .map_or_else(|| otherwise.to_owned(), crate::plain::sentence)
    }

    /// The refusal's body read as `T`. Its one caller is the status line,
    /// which reads a board from any answer whatever its status (owner's
    /// call 6); it goes with that call.
    pub fn reads_as<T: DeserializeOwned>(&self) -> Option<T> {
        self.body.read()
    }
}

/// "answered {status}", as a turn logs a refusal of the plugin skills.
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "answered {}", self.status)
    }
}

/// Who asks, and about which factory: the person's frame session at
/// industry and the factory's name. Every factory call carries both.
#[derive(Clone, Copy, Debug)]
pub struct On<'a> {
    pub session: &'a str,
    pub factory: &'a str,
}

impl On<'_> {
    /// The path of the factory's route `rest`.
    fn at(&self, rest: &str) -> String {
        format!("/obeya/f/{}/{rest}", self.factory)
    }
}

/// An answer of `call` as the decoders read it: its status and its bytes.
fn heard(r: Result<Answer, Down>) -> Result<(u16, Vec<u8>), Down> {
    r.map(|a| (a.status, serde_json::to_vec(&a.body).unwrap_or_default()))
}

/// Industry refused a factory's route because the person may not read the
/// factory.
fn not_reader(path: &str, status: u16, body: &Value) -> bool {
    status == 403 && path.starts_with("/obeya/f/") && body["error"] == NOT_READER
}

/// An event on industry's stream as it came: its kind, and its data as
/// text, which `read::hint_of` reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub kind: String,
    pub data: String,
}

pub trait Industry: Send + Sync {
    /// One call. `session` is the person's frame session, for person routes.
    fn call<'a>(
        &'a self,
        method: Method,
        path: &'a str,
        session: Option<&'a str>,
        body: Option<Value>,
    ) -> Fut<'a, Result<Answer, Down>>;

    /// Industry's stream of hints for one factory, as the person.
    fn events<'a>(
        &'a self,
        session: &'a str,
        factory: &'a str,
    ) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>>;

    // Industry in what Obeya asks of it: one method per ask, each answering
    // Obeya's types or a few named outcomes. Provided over `call` and
    // `events` while the callers move to them (step O4).

    // ---- the person

    /// Trades the landing's one-time code for a frame session.
    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        Box::pin(async move {
            let body = json!({"code": code, "verifier": verifier});
            let (s, b) = heard(
                self.call(Method::POST, "/obeya/take", None, Some(body))
                    .await,
            )?;
            read::take(s, &b)
        })
    }

    /// Who the frame session belongs to.
    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move {
            let (s, b) = heard(
                self.call(Method::GET, "/obeya/who", Some(session), None)
                    .await,
            )?;
            read::me(s, &b)
        })
    }

    /// Ends the frame session at industry.
    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        Box::pin(async move {
            let r = self
                .call(
                    Method::POST,
                    "/obeya/signout",
                    Some(session),
                    Some(json!({})),
                )
                .await;
            let (s, b) = heard(r)?;
            read::sign_out(s, &b)
        })
    }

    /// What the person may do on the factory, or that Obeya is not on for
    /// it, or that the tracker hides it from them.
    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        Box::pin(async move {
            let path = format!("/obeya/who?factory={}", on.factory);
            let (s, b) = heard(self.call(Method::GET, &path, Some(on.session), None).await)?;
            read::access(s, &b)
        })
    }

    // ---- the factory's records, as the person

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move {
            let path = on.at("tickets");
            let (s, b) = heard(self.call(Method::GET, &path, Some(on.session), None).await)?;
            read::tickets(s, &b)
        })
    }

    /// The releases board, its unread answer, or a factory that plans none.
    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move {
            let path = on.at("releases");
            let (s, b) = heard(self.call(Method::GET, &path, Some(on.session), None).await)?;
            read::releases(s, &b)
        })
    }

    /// Ticket `n` as industry answered it (see `Ticket`).
    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>> {
        Box::pin(async move {
            let path = on.at(&format!("ticket/{n}"));
            let (s, b) = heard(self.call(Method::GET, &path, Some(on.session), None).await)?;
            read::ticket(s, &b)
        })
    }

    /// A piece of the console of the work on `n`, from `offset` or the latest.
    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        Box::pin(async move {
            let path = match offset {
                Some(o) => on.at(&format!("ticket/{n}/session?offset={o}")),
                None => on.at(&format!("ticket/{n}/session")),
            };
            let (s, b) = heard(self.call(Method::GET, &path, Some(on.session), None).await)?;
            read::console(s, &b)
        })
    }

    /// Ticket `n`'s flow for the debug output (D17).
    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        Box::pin(async move {
            let path = on.at(&format!("ticket/{n}/debug"));
            let (s, b) = heard(self.call(Method::GET, &path, Some(on.session), None).await)?;
            read::flow(s, &b)
        })
    }

    /// Whether the person may file a debug output, and where (D17).
    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        Box::pin(async move {
            let path = on.at("report");
            let (s, b) = heard(self.call(Method::GET, &path, Some(on.session), None).await)?;
            read::may_report(s, &b)
        })
    }

    /// The plugin skills for Obeya's chat; none from an industry without
    /// the route. A slow answer is `Down::Unreachable`.
    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Option<Skills>, Fail>> {
        Box::pin(async move {
            let path = on.at("skills");
            let r = tokio::time::timeout(
                SKILLS_TIMEOUT,
                self.call(Method::GET, &path, Some(on.session), None),
            )
            .await
            .map_err(|_| Down::Unreachable)?;
            let (s, b) = heard(r)?;
            read::skills(s, &b)
        })
    }

    /// Industry's stream of hints for the factory.
    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<HintKind>, Down>> {
        Box::pin(async move {
            let mut came = self.events(on.session, on.factory).await?;
            let (tx, rx) = mpsc::channel(64);
            tokio::spawn(async move {
                while let Some(h) = came.recv().await {
                    if tx
                        .send(read::hint_of(&h.kind, h.data.as_bytes()))
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
            });
            Ok(rx)
        })
    }

    // ---- the releases, as the person

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        Box::pin(async move {
            let path = on.at("releases/plan");
            let r = self
                .call(Method::POST, &path, Some(on.session), Some(json!({})))
                .await;
            let (s, b) = heard(r)?;
            read::plan(s, &b)
        })
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        Box::pin(async move {
            let path = on.at("releases/apply");
            let body = json!({"basis": ask.basis.as_json()});
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::apply(s, &b)
        })
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        Box::pin(async move {
            let path = on.at("releases/move");
            let to = match &ask.to {
                Place::Slot(s) => json!(s.word()),
                Place::AsCame(v) => v.as_json().clone(),
            };
            let mut body = json!({"pin": ask.pin.as_json(), "to": to});
            if let Some(at) = ask.at {
                body["at"] = json!(at);
            }
            if let Some(basis) = &ask.basis {
                body["basis"] = json!(basis);
            }
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::move_unit(s, &b)
        })
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            let path = on.at("releases/prepare");
            let body = json!({"kind": kind.word()});
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::release_pressed(s, &b)
        })
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            let path = on.at("releases/release");
            let body = json!({"kind": kind.word()});
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::release_pressed(s, &b)
        })
    }

    // ---- a ticket, as the person

    /// A press on ticket `n`; the ticket's view after it.
    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move {
            let path = on.at(&format!("ticket/{n}/act"));
            let body = match press {
                Press::Reply { text } => json!({"kind": "reply", "text": text}),
                Press::Answer(a) => json!({"issue": n, "choice": a.choice.word(), "by": a.by}),
                Press::AsCame { act, .. } => act.as_json().clone(),
            };
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::press(s, &b)
        })
    }

    /// A close of ticket `n` (D15): industry's sentence, if it said one,
    /// and the view after it.
    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a Close) -> Fut<'a, Result<Closed, Fail>> {
        Box::pin(async move {
            let path = on.at(&format!("ticket/{n}/act"));
            let mut body = json!({"kind": "close", "reason": close.reason.word()});
            if let Some(m) = close.of {
                body["of"] = json!(m);
            }
            if let Some(note) = &close.note {
                body["note"] = json!(note);
            }
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::close(s, &b)
        })
    }

    /// A point added to ticket `n`'s text.
    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        Box::pin(async move {
            let path = on.at(&format!("ticket/{n}/text"));
            let body = json!({"append": point});
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::add_point(s, &b)
        })
    }

    /// Ticket `n`'s title and text changed.
    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        Box::pin(async move {
            let path = on.at(&format!("ticket/{n}/change"));
            let body = json!({"title": ask.title, "body": ask.body});
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::change(s, &b)
        })
    }

    /// A comment on ticket `n`, or the millwright's ask it would answer.
    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>> {
        Box::pin(async move {
            let path = on.at(&format!("ticket/{n}/comment"));
            let body = json!({"text": ask.text, "answers_ask": ask.answers_ask});
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::comment(s, &b)
        })
    }

    /// A draft filed as tickets.
    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        Box::pin(async move {
            let path = on.at("file");
            let subs: Vec<_> = ask
                .subs
                .iter()
                .map(|s| json!({"title": s.title, "body": s.body}))
                .collect();
            let body = json!({
                "draft": ask.draft, "kind": ask.kind, "title": ask.title, "body": ask.body,
                "epic": ask.epic, "subs": subs,
            });
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::file(s, &b)
        })
    }

    /// A debug output filed as an issue in industry's repository (D17).
    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move {
            let path = on.at("report");
            let body = json!({
                "title": ask.title, "expected": ask.expected, "instead": ask.instead,
                "body": ask.body,
            });
            let (s, b) = heard(
                self.call(Method::POST, &path, Some(on.session), Some(body))
                    .await,
            )?;
            read::report(s, &b)
        })
    }
}

pub struct HttpIndustry {
    client: Client<HttpConnector, Full<Bytes>>,
    base: String,
    host: HeaderValue,
    key: Secret,
    timeout: Duration,
}

impl HttpIndustry {
    /// Industry at `base` (`http://10.0.3.1`), as the landing site at origin
    /// `landing`, with Obeya's key.
    pub fn new(base: &str, landing: &str, key: Secret) -> Result<HttpIndustry, String> {
        let host = crate::config::authority(landing)
            .and_then(|a| HeaderValue::from_str(a).ok())
            .ok_or("the landing site is not an origin")?;
        let mut http = HttpConnector::new();
        http.set_connect_timeout(Some(CONNECT_TIMEOUT));
        Ok(HttpIndustry {
            client: Client::builder(TokioExecutor::new()).build(http),
            base: base.trim_end_matches('/').to_owned(),
            host,
            key,
            timeout: TIMEOUT,
        })
    }

    /// The same industry, waited on for at most `timeout` an ask.
    pub fn waiting_at_most(self, timeout: Duration) -> HttpIndustry {
        HttpIndustry { timeout, ..self }
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        session: Option<&str>,
        body: Option<Value>,
    ) -> Result<Request<Full<Bytes>>, Down> {
        let mut key = HeaderValue::from_str(self.key.text()).map_err(|_| Down::Unreachable)?;
        key.set_sensitive(true);
        let mut req = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.base))
            .header(header::HOST, self.host.clone())
            .header(KEY_HEADER, key);
        if let Some(s) = session {
            let mut s = HeaderValue::from_str(s).map_err(|_| Down::SignIn)?;
            s.set_sensitive(true);
            req = req.header(SESSION_HEADER, s);
        }
        match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Full::new(Bytes::from(b.to_string()))),
            None => req.body(Full::new(Bytes::new())),
        }
        .map_err(|_| Down::Unreachable)
    }
}

impl Industry for HttpIndustry {
    fn call<'a>(
        &'a self,
        method: Method,
        path: &'a str,
        session: Option<&'a str>,
        body: Option<Value>,
    ) -> Fut<'a, Result<Answer, Down>> {
        Box::pin(async move {
            let mut req = self.request(method, path, session, body)?;
            // Whether a connection was taken for the ask: before that it
            // never went out; after, it may have been taken, whatever
            // follows.
            let line = capture_connection(&mut req);
            let sent = || line.connection_metadata().is_some();
            let (status, bytes) = tokio::time::timeout(self.timeout, async {
                let res = self.client.request(req).await.map_err(|e| {
                    if e.is_connect() || !sent() {
                        Down::Unreachable
                    } else {
                        Down::Unheard
                    }
                })?;
                let status = res.status().as_u16();
                let bytes = Limited::new(res.into_body(), ANSWER_MAX)
                    .collect()
                    .await
                    .map_err(|_| Down::Unheard)?
                    .to_bytes();
                Ok::<_, Down>((status, bytes))
            })
            .await
            .map_err(|_| {
                if sent() {
                    Down::Unheard
                } else {
                    Down::Unreachable
                }
            })??;
            let body: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
            if status == 401 && session.is_some() {
                // Obeya's own key refused is no reason to sign the person
                // out: signing in again would not mend it.
                if body["error"] == KEY_REFUSED {
                    return Err(Down::Unreachable);
                }
                return Err(Down::SignIn);
            }
            if session.is_some() && not_reader(path, status, &body) {
                return Err(Down::NotReader);
            }
            Ok(Answer { status, body })
        })
    }

    fn events<'a>(
        &'a self,
        session: &'a str,
        factory: &'a str,
    ) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            let path = format!("/obeya/f/{factory}/events");
            let req = self.request(Method::GET, &path, Some(session), None)?;
            let res = tokio::time::timeout(TIMEOUT, self.client.request(req))
                .await
                .map_err(|_| Down::Unreachable)?
                .map_err(|_| Down::Unreachable)?;
            match res.status().as_u16() {
                200 => {}
                status @ (401 | 403) => {
                    let bytes = Limited::new(res.into_body(), ANSWER_MAX)
                        .collect()
                        .await
                        .map(|b| b.to_bytes())
                        .unwrap_or_default();
                    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
                    return Err(if status == 403 {
                        if not_reader(&path, status, &body) {
                            Down::NotReader
                        } else {
                            Down::Unreachable
                        }
                    } else if body["error"] == KEY_REFUSED {
                        Down::Unreachable
                    } else {
                        Down::SignIn
                    });
                }
                _ => return Err(Down::Unreachable),
            }
            let (tx, rx) = mpsc::channel(64);
            let mut body = res.into_body();
            tokio::spawn(async move {
                let mut buf: Vec<u8> = Vec::new();
                while let Some(frame) = body.frame().await {
                    let Ok(frame) = frame else { break };
                    let Some(data) = frame.data_ref() else {
                        continue;
                    };
                    buf.extend_from_slice(data);
                    while let Some(end) = find_blank(&buf) {
                        let event: Vec<u8> = buf.drain(..end).collect();
                        if let Some(h) = parse_event(&event)
                            && tx.send(h).await.is_err()
                        {
                            return;
                        }
                    }
                    if buf.len() > EVENT_MAX {
                        break;
                    }
                }
            });
            Ok(rx)
        })
    }
}

/// Where the first event in `buf` ends, past its blank line.
fn find_blank(buf: &[u8]) -> Option<usize> {
    let lf = buf.windows(2).position(|w| w == b"\n\n").map(|i| i + 2);
    let crlf = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4);
    match (lf, crlf) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// One server-sent event as a hint. A comment (`: keep`) is none.
pub fn parse_event(bytes: &[u8]) -> Option<Hint> {
    let (kind, data) = read::event(bytes)?;
    Some(Hint { kind, data })
}

// The routes, each by its name in the spec (section 7).

pub async fn take(i: &dyn Industry, code: &str, verifier: &str) -> Result<Answer, Down> {
    i.call(
        Method::POST,
        "/obeya/take",
        None,
        Some(json!({"code": code, "verifier": verifier})),
    )
    .await
}

pub async fn who(i: &dyn Industry, session: &str, factory: Option<&str>) -> Result<Answer, Down> {
    let path = match factory {
        Some(f) => format!("/obeya/who?factory={f}"),
        None => "/obeya/who".to_owned(),
    };
    i.call(Method::GET, &path, Some(session), None).await
}

pub async fn signout(i: &dyn Industry, session: &str) -> Result<Answer, Down> {
    i.call(
        Method::POST,
        "/obeya/signout",
        Some(session),
        Some(json!({})),
    )
    .await
}

pub async fn get(
    i: &dyn Industry,
    session: &str,
    factory: &str,
    rest: &str,
) -> Result<Answer, Down> {
    let path = format!("/obeya/f/{factory}/{rest}");
    i.call(Method::GET, &path, Some(session), None).await
}

pub async fn post(
    i: &dyn Industry,
    session: &str,
    factory: &str,
    rest: &str,
    body: Value,
) -> Result<Answer, Down> {
    let path = format!("/obeya/f/{factory}/{rest}");
    i.call(Method::POST, &path, Some(session), Some(body)).await
}

/// How long a turn waits for the plugin skills before it runs without them.
const SKILLS_TIMEOUT: Duration = Duration::from_secs(10);

/// The plugin skills granted for Obeya's chat in `factory`, as the person,
/// with nothing of theirs beyond what every call sends. A slow answer is
/// none.
pub async fn skills(i: &dyn Industry, session: &str, factory: &str) -> Result<Answer, Down> {
    tokio::time::timeout(SKILLS_TIMEOUT, get(i, session, factory, "skills"))
        .await
        .map_err(|_| Down::Unreachable)?
}
