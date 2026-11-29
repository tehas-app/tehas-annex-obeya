//! How long a file's upload may take (design F3): a steady upload of a
//! whole file is read past the 30 s that every other body has, a stalled
//! or trickling one is not, and a person who signs out or loses the
//! factory while it is read keeps nothing. The bodies are fed by the test
//! frame by frame on a paused clock, so each limit is met exactly, with
//! no socket and no real wait.

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use base64::Engine as _;
use bytes::Bytes;
use http_body_util::BodyExt as _;
use hyper::body::{Body, Frame};
use hyper::{Method, Request};
use obeya_port::random::{Failed, Random};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::common::{Ask, URL, World, site};

/// The body limit every body but a steady upload's has (web.rs
/// `BODY_LIMIT`), written here as the number the tests count to.
const BODY_LIMIT: Duration = Duration::from_secs(30);

/// The slowest steady upload that is read whole: 512 kbit/s, in bytes a
/// second.
const SLOWEST: usize = 65_536;

/// 2 Mbit/s, in bytes a second.
const TWO_MBIT: usize = 250_000;

/// The size limit of an upload's body (web/api.rs `UPLOAD_MAX`).
const UPLOAD_MAX: usize = (10 << 20) + (4 << 20);

/// The id the upload's file gets in the worlds below, whose secure source
/// gives this byte for a file's 12 random bytes.
const FILE_ID: &str = "5a5a5a5a5a5a5a5a5a5a5a5a";

/// The answers' sentences, as the page shows them.
const TOO_LONG: &str = "That took too long to send.";
const TOO_LARGE: &str = "That is more than one press may send.";

/// The system's secure source, except a file's id, which is pinned so a
/// test can look for the row an upload would have kept.
struct FileIds;

impl Random for FileIds {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Failed> {
        if bytes.len() == 12 {
            bytes.fill(0x5a);
            Ok(())
        } else {
            obeya::random::System.fill(bytes)
        }
    }
}

/// One step of a body the test feeds.
enum Feed {
    Data(Bytes),
}

/// A request body fed by the test, frame by frame; it ends when every
/// sender is dropped.
struct Fed(mpsc::UnboundedReceiver<Feed>);

impl Body for Fed {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.0.poll_recv(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Ready(Some(Feed::Data(b))) => Poll::Ready(Some(Ok(Frame::data(b)))),
        }
    }
}

/// A body that must never be read: polling it fails the test.
struct Untouched;

impl Body for Untouched {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        panic!("the body was read before the request was answered")
    }
}

/// What a request was answered with, and when.
struct Answer {
    status: u16,
    at: Instant,
    text: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or(Value::Null)
    }

    fn error(&self) -> Option<String> {
        self.json()["error"].as_str().map(str::to_owned)
    }
}

/// A request on its way: the sender that feeds its body, when it started,
/// and its answer to come.
struct Asking {
    tx: mpsc::UnboundedSender<Feed>,
    started: Instant,
    answer: JoinHandle<Answer>,
}

impl Asking {
    /// The answer, with its body ended first. A wait that is not answered
    /// fails rather than hangs: on the paused clock, the time limit is
    /// reached as soon as nothing else can happen.
    async fn answered(self) -> Answer {
        drop(self.tx);
        tokio::time::timeout(Duration::from_secs(900), self.answer)
            .await
            .expect("an answer, not a hang")
            .expect("the request's task ended without a panic")
    }
}

/// Starts `method path` as `cookie`'s, from the page, with a body the test
/// feeds.
fn ask(w: &World, method: Method, path: &str, cookie: Option<&str>) -> Asking {
    let (tx, rx) = mpsc::unbounded_channel();
    let req = request(method, path, cookie).body(Fed(rx)).unwrap();
    let app = Arc::clone(&w.app);
    let answer = tokio::spawn(async move {
        let r = app.handle(req).await;
        let status = r.status().as_u16();
        let at = Instant::now();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        Answer {
            status,
            at,
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    });
    Asking {
        tx,
        started: Instant::now(),
        answer,
    }
}

fn request(method: Method, path: &str, cookie: Option<&str>) -> hyper::http::request::Builder {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "obeya.example.org")
        .header("origin", URL)
        .header("content-type", "application/json");
    if let Some(c) = cookie {
        req = req.header("cookie", c);
    }
    req
}

