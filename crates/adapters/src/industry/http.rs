//! Industry over HTTP: the `/annex/obeya/*` routes, industry's annex door
//! for Obeya, on the landing site. Every ask names the landing site's host
//! while it goes to the workshop's address on this machine, names the annex
//! and carries Obeya's key and, for a person, their frame session. Industry
//! holds the person's tracker token and writes as them; Obeya never holds
//! one.
//!
//! The key and the session go in headers marked sensitive, and in no error,
//! log line or URL. This module alone knows the routes, the headers, the
//! time and body limits and the request bodies; `read` reads the answers.
//!
//! Every answer says the API versions industry serves in a header. One
//! that does not fit what this Obeya needs (`needs::NEEDS`), does not read
//! or is not there makes the answer unreadable and the stream out of
//! reach: the room is not available, and nothing is guessed. Each such
//! value is logged once.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::HeaderMap;
use hyper::header::{self, HeaderValue};
use hyper::{Method, Request};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::{HttpConnector, capture_connection};
use hyper_util::rt::TokioExecutor;
use serde_json::json;
use tokio::sync::mpsc;

use super::needs::NEEDS;
use super::read;
use obeya_core::answers::{
    Access, AccountSaid, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow,
    Hint, Me, Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken,
    TextAdded, Ticket, Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Place, Press, PressKind, ReleaseKind,
    ReportAsk,
};
use obeya_core::decide::apis::fits;
use obeya_core::outcomes::{Down, Fail};
use obeya_port::industry::{Industry, On};
use obeya_port::{Fut, Secret};

/// The header that carries Obeya's key, both ways: on every call Obeya
/// makes to industry, and on industry's calls to Obeya's bridge, whose
/// name `main` hands the program with `App::with_door`. It is
/// industry's annex key header, named for no annex.
pub const KEY_HEADER: &str = "x-industry-annex-key";
/// The header an annex names itself with at industry's door, and
/// [`NAME`], what Obeya writes in it.
const NAME_HEADER: &str = "x-industry-annex";
const NAME: &str = "obeya";
/// Where industry serves Obeya's routes: its annex door, and nowhere else.
const DOOR: &str = "/annex/obeya";
pub const SESSION_HEADER: &str = "x-industry-session";
/// The header a call industry's shell relays from the room's view carries
/// the version the view was framed as in.
pub const FRAMED_HEADER: &str = "x-industry-framed";
/// The header of the relay's word on an answer to such a call: `reload`
/// says Obeya does not serve the version the view was framed as.
pub const RELAY_HEADER: &str = "x-industry-relay";
/// The header each answer of industry's annex door says the API versions
/// it serves in, `obeya=2.0,gateway=2.0`.
const APIS_HEADER: &str = "x-industry-apis";
/// Filing and presses wait on the tracker through industry.
const TIMEOUT: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// TCP keepalive on industry's connections: a connection dropped with no
/// word, as by a router between, ends after about KEEPALIVE plus three
/// probes, so industry's stream ends and is asked again rather than staying
/// open with nothing coming.
const KEEPALIVE: Duration = Duration::from_secs(15);
const KEEPALIVE_PROBE: Duration = Duration::from_secs(5);
const ANSWER_MAX: usize = 4 << 20;
/// The longest one event of industry's stream may be.
const EVENT_MAX: usize = 256 << 10;
/// How long a turn waits for the plugin skills before it runs without them.
const SKILLS_TIMEOUT: Duration = Duration::from_secs(10);

pub struct HttpIndustry {
    client: Client<HttpConnector, Full<Bytes>>,
    base: String,
    host: HeaderValue,
    key: Secret,
    timeout: Duration,
    served: Mutex<Served>,
}

/// The last value of [`APIS_HEADER`] heard, none when it was not there,
/// and whether it fit. Before the first answer nothing was heard.
#[derive(Default)]
struct Served {
    heard: Option<Option<Vec<u8>>>,
    fit: bool,
}

/// The path of the factory's route `rest`.
fn at(on: On<'_>, rest: &str) -> String {
    format!("{DOOR}/f/{}/{rest}", on.factory)
}

