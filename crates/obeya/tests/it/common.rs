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
use obeya::config::Limits;
use obeya::gateway::{Answer, Call, Failure, Model};
use obeya::industry::{Answer as Reply, Down, Hint, Industry};
use obeya::memory::LocalMemory;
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

/// One call industry was asked.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Seen {
    pub method: Method,
    pub path: String,
    pub session: Option<String>,
    pub body: Option<Value>,
}

/// Industry as the tests set it: an answer per method and path (without
/// the query), and every call kept.
#[derive(Default)]
pub struct FakeIndustry {
    answers: Mutex<HashMap<(String, String), Result<Reply, Down>>>,
    pub seen: Mutex<Vec<Seen>>,
    hints: Mutex<Option<mpsc::Sender<Hint>>>,
}

impl FakeIndustry {
    pub fn set(&self, method: Method, path: &str, status: u16, body: Value) {
        self.answers.lock().unwrap().insert(
            (method.to_string(), path.to_owned()),
            Ok(Reply { status, body }),
        );
    }

    pub fn fail(&self, method: Method, path: &str, d: Down) {
        self.answers
            .lock()
            .unwrap()
            .insert((method.to_string(), path.to_owned()), Err(d));
    }

    pub fn calls(&self, path: &str) -> Vec<Seen> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.path.split('?').next() == Some(path))
            .cloned()
            .collect()
    }

    #[allow(dead_code)]
    pub async fn hint(&self, kind: &str, data: Value) {
        let tx = self.hints.lock().unwrap().clone();
        if let Some(tx) = tx {
            let _ = tx
                .send(Hint {
                    kind: kind.to_owned(),
                    data,
                })
                .await;
        }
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
        Box::pin(async move {
            self.seen.lock().unwrap().push(Seen {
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
        Box::pin(async move {
            let (tx, rx) = mpsc::channel(16);
            *self.hints.lock().unwrap() = Some(tx);
            Ok(rx)
        })
    }
}

/// A model that answers from a queue, and keeps what it was asked.
#[derive(Default)]
pub struct Script {
    answers: Mutex<VecDeque<Answer>>,
    pub asked: Mutex<Vec<Vec<Value>>>,
    pub offered: Mutex<Vec<Vec<String>>>,
}

impl Script {
    pub fn push(&self, a: Answer) {
        self.answers.lock().unwrap().push_back(a);
    }

    pub fn says(&self, text: &str) {
        self.push(says(text));
    }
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
            .map(|(i, (name, args))| Call {
                id: format!("c{i}"),
                name: (*name).to_owned(),
                args: args.clone(),
            })
            .collect(),
        tokens: 10,
        cut: false,
    }
}

impl Model for Script {
    fn ask<'a>(
        &'a self,
        messages: &'a [Value],
        tools: &'a [Value],
    ) -> Fut<'a, Result<Answer, Failure>> {
        Box::pin(async move {
            self.asked.lock().unwrap().push(messages.to_vec());
            self.offered.lock().unwrap().push(
                tools
                    .iter()
                    .filter_map(|t| t["function"]["name"].as_str().map(str::to_owned))
                    .collect(),
            );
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

pub const TICKETS: &str = r#"{"factory": "acme", "managed": true, "generatedAt": "2026-11-18T12:00:00Z", "age": 1, "tickets": [
  {"issue": 418, "title": "Decide what a limit counts", "url": "u", "author": "alice", "state": {"kind": "question", "says": "Waiting on an answer"}, "epic": 415, "isEpic": false, "parts": [], "release": "current", "urgent": true, "pinned": false, "asked": true},
  {"issue": 415, "title": "Rate limits on the ticket API", "url": "u", "author": "bea", "state": {"kind": "queued", "says": "x"}, "epic": null, "isEpic": true, "parts": [418, 419], "release": "current"},
  {"issue": 419, "title": "429 answer with Retry-After", "url": "u", "author": "bea", "state": {"kind": "running", "says": "Being worked on"}, "epic": 415, "isEpic": false, "parts": [], "release": "current"},
  {"issue": 431, "title": "Index ticket titles and bodies", "url": "u", "author": "bea", "state": {"kind": "needs_person", "says": "Stopped, needs a person"}, "epic": null, "isEpic": false, "parts": [], "release": "next"},
  {"issue": 440, "title": "Footer overlaps the chat on phones", "url": "u", "author": "alice", "state": {"kind": "running", "says": "Being worked on"}, "epic": null, "isEpic": false, "parts": [], "release": "backlog"},
  {"issue": 457, "title": "Faster first load of the console", "url": "u", "author": "bea", "state": {"kind": "queued", "says": "Waiting its turn"}, "epic": null, "isEpic": false, "parts": [], "release": "backlog"}
]}"#;

pub fn tickets() -> Value {
    serde_json::from_str(TICKETS).unwrap()
}

impl World {
    pub fn new() -> World {
        let dir = TestDir::new();
        let stores = Arc::new(Stores::open(&dir.path().join("state")).unwrap());
        let industry = Arc::new(FakeIndustry::default());
        let model = Arc::new(Script::default());
        let clock = Arc::new(AtomicI64::new(NOW));
        let c = Arc::clone(&clock);
        let memory = Arc::new(LocalMemory::new(Arc::clone(&stores)));
        let app = App::new(
            site(),
            industry.clone(),
            model.clone(),
            memory,
            stores,
            Some(obeya::Secret::new(KEY)),
        )
        .with_clock(move || c.load(Ordering::SeqCst));
        industry.set(
            Method::POST,
            "/obeya/take",
            200,
            json!({"session": "frame-alice"}),
        );
        industry.set(Method::GET, "/obeya/who", 200, json!({"login": "Alice"}));
        for f in ["acme", "beta"] {
            industry.set(
                Method::GET,
                &format!("/obeya/who?factory={f}"),
                200,
                json!({"login": "alice", "can_read": true, "can_file": true, "visibility": "private", "allowed": true}),
            );
        }
        industry.set(Method::GET, "/obeya/f/acme/tickets", 200, tickets());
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
        self.industry.set(
            Method::POST,
            "/obeya/take",
            200,
            json!({"session": format!("frame-{login}")}),
        );
        self.industry
            .set(Method::GET, "/obeya/who", 200, json!({"login": login}));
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