/// Feeds `bytes` in frames of `frame` bytes, one each `every`, the first
/// at once. It stops early once the server has stopped reading.
async fn feed(tx: &mpsc::UnboundedSender<Feed>, bytes: &Bytes, frame: usize, every: Duration) {
    let mut at = 0;
    while at < bytes.len() {
        if at > 0 {
            tokio::time::sleep(every).await;
        }
        let end = (at + frame).min(bytes.len());
        if tx.send(Feed::Data(bytes.slice(at..end))).is_err() {
            return;
        }
        at = end;
    }
}

/// How long one frame of `frame` bytes takes at `rate` bytes a second.
fn every(frame: usize, rate: usize) -> Duration {
    Duration::from_micros(u64::try_from(frame * 1_000_000 / rate).unwrap())
}

/// An upload of a file of `n` bytes, as the page sends it.
fn upload_body(n: usize) -> Bytes {
    let data = base64::engine::general_purpose::STANDARD.encode(vec![7u8; n]);
    Bytes::from(json!({"name": "big.bin", "data": data}).to_string())
}

fn files(cid: &str) -> String {
    format!("/api/f/acme/chats/{cid}/files")
}

/// A world whose files get [`FILE_ID`], over the fake store or the real
/// one, with `site` as its config.
fn world(real: bool, site: obeya::config::Config) -> World {
    let w = if real {
        World::over_real_site(site)
    } else {
        World::with_site(site)
    };
    let app = Arc::into_inner(w.app)
        .expect("the world holds its app alone")
        .with_random(Arc::new(FileIds));
    World {
        app: Arc::new(app),
        ..w
    }
}

async fn new_chat(w: &World, c: &str) -> String {
    let r = w
        .call(Method::POST, "/api/f/acme/chats", Some(json!({})), Some(c))
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    r.body["chat"]["cid"].as_str().unwrap().to_owned()
}

/// A world with alice signed in and a chat of hers: the world, her cookie
/// and the chat.
async fn alice(real: bool) -> (World, String, String) {
    let w = world(real, site());
    let c = w.sign_in("alice").await;
    let cid = new_chat(&w, &c).await;
    (w, c, cid)
}

/// The files kept for chat `cid` under [`FILE_ID`].
fn kept(w: &World, cid: &str) -> usize {
    w.app
        .stores
        .files("alice", cid, &[FILE_ID.to_owned()])
        .unwrap()
        .len()
}

// ------------------------------------------------- test 1: steady uploads

/// A 10 MiB file sent steadily at 2 Mbit/s takes about 56 s, and at
/// 512 kbit/s about 213 s: both are read whole and kept. Before F3 both
/// were answered 408 at 30 s.
#[tokio::test(start_paused = true)]
async fn a_steady_upload_of_ten_mib_is_kept_at_two_mbit_and_at_512_kbit() {
    for (rate, frame) in [(TWO_MBIT, 25_000), (SLOWEST, 8_192)] {
        let (w, c, cid) = alice(false).await;
        let body = upload_body(10 << 20);
        let a = ask(&w, Method::POST, &files(&cid), Some(&c));
        feed(&a.tx, &body, frame, every(frame, rate)).await;
        let started = a.started;
        let got = a.answered().await;
        let took = got.at - started;
        assert_eq!(
            got.status, 201,
            "at {rate} bytes a second, answered after {took:?}: {}",
            got.text
        );
        assert!(took > BODY_LIMIT, "{took:?}");
        let file = &got.json()["file"];
        assert_eq!(file["id"].as_str(), Some(FILE_ID));
        assert_eq!(file["size"].as_u64(), Some(10 << 20));
        assert_eq!(kept(&w, &cid), 1, "the file can be found");
    }
}

// ------------------------------------------- test 2: a trickle (a pin)

/// One byte every 5 s on the upload route: answered 408 at 30 s, not at
/// the upload's cap. It is a pin: so it was before F3.
#[tokio::test(start_paused = true)]
async fn a_trickling_upload_is_answered_408_at_30_s() {
    let (w, c, cid) = alice(false).await;
    let body = upload_body(1000);
    let a = ask(&w, Method::POST, &files(&cid), Some(&c));
    feed(&a.tx, &body, 1, Duration::from_secs(5)).await;
    let started = a.started;
    let got = a.answered().await;
    let took = got.at - started;
    assert_eq!(
        (got.status, got.error().as_deref()),
        (408, Some(TOO_LONG)),
        "{}",
        got.text
    );
    assert!(
        took >= BODY_LIMIT && took < BODY_LIMIT + Duration::from_secs(1),
        "the trickle was let go at {took:?}"
    );
    assert_eq!(kept(&w, &cid), 0);
}