impl HttpIndustry {
    /// Industry at `base` (`http://10.0.3.1`), as the landing site at origin
    /// `landing`, with Obeya's key.
    pub fn new(base: &str, landing: &str, key: Secret) -> Result<HttpIndustry, String> {
        let host = crate::origin::authority(landing)
            .and_then(|a| HeaderValue::from_str(a).ok())
            .ok_or("the landing site is not an origin")?;
        let mut http = HttpConnector::new();
        http.set_connect_timeout(Some(CONNECT_TIMEOUT));
        http.set_keepalive(Some(KEEPALIVE));
        http.set_keepalive_interval(Some(KEEPALIVE_PROBE));
        http.set_keepalive_retries(Some(3));
        Ok(HttpIndustry {
            client: Client::builder(TokioExecutor::new()).build(http),
            base: base.trim_end_matches('/').to_owned(),
            host,
            key,
            timeout: TIMEOUT,
            served: Mutex::default(),
        })
    }

    /// Whether the APIs an answer's `headers` say industry serves fit what
    /// this Obeya needs. `fits` runs again only when the value changes, and
    /// the first misfit of a value writes one line.
    fn fit(&self, headers: &HeaderMap) -> bool {
        let mut said = headers.get_all(APIS_HEADER).iter();
        let value = match (said.next(), said.next()) {
            (Some(v), None) => Some(v.as_bytes().to_vec()),
            (None, _) => None,
            // Said twice is not one value: it reads as none of them.
            (Some(_), Some(_)) => Some(Vec::new()),
        };
        let mut served = self.served.lock().unwrap_or_else(PoisonError::into_inner);
        if served.heard.as_ref() == Some(&value) {
            return served.fit;
        }
        let misfits = match value.as_deref().map(std::str::from_utf8) {
            None => Err(format!("no {APIS_HEADER} header")),
            Some(Ok(v)) => match read::served_apis(v) {
                None => Err(format!("{APIS_HEADER} {v:?} does not read")),
                Some(apis) => fits(&apis, NEEDS).map_err(|m| {
                    m.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; ")
                }),
            },
            Some(Err(_)) => Err(format!("{APIS_HEADER} is not text")),
        };
        let fit = misfits.is_ok();
        if let Err(why) = misfits {
            let said = value.as_deref().map_or_else(
                || "nothing".to_owned(),
                |v| format!("{:?}", String::from_utf8_lossy(v)),
            );
            let needs = NEEDS
                .iter()
                .map(|(api, v)| format!("{api}={v}"))
                .collect::<Vec<_>>()
                .join(",");
            eprintln!(
                "tehas-obeya: the served API versions are {said}; this Obeya needs {needs}: {why}"
            );
        }
        *served = Served {
            heard: Some(value),
            fit,
        };
        fit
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
        body: Option<String>,
    ) -> Result<Request<Full<Bytes>>, Down> {
        let mut key = HeaderValue::from_str(self.key.text()).map_err(|_| Down::Unreachable)?;
        key.set_sensitive(true);
        let mut req = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.base))
            .header(header::HOST, self.host.clone())
            .header(NAME_HEADER, NAME)
            .header(KEY_HEADER, key);
        if let Some(s) = session {
            let mut s = HeaderValue::from_str(s).map_err(|_| Down::SignIn)?;
            s.set_sensitive(true);
            req = req.header(SESSION_HEADER, s);
        }
        match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Full::new(Bytes::from(b))),
            None => req.body(Full::new(Bytes::new())),
        }
        .map_err(|_| Down::Unreachable)
    }

    /// One ask, and industry's status and bytes, which `read` reads. An
    /// answer whose API versions do not fit is unreadable, whatever its
    /// status, and its body is not read.
    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&str>,
        body: Option<String>,
    ) -> Result<(u16, Bytes), Fail> {
        let mut req = self.request(method, path, session, body)?;
        // Whether a connection was taken for the ask: before that it never
        // went out; after, it may have been taken, whatever follows.
        let line = capture_connection(&mut req);
        let sent = || line.connection_metadata().is_some();
        tokio::time::timeout(self.timeout, async {
            let res = self.client.request(req).await.map_err(|e| {
                if e.is_connect() || !sent() {
                    Down::Unreachable
                } else {
                    Down::Unheard
                }
            })?;
            if !self.fit(res.headers()) {
                return Err(Fail::Unreadable);
            }
            let status = res.status().as_u16();
            let bytes = Limited::new(res.into_body(), ANSWER_MAX)
                .collect()
                .await
                .map_err(|_| Down::Unheard)?
                .to_bytes();
            Ok::<_, Fail>((status, bytes))
        })
        .await
        .map_err(|_| {
            if sent() {
                Down::Unheard
            } else {
                Down::Unreachable
            }
        })?
    }

    async fn get(&self, path: &str, session: &str) -> Result<(u16, Bytes), Fail> {
        self.send(Method::GET, path, Some(session), None).await
    }

    async fn post(&self, path: &str, session: &str, body: String) -> Result<(u16, Bytes), Fail> {
        self.send(Method::POST, path, Some(session), Some(body))
            .await
    }
}

