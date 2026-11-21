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
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::{Fut, Secret};

pub const KEY_HEADER: &str = "x-industry-obeya";
pub const SESSION_HEADER: &str = "x-industry-session";
/// Industry's answer when Obeya's key is missing or wrong.
pub const KEY_REFUSED: &str = "Obeya's key is missing or wrong";
/// Industry's answer on a factory's route when the person's account cannot
/// read the factory's repository.
pub const NOT_READER: &str = "Your account cannot read this factory's repository.";
/// Filing and presses wait on the tracker through industry.
const TIMEOUT: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const ANSWER_MAX: usize = 4 << 20;
/// The longest one event of industry's stream may be.
const EVENT_MAX: usize = 256 << 10;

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Down {
    /// Industry said the session is over.
    SignIn,
    /// Industry could not be reached, or did not answer in time.
    Unreachable,
    /// The person may not read the factory: industry refused a factory's
    /// route with 403 because the tracker hides its repository from them.
    NotReader,
}

/// Industry refused a factory's route because the person may not read the
/// factory.
fn not_reader(path: &str, status: u16, body: &Value) -> bool {
    status == 403 && path.starts_with("/obeya/f/") && body["error"] == NOT_READER
}

/// A hint on industry's stream: something changed, read it again.
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    pub kind: String,
    pub data: Value,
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
}

pub struct HttpIndustry {
    client: Client<HttpConnector, Full<Bytes>>,
    base: String,
    host: HeaderValue,
    key: Secret,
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
        })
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
            let req = self.request(method, path, session, body)?;
            let (status, bytes) = tokio::time::timeout(TIMEOUT, async {
                let res = self
                    .client
                    .request(req)
                    .await
                    .map_err(|_| Down::Unreachable)?;
                let status = res.status().as_u16();
                let bytes = Limited::new(res.into_body(), ANSWER_MAX)
                    .collect()
                    .await
                    .map_err(|_| Down::Unreachable)?
                    .to_bytes();
                Ok::<_, Down>((status, bytes))
            })
            .await
            .map_err(|_| Down::Unreachable)??;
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
    let text = std::str::from_utf8(bytes).ok()?;
    let mut kind = String::from("message");
    let mut data = String::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("event:") {
            kind = v.trim().to_owned();
        } else if let Some(v) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(v.strip_prefix(' ').unwrap_or(v));
        }
    }
    if data.is_empty() && kind == "message" {
        return None;
    }
    let data = serde_json::from_str(&data).unwrap_or(Value::Null);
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