// ---------------------------- test 5: every other body keeps 30 s (pins)

/// A body to `path` fed steadily at `rate` from `frame`-byte frames is
/// answered 408 at 30 s. Its body is longer than 30 s of feeding, so a
/// longer limit would have read more of it.
async fn answered_at_30_s(w: &World, method: Method, path: &str, c: &str, rate: usize, n: usize) {
    let frame = rate / 10;
    let body = Bytes::from(vec![b' '; n]);
    let a = ask(w, method.clone(), path, Some(c));
    feed(&a.tx, &body, frame, every(frame, rate)).await;
    let started = a.started;
    let got = a.answered().await;
    let took = got.at - started;
    assert_eq!(
        (got.status, got.error().as_deref()),
        (408, Some(TOO_LONG)),
        "{method} {path}: {}",
        got.text
    );
    assert!(
        took >= BODY_LIMIT && took < BODY_LIMIT + Duration::from_millis(200),
        "{method} {path}: let go at {took:?}"
    );
}

/// Only the upload route itself, by its method and its whole path, for a
/// chat of the person's own with attachments on, gets more than 30 s.
/// Every other body still gets its 408 at 30 s, as before F3: another
/// route, another path that ends in `files`, another method, an upload
/// with attachments off, and one to a chat that is someone else's or does
/// not exist. A debug output filed as an issue keeps its 30 s too (a
/// known limit of 1.0.0).
#[tokio::test(start_paused = true)]
async fn every_other_body_is_still_answered_408_at_30_s() {
    let (w, c, cid) = alice(false).await;
    // Another route, under its 64 KiB.
    answered_at_30_s(&w, Method::POST, "/api/f/acme/chats", &c, 1_000, 60_000).await;
    // Paths that end in `files` but are not the upload, another method,
    // and the upload's chat named under another factory. Each is read
    // within the upload's 14 MiB, at 2 Mbit/s.
    let long = 20_000_000;
    let others = [
        (Method::POST, format!("/api/f/acme/chats/{cid}/x/files")),
        (Method::POST, "/api/f/acme/files".to_owned()),
        (Method::PUT, files(&cid)),
        (Method::PATCH, files(&cid)),
        (Method::POST, format!("/api/f/beta/chats/{cid}/files")),
    ];
    for (method, path) in others {
        answered_at_30_s(&w, method, &path, &c, TWO_MBIT, long).await;
    }
    // The upload's path with a slash after it: its last word is not
    // `files`, so it is read within 64 KiB, slowly.
    let slash = format!("/api/f/acme/chats/{cid}/files/");
    answered_at_30_s(&w, Method::POST, &slash, &c, 1_000, 60_000).await;
    // A chat that does not exist, and one that is bob's.
    answered_at_30_s(&w, Method::POST, &files("k7m2q9x4a"), &c, TWO_MBIT, long).await;
    let bob = w.sign_in("bob").await;
    let bobs = new_chat(&w, &bob).await;
    let c = w.sign_in("alice").await;
    answered_at_30_s(&w, Method::POST, &files(&bobs), &c, TWO_MBIT, long).await;
    // A debug output filed as an issue: 30 s, as before.
    answered_at_30_s(
        &w,
        Method::POST,
        "/api/f/acme/t/431/report",
        &c,
        100_000,
        4_000_000,
    )
    .await;

    // Attachments off.
    let mut off = site();
    off.obeya.attachments = false;
    let w = world(false, off);
    let c = w.sign_in("alice").await;
    let cid = new_chat(&w, &c).await;
    answered_at_30_s(&w, Method::POST, &files(&cid), &c, TWO_MBIT, long).await;
}

// ------------------- test 6: refused before the body is read (pins)

