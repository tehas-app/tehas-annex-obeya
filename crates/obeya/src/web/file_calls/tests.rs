//! What a file call does once no more places are given. Only the app can
//! close its places, so this is asked here, through the page's own API and
//! over a real store. The integration tests ask for all the rest.

use std::sync::atomic::{AtomicUsize, Ordering};

use hyper::{Method, Request};
use obeya_core::answers::{
    Access, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow, Hint, Me,
    Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Standing, Taken,
    TextAdded, Ticket, Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press, ReleaseKind, ReportAsk,
};
use obeya_core::outcomes::{Down, Fail};
use obeya_port::Fut;
use obeya_port::industry::{Asker, Feed, Industry, On, Stream};
use obeya_port::memory::{self, Doc, Hit, Memory};
use obeya_port::model::{Answer, Failure, Message, Model, ToolSpec};
use obeya_port::store::Store;
use serde_json::json;
use tokio::sync::mpsc;

use super::super::{Fixture, WENT_WRONG};
use super::*;
use crate::config::{Config, Factory, Limits, MemoryKind, Obeya, WorkshopReach};

/// Industry, which lets alice in and is asked nothing else; a stream and a
/// model that are never asked.
struct Never;

macro_rules! never_asked {
    ($($name:ident($($arg:ident: $of:ty),*) -> $out:ty;)*) => {
        $(fn $name<'a>(&'a self, $($arg: $of),*) -> Fut<'a, $out> {
            unreachable!("{} is asked", stringify!($name))
        })*
    };
}