impl Industry for HttpIndustry {
    // ---- the person

    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        Box::pin(async move {
            let body = json!({"code": code, "verifier": verifier}).to_string();
            let (s, b) = self
                .send(Method::POST, &format!("{DOOR}/take"), None, Some(body))
                .await?;
            read::take(s, &b)
        })
    }

    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move {
            let (s, b) = self.get(&format!("{DOOR}/who"), session).await?;
            read::me(s, &b)
        })
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        Box::pin(async move {
            let (s, b) = self
                .post(&format!("{DOOR}/signout"), session, json!({}).to_string())
                .await?;
            read::sign_out(s, &b)
        })
    }

    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        Box::pin(async move {
            let path = format!("{DOOR}/who?factory={}", on.factory);
            let (s, b) = self.get(&path, on.session).await?;
            read::access(s, &b)
        })
    }

    fn access_named<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<(Access, AccountSaid), Fail>> {
        Box::pin(async move {
            let path = format!("{DOOR}/who?factory={}", on.factory);
            let (s, b) = self.get(&path, on.session).await?;
            read::access_named(s, &b)
        })
    }

    // ---- the factory's records, as the person

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move {
            let (s, b) = self.get(&at(on, "tickets"), on.session).await?;
            read::tickets(s, &b)
        })
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move {
            let (s, b) = self.get(&at(on, "releases"), on.session).await?;
            read::releases(s, &b)
        })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>> {
        Box::pin(async move {
            let (s, b) = self
                .get(&at(on, &format!("ticket/{n}")), on.session)
                .await?;
            read::ticket(s, &b)
        })
    }

    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        Box::pin(async move {
            let path = match offset {
                Some(o) => at(on, &format!("ticket/{n}/session?offset={o}")),
                None => at(on, &format!("ticket/{n}/session")),
            };
            let (s, b) = self.get(&path, on.session).await?;
            read::console(s, &b)
        })
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        Box::pin(async move {
            let path = at(on, &format!("ticket/{n}/debug"));
            let (s, b) = self.get(&path, on.session).await?;
            read::flow(s, &b)
        })
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        Box::pin(async move {
            let (s, b) = self.get(&at(on, "report"), on.session).await?;
            read::may_report(s, &b)
        })
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>> {
        Box::pin(async move {
            let path = at(on, "skills");
            let (s, b) = tokio::time::timeout(SKILLS_TIMEOUT, self.get(&path, on.session))
                .await
                .map_err(|_| Down::Unreachable)??;
            read::skills(s, &b)
        })
    }

    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            let path = at(on, "events");
            let req = self.request(Method::GET, &path, Some(on.session), None)?;
            let res = tokio::time::timeout(TIMEOUT, self.client.request(req))
                .await
                .map_err(|_| Down::Unreachable)?
                .map_err(|_| Down::Unreachable)?;
            // The opening answer's API versions, checked as every answer's:
            // a stream from an industry that does not fit is out of reach,
            // and the keeper asks again on its own policy.
            if !self.fit(res.headers()) {
                return Err(Down::Unreachable);
            }
            let status = res.status().as_u16();
            if !read::stream_opened(status) {
                // The body is read only when it says why. One that stalls
                // says nothing: industry is out of reach, as when its head
                // stalls, and no session or standing ends for it.
                let why = if read::stream_says_why(status) {
                    let body = Limited::new(res.into_body(), ANSWER_MAX).collect();
                    tokio::time::timeout(TIMEOUT, body)
                        .await
                        .map_err(|_| Down::Unreachable)?
                        .map(|b| b.to_bytes())
                        .unwrap_or_default()
                } else {
                    Bytes::new()
                };
                return Err(read::stream_refused(status, &why));
            }
            let (tx, rx) = mpsc::channel(64);
            let mut body = res.into_body();
            tokio::spawn(async move {
                let mut buf: Vec<u8> = Vec::new();
                loop {
                    // A receiver let go ends the connection there and
                    // then, whatever industry sends, or if it sends nothing.
                    let frame = tokio::select! {
                        frame = body.frame() => frame,
                        () = tx.closed() => return,
                    };
                    let Some(Ok(frame)) = frame else { break };
                    let Some(data) = frame.data_ref() else {
                        continue;
                    };
                    buf.extend_from_slice(data);
                    while let Some(end) = find_blank(&buf) {
                        let event: Vec<u8> = buf.drain(..end).collect();
                        if let Some(h) = read::hint(&event)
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

    // ---- the releases, as the person

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        Box::pin(async move {
            let path = at(on, "releases/plan");
            let (s, b) = self.post(&path, on.session, json!({}).to_string()).await?;
            read::plan(s, &b)
        })
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        Box::pin(async move {
            let path = at(on, "releases/apply");
            let body = json!({"basis": &ask.basis}).to_string();
            let (s, b) = self.post(&path, on.session, body).await?;
            read::apply(s, &b)
        })
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        Box::pin(async move {
            let path = at(on, "releases/move");
            let to = match &ask.to {
                Place::Slot(s) => json!(s.word()),
                Place::AsCame(v) => json!(v),
            };
            let mut body = json!({"pin": &ask.pin, "to": to});
            if let Some(place) = ask.at {
                body["at"] = json!(place);
            }
            if let Some(basis) = &ask.basis {
                body["basis"] = json!(basis);
            }
            let (s, b) = self.post(&path, on.session, body.to_string()).await?;
            read::move_unit(s, &b)
        })
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            let path = at(on, "releases/prepare");
            let body = json!({"kind": kind.word()}).to_string();
            let (s, b) = self.post(&path, on.session, body).await?;
            read::release_pressed(s, &b)
        })
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            let path = at(on, "releases/release");
            let body = json!({"kind": kind.word()}).to_string();
            let (s, b) = self.post(&path, on.session, body).await?;
            read::release_pressed(s, &b)
        })
    }

    // ---- a ticket, as the person

    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move {
            let path = at(on, &format!("ticket/{n}/act"));
            let body = match press {
                Press::Reply { text } => json!({"kind": PressKind::Reply.word(), "text": text}),
                Press::Answer(a) => json!({"issue": n, "choice": a.choice.word(), "by": a.by}),
                Press::AsCame { act, .. } => json!(act),
            };
            let (s, b) = self.post(&path, on.session, body.to_string()).await?;
            read::press(s, &b)
        })
    }

    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a Close) -> Fut<'a, Result<Closed, Fail>> {
        Box::pin(async move {
            let path = at(on, &format!("ticket/{n}/act"));
            let mut body = json!({"kind": Close::WORD, "reason": close.reason.word()});
            if let Some(m) = close.of {
                body["of"] = json!(m);
            }
            if let Some(note) = &close.note {
                body["note"] = json!(note);
            }
            let (s, b) = self.post(&path, on.session, body.to_string()).await?;
            read::close(s, &b)
        })
    }

    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        Box::pin(async move {
            let path = at(on, &format!("ticket/{n}/text"));
            let body = json!({"append": point}).to_string();
            let (s, b) = self.post(&path, on.session, body).await?;
            read::add_point(s, &b)
        })
    }

    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        Box::pin(async move {
            let path = at(on, &format!("ticket/{n}/change"));
            let body = json!({"title": ask.title, "body": ask.body}).to_string();
            let (s, b) = self.post(&path, on.session, body).await?;
            read::change(s, &b)
        })
    }

    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>> {
        Box::pin(async move {
            let path = at(on, &format!("ticket/{n}/comment"));
            let mut body = json!({"text": ask.text, "answers_ask": ask.answers_ask});
            if let Some(key) = &ask.key {
                // Industry's own field: a repeat with the same key posts
                // nothing more. Absent, the comment presses every time.
                body["key"] = json!(key);
            }
            let (s, b) = self.post(&path, on.session, body.to_string()).await?;
            read::comment(s, &b)
        })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        Box::pin(async move {
            let subs: Vec<_> = ask
                .subs
                .iter()
                .map(|s| json!({"title": s.title, "body": s.body}))
                .collect();
            let body = json!({
                "draft": ask.draft, "kind": ask.kind, "title": ask.title, "body": ask.body,
                "epic": ask.epic, "subs": subs,
            });
            let (s, b) = self
                .post(&at(on, "file"), on.session, body.to_string())
                .await?;
            read::file(s, &b)
        })
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move {
            let body = json!({
                "title": ask.title, "expected": ask.expected, "instead": ask.instead,
                "body": ask.body,
            });
            let (s, b) = self
                .post(&at(on, "report"), on.session, body.to_string())
                .await?;
            read::report(s, &b)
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