/// With no session, or no read access, the upload is answered before one
/// byte of its body is read: the body fails the test if it is polled.
#[tokio::test(start_paused = true)]
async fn an_upload_with_no_session_or_no_read_is_answered_unread() {
    let (w, c, cid) = alice(false).await;
    let answer = |cookie: Option<String>| {
        let req = request(Method::POST, &files(&cid), cookie.as_deref())
            .body(Untouched)
            .unwrap();
        Arc::clone(&w.app).handle(req)
    };
    let r = answer(None).await;
    assert_eq!(r.status().as_u16(), 401);
    let r = answer(Some("obeya_session=none-of-these".to_owned())).await;
    assert_eq!(r.status().as_u16(), 401);
    // Industry no longer lets her read the factory.
    w.industry.hidden("acme");
    w.clock.fetch_add(
        obeya::session::WHO_MS + 1,
        std::sync::atomic::Ordering::SeqCst,
    );
    let r = answer(Some(c.clone())).await;
    assert_eq!(r.status().as_u16(), 403);
    // And a factory that has no Obeya here.
    let req = request(
        Method::POST,
        &format!("/api/f/none/chats/{cid}/files"),
        Some(&c),
    )
    .body(Untouched)
    .unwrap();
    let r = Arc::clone(&w.app).handle(req).await;
    assert_eq!(r.status().as_u16(), 404);
}

// ------------------------------ test 9: too large, on both paths (pins)

/// An upload past its size limit is answered as before: on the longer
/// limit's path (her own chat) and on the 30 s path (a chat that is not
/// hers) alike.
#[tokio::test(start_paused = true)]
async fn an_upload_too_large_is_answered_the_same_on_both_paths() {
    let (w, c, cid) = alice(false).await;
    let bob = w.sign_in("bob").await;
    let bobs = new_chat(&w, &bob).await;
    let c2 = w.sign_in("alice").await;
    let mut said = Vec::new();
    for (cookie, chat) in [(&c, &cid), (&c2, &bobs)] {
        let body = Bytes::from(vec![b' '; UPLOAD_MAX + 1]);
        let a = ask(&w, Method::POST, &files(chat), Some(cookie));
        feed(&a.tx, &body, 1 << 20, Duration::from_millis(100)).await;
        let got = a.answered().await;
        said.push((got.status, got.error()));
    }
    let large = (413, Some(TOO_LARGE.to_owned()));
    assert_eq!(said, vec![large.clone(), large]);
    assert_eq!(kept(&w, &cid), 0);
}

// ------- condition 1: a quicker upload is not checked again (pins)

/// An upload read within 30 s behaves as before F3: who sent it and their
/// standing are not asked again after the read. So a sign-out, or a
/// standing that industry would now refuse, while it is read does not
/// stop it being kept.
#[tokio::test(start_paused = true)]
async fn a_quick_upload_is_not_checked_again_after_its_read() {
    // About 20 s at 512 kbit/s.
    let body = upload_body(960_000);
    let frame = 8_192;
    let half = body.len() / 2;

    // Signed out halfway.
    let (w, c, cid) = alice(false).await;
    let a = ask(&w, Method::POST, &files(&cid), Some(&c));
    feed(&a.tx, &body.slice(..half), frame, every(frame, SLOWEST)).await;
    let out = w
        .call(Method::POST, "/api/signout", Some(json!({})), Some(&c))
        .await;
    assert_eq!(out.status, 200, "{}", out.text);
    tokio::time::sleep(every(frame, SLOWEST)).await;
    feed(&a.tx, &body.slice(half..), frame, every(frame, SLOWEST)).await;
    let started = a.started;
    let got = a.answered().await;
    assert!(got.at - started < BODY_LIMIT, "{:?}", got.at - started);
    assert_eq!(got.status, 201, "{}", got.text);
    assert_eq!(kept(&w, &cid), 1);

    // Industry would refuse her the factory now, after its minute.
    let (w, c, cid) = alice(false).await;
    let a = ask(&w, Method::POST, &files(&cid), Some(&c));
    feed(&a.tx, &body.slice(..half), frame, every(frame, SLOWEST)).await;
    w.industry.hidden("acme");
    w.clock.fetch_add(
        obeya::session::WHO_MS + 1,
        std::sync::atomic::Ordering::SeqCst,
    );
    let asked = w.industry.calls(&Ask::Access).len();
    tokio::time::sleep(every(frame, SLOWEST)).await;
    feed(&a.tx, &body.slice(half..), frame, every(frame, SLOWEST)).await;
    let got = a.answered().await;
    assert_eq!(got.status, 201, "{}", got.text);
    assert_eq!(kept(&w, &cid), 1);
    assert_eq!(
        w.industry.calls(&Ask::Access).len(),
        asked,
        "standing was not asked again"
    );
}