#[allow(unused_variables)] // none of what is never asked is read
impl Industry for Never {
    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        Box::pin(async {
            Ok(Access::Granted(Standing {
                login: "alice".to_owned(),
                can_read: true,
                can_file: true,
                visibility: "private".to_owned(),
                allowed: true,
            }))
        })
    }

    never_asked! {
        take(code: &'a str, verifier: &'a str) -> Result<Taken, Fail>;
        me(session: &'a str) -> Result<Me, Fail>;
        sign_out(session: &'a str) -> Result<SignedOut, Fail>;
        tickets(on: On<'a>) -> Result<Tickets, Fail>;
        releases(on: On<'a>) -> Result<Board, Fail>;
        ticket(on: On<'a>, n: u64) -> Result<Ticket, Fail>;
        console(on: On<'a>, n: u64, offset: Option<u64>) -> Result<Console, Fail>;
        flow(on: On<'a>, n: u64) -> Result<Flow, Fail>;
        may_report(on: On<'a>) -> Result<ReportCan, Fail>;
        skills(on: On<'a>) -> Result<Skills, Fail>;
        hints(on: On<'a>) -> Result<mpsc::Receiver<Hint>, Down>;
        plan(on: On<'a>) -> Result<Answered<Planned>, Fail>;
        apply(on: On<'a>, ask: &'a ApplyAsk) -> Result<Answered<Applied>, Fail>;
        move_unit(on: On<'a>, ask: &'a MoveAsk) -> Result<Answered<Placed>, Fail>;
        prepare(on: On<'a>, kind: ReleaseKind) -> Result<Answered<ReleasePressed>, Fail>;
        release(on: On<'a>, kind: ReleaseKind) -> Result<Answered<ReleasePressed>, Fail>;
        press(on: On<'a>, n: u64, press: &'a Press) -> Result<Answered<View>, Fail>;
        close(on: On<'a>, n: u64, close: &'a Close) -> Result<Closed, Fail>;
        add_point(on: On<'a>, n: u64, point: &'a str) -> Result<TextAdded, Fail>;
        change(on: On<'a>, n: u64, ask: &'a ChangeAsk) -> Result<Changed, Fail>;
        comment(on: On<'a>, n: u64, ask: &'a CommentAsk) -> Result<Comment, Fail>;
        file(on: On<'a>, ask: &'a FileAsk) -> Result<Filed, Fail>;
        report(on: On<'a>, ask: &'a ReportAsk) -> Result<Reported, Fail>;
    }
}

#[allow(unused_variables)]
impl Stream for Never {
    never_asked! { keep(asker: std::sync::Arc<dyn Asker>, factory: &'a str) -> Feed; }
}

#[allow(unused_variables)]
impl Model for Never {
    never_asked! {
        ask(messages: &'a [Message], tools: &'a [ToolSpec]) -> Result<Answer, Failure>;
    }
}

/// Memory that only counts what it hears.
#[derive(Default)]
struct Heard(AtomicUsize);

impl Heard {
    fn hear<T: Default>(&self) -> Result<T, memory::Fail> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(T::default())
    }
}

impl Memory for Heard {
    fn kind(&self) -> memory::Kind {
        memory::Kind::Personal
    }
    fn add(&self, _: &str, _: &Doc) -> Result<(), memory::Fail> {
        self.hear()
    }
    fn search_words(&self, _: &str, _: &str, _: usize) -> Result<Vec<Hit>, memory::Fail> {
        self.hear()
    }
    fn search_meaning(&self, _: &str, _: &str, _: usize) -> Result<Vec<Hit>, memory::Fail> {
        self.hear()
    }
    fn remove(&self, _: &str, _: &str, _: &str) -> Result<(), memory::Fail> {
        self.hear()
    }
    fn clear(&self, _: &str) -> Result<(), memory::Fail> {
        self.hear()
    }
}

/// The hook that makes alice the one person, and counts what a reset does.
#[derive(Default)]
struct Alice(AtomicUsize);

impl Fixture for Alice {
    fn login(&self) -> &str {
        "alice"
    }
    fn experimental(&self) -> bool {
        false
    }
    fn choice_time(&self) -> Duration {
        Duration::ZERO
    }
    fn news_start(self: Arc<Self>) {}
    fn reset_from(&self, _: &[u8], _: i64) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        true
    }
    fn seed(&self, _: &dyn Store, _: &dyn Memory, _: bool, _: i64) -> Result<(), String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// Asks as alice's page, and gives the status and the body's error, if
/// any, or its new chat's id.
async fn ask(app: &Arc<App>, method: Method, path: &str, body: &str) -> (u16, Said) {
    use http_body_util::{BodyExt as _, Full};
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "obeya.example.org")
        .header("origin", "http://obeya.example.org")
        .body(Full::new(bytes::Bytes::from(body.to_owned())))
        .unwrap();
    let r = Arc::clone(app).handle(req).await;
    let status = r.status().as_u16();
    let bytes = r.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

/// What the tests read of an answer.
#[derive(Debug, Default, serde::Deserialize)]
struct Said {
    error: Option<String>,
    chat: Option<Made>,
}

#[derive(Debug, Default, serde::Deserialize)]
struct Made {
    cid: String,
}

#[tokio::test]
async fn closed_places_fail_every_file_call_with_nothing_changed() {
    let dir = std::env::temp_dir().join(format!("obeya-places-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("a folder of its own");
    let config = Config {
        obeya: Obeya {
            listen: "127.0.0.1:8766".parse().unwrap(),
            url: "http://obeya.example.org".to_owned(),
            model: "m".to_owned(),
            pool: "p".to_owned(),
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
        factories: [("acme".to_owned(), Factory { dashboard: None })].into(),
    };
    let stores = obeya_store::SqliteStore::open(&dir, || 100).expect("the store opens");
    let (heard, alice) = (Arc::new(Heard::default()), Arc::new(Alice::default()));
    let app = App::new(
        config,
        Arc::new(Never),
        |_| Arc::new(Never),
        Arc::new(Never),
        heard.clone(),
        Arc::new(stores),
        None,
    );
    let app = Arc::new(app.with_fixture(Arc::clone(&alice), Duration::ZERO));
    let (status, made) = ask(&app, Method::POST, "/api/f/acme/chats", "{}").await;
    assert_eq!(status, 201, "{made:?}");
    let chat = format!("/api/f/acme/chats/{}", made.chat.unwrap().cid);

    app.file_calls.close();
    let calls = [
        (
            Method::POST,
            format!("{chat}/files"),
            json!({"name": "a.txt", "data": "YWJj"}),
        ),
        (
            Method::DELETE,
            chat.clone(),
            json!({"log": false, "answers_ask": false}),
        ),
        (
            Method::POST,
            "/api/history/clear".to_owned(),
            json!({"confirm": "clear"}),
        ),
        (Method::POST, "/fixture/reset".to_owned(), json!({})),
    ];
    let people = dir.join("people");
    let key = obeya_store::key_of("alice");
    for (method, path, body) in calls {
        let what = format!("{method} {path}");
        let (status, said) = ask(&app, method, &path, &body.to_string()).await;
        assert_eq!(
            (status, said.error.as_deref()),
            (500, Some(WENT_WRONG)),
            "{what}"
        );
        assert_eq!(heard.0.load(Ordering::SeqCst), 0, "{what}: unforgotten");
        assert_eq!(alice.0.load(Ordering::SeqCst), 0, "{what}: not reset");
        // Each file call in the store opens its lock file first.
        let lock = people.join(format!("{key}.files-lock"));
        assert!(!lock.exists(), "{what}: no file call began");
        assert!(!people.join(&key).join("files").exists(), "{what}: no file");
        let (status, _) = ask(&app, Method::GET, &chat, "{}").await;
        assert_eq!(status, 200, "{what}: the chat still reads");
    }
    drop(app);
    std::fs::remove_dir_all(&dir).expect("its folder goes");
}
