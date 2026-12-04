//! The calls that change a person's files run off the runtime's threads:
//! nothing else waits for them, and one that has started ends whether or
//! not its caller stays. The fake store holds each call at a gate, so no
//! test sleeps to force an order, and each wait has a limit.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::task::Poll;
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use hyper::Method;
use obeya::fixture::World as Sample;
use serde_json::json;

use crate::common::{Ask, Got, World};
use crate::gate::{Gate, LIMIT, until};

/// Repeats this module's tests, when asked to.
#[test]
fn repeated() {
    crate::gate::repeat::repeat(&["off_workers::"]);
}

const F: &str = "/api/f/acme";

/// Each call that changes a person's files.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Call {
    Upload,
    Remove,
    Clear,
}

const CALLS: [Call; 3] = [Call::Upload, Call::Remove, Call::Clear];

impl Call {
    async fn ask(self, w: &World, cookie: &str, cid: &str) -> Got {
        match self {
            Call::Upload => {
                w.call(
                    Method::POST,
                    &format!("{F}/chats/{cid}/files"),
                    Some(json!({"name": "a.txt", "data": "YWJj"})),
                    Some(cookie),
                )
                .await
            }
            Call::Remove => w.remove_chat(cookie, cid, false).await,
            Call::Clear => w.clear_history(cookie).await,
        }
    }

    /// The status of one that was done.
    fn done(self) -> u16 {
        match self {
            Call::Upload => 201,
            Call::Remove | Call::Clear => 200,
        }
    }
}

/// alice, signed in, with one chat: the world, her cookie and the chat.
async fn alice() -> (Arc<World>, String, String) {
    let w = World::new();
    let cookie = w.sign_in("alice").await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&cookie),
        )
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    (Arc::new(w), cookie, cid)
}

/// `call`, asked in a task of its own.
fn asked(
    call: Call,
    w: &Arc<World>,
    cookie: &str,
    cid: &str,
) -> tokio::task::JoinHandle<(u16, String)> {
    let (w, cookie, cid) = (Arc::clone(w), cookie.to_owned(), cid.to_owned());
    tokio::spawn(async move {
        let r = call.ask(&w, &cookie, &cid).await;
        (r.status, r.text)
    })
}

async fn answered(asked: tokio::task::JoinHandle<(u16, String)>) -> (u16, String) {
    let said = tokio::time::timeout(LIMIT, asked).await;
    said.expect("it is answered").expect("it does not panic")
}

/// Every thread that a task of this runtime can run on: its one worker, and
/// the test's own.
async fn one_workers_threads() -> Vec<ThreadId> {
    let worker = tokio::spawn(async { std::thread::current().id() });
    vec![worker.await.unwrap(), std::thread::current().id()]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn another_request_is_answered_while_a_file_call_is_held() {
    for call in CALLS {
        let (w, cookie, cid) = alice().await;
        let mut gate = Gate::new(&w, one_workers_threads().await);
        let held = asked(call, &w, &cookie, &cid);
        gate.comes_off_the_runtime(&format!("{call:?}")).await;
        let (w2, cookie2) = (Arc::clone(&w), cookie.clone());
        let me = tokio::spawn(async move {
            w2.call(Method::GET, "/api/me", None, Some(&cookie2))
                .await
                .status
        });
        let me = tokio::time::timeout(LIMIT, me).await;
        assert_eq!(me.expect("another is answered").unwrap(), 200, "{call:?}");
        assert!(!held.is_finished(), "{call:?}: it is still held");
        gate.open();
        let (status, text) = answered(held).await;
        assert_eq!(status, call.done(), "{call:?}: {text}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_removal_whose_caller_goes_away_still_ends_and_tells_the_pages_once() {
    for call in [Call::Remove, Call::Clear] {
        let (w, cookie, cid) = alice().await;
        let gate = Gate::new(&w, one_workers_threads().await);
        ends_without_its_caller(call, &w, &cookie, &cid, gate).await;
    }
}

/// The same, gone while memory forgets: the store's part still follows.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_removal_whose_caller_goes_away_as_memory_forgets_still_removes() {
    for call in [Call::Remove, Call::Clear] {
        let (w, cookie, cid) = alice().await;
        let gate = Gate::at(&w.memory.at_forget, one_workers_threads().await);
        ends_without_its_caller(call, &w, &cookie, &cid, gate).await;
    }
}

async fn ends_without_its_caller(
    call: Call,
    w: &Arc<World>,
    cookie: &str,
    cid: &str,
    mut gate: Gate,
) {
    let mut live = crate::web::stream(w, cookie).await;
    let held = asked(call, w, cookie, cid);
    gate.comes_off_the_runtime(&format!("{call:?}")).await;
    held.abort();
    assert!(
        held.await.unwrap_err().is_cancelled(),
        "{call:?}: the caller has gone"
    );
    let mut settled = Box::pin(w.app.settled());
    assert!(
        polled(&mut settled).await.is_none(),
        "{call:?}: a stop still waits for it"
    );
    drop(settled);
    gate.open();
    let settled = tokio::time::timeout(LIMIT, w.app.settled()).await;
    assert!(settled.is_ok(), "{call:?}: it ends");
    let r = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(cookie))
        .await;
    assert_eq!(r.status, 404, "{call:?}: the chat is gone: {}", r.text);
    let (said, _) = crate::web::heard(&mut live).await;
    let gone = said
        .iter()
        .filter(|e| e.event == "gone" && e.data["cid"] == cid);
    assert_eq!(gone.count(), 1, "{call:?}: the pages are told once");
}

// The places: how many file calls use a thread, and how the rest wait.

/// How many file calls use a blocking thread at once.
const PLACES: usize = 64;

/// How long a file call waits for its place, as the app has it.
const PLACE_WAIT: Duration = Duration::from_secs(5);

const WENT_WRONG: &str = "Something went wrong on Obeya's side. Try again soon.";
const CHAT_FORGOTTEN: &str =
    "This chat is gone from search, but it could not be removed. Try again soon.";

/// Polls `f` once, and says what it answered, if it did. On a runtime with
/// one thread, a request that is pending after this has gone as far as it
/// can without something else.
async fn polled<T>(f: &mut Pin<Box<impl Future<Output = T>>>) -> Option<T> {
    std::future::poll_fn(|cx| match f.as_mut().poll(cx) {
        Poll::Ready(v) => Poll::Ready(Some(v)),
        Poll::Pending => Poll::Ready(None),
    })
    .await
}

/// Every place, each taken by a call that a gate holds.
struct Full {
    gate: Gate,
    held: Vec<tokio::task::JoinHandle<(u16, String)>>,
}

impl Full {
    /// 64 of `call` at once. Each one comes to the gate, so each has a place.
    async fn of(call: Call, w: &Arc<World>, cookie: &str, cid: &str, mut gate: Gate) -> Full {
        let held = (0..PLACES).map(|_| asked(call, w, cookie, cid)).collect();
        for _ in 0..PLACES {
            gate.comes_off_the_runtime("one of 64").await;
        }
        Full { gate, held }
    }

    /// Lets them all end. The statuses that they answer.
    async fn end(&mut self) -> Vec<u16> {
        self.gate.open();
        let mut said = Vec::new();
        for one in self.held.drain(..) {
            said.push(answered(one).await.0);
        }
        said
    }
}

/// Every place is free: 64 new calls have one each at the same time. No
/// other call comes, so none that still waited has been given a place: the
/// places are given in the order asked.
async fn every_place_is_free(w: &Arc<World>, cookie: &str) {
    let path = format!("{F}/chats");
    let r = w
        .call(Method::POST, &path, Some(json!({})), Some(cookie))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let gate = Gate::new(w, vec![std::thread::current().id()]);
    let mut full = Full::of(Call::Upload, w, cookie, &cid, gate).await;
    assert_eq!(full.end().await, [Call::Upload.done(); PLACES]);
    assert!(full.gate.nothing_came(), "no other call came");
}

/// `ask` waits 5 s for a place, gets none, and is refused. The clock is
/// moved by hand. A call that had a place would be held at the gate, and so
/// would not be answered.
async fn gets_no_place(what: &str, ask: impl Future<Output = Got>) {
    tokio::time::pause();
    let mut waits = Box::pin(ask);
    assert!(polled(&mut waits).await.is_none(), "{what}: it waits");
    tokio::time::advance(PLACE_WAIT - Duration::from_millis(10)).await;
    assert!(polled(&mut waits).await.is_none(), "{what}: it waits on");
    tokio::time::advance(Duration::from_millis(20)).await;
    let r = polled(&mut waits).await;
    tokio::time::resume();
    let r = r.unwrap_or_else(|| panic!("{what}: its wait is over after 5 s"));
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (500, Some(WENT_WRONG)),
        "{what}"
    );
}

/// Whether alice's chat still reads.
async fn still_there(w: &World, cookie: &str, cid: &str) -> bool {
    let path = format!("{F}/chats/{cid}");
    let r = w.call(Method::GET, &path, None, Some(cookie)).await;
    r.status == 200
}

#[tokio::test]
async fn sixty_four_file_calls_at_once_leave_the_other_blocking_threads_free() {
    let (w, cookie, cid) = alice().await;
    let gate = Gate::new(&w, vec![std::thread::current().id()]);
    let mut full = Full::of(Call::Upload, &w, &cookie, &cid, gate).await;
    let other = tokio::task::spawn_blocking(|| "ran");
    let other = tokio::time::timeout(LIMIT, other).await;
    assert_eq!(other.expect("a thread is free").unwrap(), "ran");

    // The 65th waits with no thread, for 5 s, and then fails.
    let heard = w.memory.heard.load(Ordering::SeqCst);
    for call in CALLS {
        gets_no_place(&format!("{call:?}"), call.ask(&w, &cookie, &cid)).await;
        assert!(
            full.gate.nothing_came(),
            "{call:?}: the store was not called"
        );
        assert!(still_there(&w, &cookie, &cid).await, "{call:?}");
    }
    let heard_since = w.memory.heard.load(Ordering::SeqCst) - heard;
    assert_eq!(heard_since, 0, "memory has forgotten nothing");

    assert_eq!(full.end().await, [Call::Upload.done(); PLACES]);
    every_place_is_free(&w, &cookie).await;
}

/// All 64 callers go away, and not one place is free until the calls end.
#[tokio::test]
async fn a_place_is_kept_until_the_call_ends_even_when_its_caller_goes_away() {
    for call in CALLS {
        let (w, cookie, cid) = alice().await;
        let gate = Gate::new(&w, vec![std::thread::current().id()]);
        let mut full = Full::of(call, &w, &cookie, &cid, gate).await;
        for caller in full.held.drain(..) {
            caller.abort();
            assert!(caller.await.unwrap_err().is_cancelled(), "{call:?}");
        }
        let what = format!("{call:?}: every place is taken");
        gets_no_place(&what, Call::Upload.ask(&w, &cookie, &cid)).await;
        assert!(full.gate.nothing_came(), "{what}");
        full.gate.open();
        // A clearing still at work would take the chat that the next step
        // makes. The stop counts a removal and a clearing, not an upload,
        // and an upload takes no chat.
        let settled = tokio::time::timeout(LIMIT, w.app.settled()).await;
        assert!(settled.is_ok(), "{call:?}: the calls end");
        every_place_is_free(&w, &cookie).await;
    }
}

#[tokio::test]
async fn a_panic_in_a_file_call_is_the_stores_failure_and_frees_its_place() {
    for call in CALLS {
        let (w, cookie, cid) = alice().await;
        *w.store.at_files.lock().unwrap() = Some(Arc::new(|| panic!("in a file call")));
        let r = call.ask(&w, &cookie, &cid).await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (500, Some(WENT_WRONG))
        );
        every_place_is_free(&w, &cookie).await;
        *w.store.at_files.lock().unwrap() = None;
        let r = call.ask(&w, &cookie, &cid).await;
        assert_eq!(r.status, call.done(), "{call:?}: the next: {}", r.text);
    }
}

/// The fixture's reset clears two people's stores. Both calls are off the
/// runtime's threads and under a place, and nothing is reset without one.
#[tokio::test]
async fn the_fixtures_reset_takes_a_place_and_runs_off_the_runtime() {
    let w = World::new();
    let app = Arc::into_inner(w.app).expect("nothing else holds the app");
    let app = app.with_fixture(Arc::new(Sample::new()), Duration::ZERO);
    let w = Arc::new(World {
        app: Arc::new(app),
        ..w
    });
    let mut gate = Gate::new(&w, vec![std::thread::current().id()]);
    let reset = || {
        let w = Arc::clone(&w);
        tokio::spawn(async move {
            let r = w.call(Method::POST, "/fixture/reset", None, None).await;
            (r.status, r.text)
        })
    };
    let one = reset();
    gate.comes_off_the_runtime("the person's clearing").await;
    gate.open();
    let (status, text) = answered(one).await;
    assert_eq!(status, 200, "{text}");
    gate.comes_off_the_runtime("the other person's clearing")
        .await;
    assert!(gate.nothing_came(), "there are two clearings");

    // 64 resets take every place, so each reset takes one.
    let mut gate = Gate::new(&w, vec![std::thread::current().id()]);
    let held: Vec<_> = (0..PLACES).map(|_| reset()).collect();
    for _ in 0..PLACES {
        gate.comes_off_the_runtime("one of 64 resets").await;
    }
    let ask = w.call(Method::POST, "/fixture/reset", None, None);
    gets_no_place("a 65th reset", ask).await;
    assert!(gate.nothing_came(), "nothing is cleared without a place");
    gate.open();
    for one in held {
        let (status, text) = answered(one).await;
        assert_eq!(status, 200, "{text}");
    }
}

/// alice's files lock in the real store, held by the test: what an upload,
/// a removal or a clearing waits for.
fn alices_files_lock(w: &World) -> std::fs::File {
    let name = format!("{}.files-lock", obeya_store::key_of("alice"));
    let path = w.dir.path().join("state/people").join(name);
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("the lock file opens");
    lock.try_lock().expect("the files lock is free");
    lock
}

/// A world over the real store, with alice signed in and one chat of hers.
async fn alice_over_the_real_store() -> (Arc<World>, String, String) {
    let w = World::over_real_store();
    let cookie = w.sign_in("alice").await;
    let path = format!("{F}/chats");
    let r = w
        .call(Method::POST, &path, Some(json!({})), Some(&cookie))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    (Arc::new(w), cookie, cid)
}

/// A call waits for its place, and then, with it, for the files lock. Each
/// has a limit of its own, so the two can add up to about 10 s. The wait
/// for the place is on tokio's clock, moved by hand to just before its end,
/// and stopped there until the call has its place. tokio never moves it
/// while blocking work runs. The wait for the lock is on the real clock, and
/// takes all its 5 s. Every place is held by another person's clearings, as
/// memory forgets, so they never ask for this person's lock.
#[tokio::test]
async fn the_wait_for_a_place_and_the_wait_for_the_files_lock_add_up() {
    let (w, cookie, cid) = alice_over_the_real_store().await;
    let bob = w.sign_in("bob").await;
    let held = alices_files_lock(&w);
    let gate = Gate::at(&w.memory.at_forget, vec![std::thread::current().id()]);
    let mut full = Full::of(Call::Clear, &w, &bob, "", gate).await;
    let heard = w.memory.heard.load(Ordering::SeqCst);

    tokio::time::pause();
    let mut waits = Box::pin(w.remove_chat(&cookie, &cid, false));
    assert!(polled(&mut waits).await.is_none(), "it waits for a place");
    tokio::time::advance(PLACE_WAIT - Duration::from_millis(10)).await;
    assert!(polled(&mut waits).await.is_none(), "it still waits");
    assert_eq!(w.memory.heard.load(Ordering::SeqCst), heard, "unforgotten");
    assert!(full.gate.nothing_came(), "memory was not asked to forget");

    let from = Instant::now();
    full.gate.open();
    // Each clearing forgets again once the store has cleared (#272), so
    // the gate hears the 64 clearings' second forgetting and the removal,
    // which has its place once the gate has heard them all.
    let all_came = async {
        for _ in 0..=PLACES {
            full.gate
                .comes_off_the_runtime("a clearing's second, or the removal")
                .await;
        }
    };
    tokio::select! {
        r = &mut waits => panic!("it did not wait for the lock: {}", r.text),
        () = all_came => {}
    }
    tokio::time::resume();
    let r = tokio::time::timeout(LIMIT, waits).await;
    let r = r.expect("the second wait has a limit too");
    let took = from.elapsed();
    assert!(took >= Duration::from_secs(5), "the second took {took:?}");
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (500, Some(CHAT_FORGOTTEN))
    );
    assert!(still_there(&w, &cookie, &cid).await, "the chat stands");
    drop(held);
    let r = w.remove_chat(&cookie, &cid, false).await;
    assert_eq!(r.status, 200, "a retry finishes: {}", r.text);
}

/// A removal that passed the page's first check, and then found its chat
/// already removed and the files lock held, answers as a Busy one does. A
/// retry says that the chat is not there.
#[tokio::test]
async fn a_busy_removal_of_a_chat_that_has_gone_says_so_on_a_retry() {
    use obeya_port::store::Shared as _;
    let (w, cookie, cid) = alice_over_the_real_store().await;
    let mut gate = Gate::at(&w.memory.at_forget, vec![std::thread::current().id()]);
    let busy = asked(Call::Remove, &w, &cookie, &cid);
    gate.comes_off_the_runtime("the removal").await;
    let gone = w.real().remove_chat("alice", "acme", &cid);
    assert!(gone.is_ok_and(|r| r.done), "another removal is done");
    let held = alices_files_lock(&w);
    gate.open();
    let (status, text) = answered(busy).await;
    assert_eq!(status, 500, "{text}");
    assert!(text.contains(CHAT_FORGOTTEN), "{text}");
    drop(held);
    let r = w.remove_chat(&cookie, &cid, false).await;
    let said = r.body["error"].as_str();
    assert_eq!((r.status, said), (404, Some("This chat is not here.")));
}

/// An upload while the person's files lock is held, as by another upload
/// whose sync is slow: after its 5 s wait it answers the store's failure,
/// and no file is kept. Once the lock is free, the next one is kept.
#[tokio::test]
async fn an_upload_that_cannot_have_the_files_lock_keeps_no_file() {
    let (w, cookie, cid) = alice_over_the_real_store().await;
    let files = w.dir.path().join("state/people");
    let files = files.join(obeya_store::key_of("alice")).join("files");
    let on_disk = || std::fs::read_dir(&files).map_or(0, Iterator::count);
    let held = alices_files_lock(&w);
    let from = Instant::now();
    let r = tokio::time::timeout(LIMIT, Call::Upload.ask(&w, &cookie, &cid)).await;
    let r = r.expect("the wait for the files lock has a limit");
    let took = from.elapsed();
    assert!(took >= Duration::from_secs(5), "it waited {took:?}");
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (500, Some(WENT_WRONG))
    );
    assert_eq!(on_disk(), 0, "no file is kept");
    drop(held);
    let r = Call::Upload.ask(&w, &cookie, &cid).await;
    assert_eq!(r.status, Call::Upload.done(), "the next: {}", r.text);
    assert_eq!(on_disk(), 1, "its file is kept");
}

// A stop, for a call that waits when it begins.

/// Asks over a real connection to remove the chat `cid`, with an entry in
/// its logbook when `log`.
async fn ask_to_remove(
    at: std::net::SocketAddr,
    cookie: &str,
    cid: &str,
    log: bool,
) -> tokio::net::TcpStream {
    use tokio::io::AsyncWriteExt as _;
    let body = json!({"log": log, "answers_ask": false}).to_string();
    let asked = format!(
        "DELETE {F}/chats/{cid} HTTP/1.1\r\nhost: obeya.example.org\r\n\
         origin: http://obeya.example.org\r\ncookie: {cookie}\r\n\
         content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut conn = tokio::net::TcpStream::connect(at).await.unwrap();
    conn.write_all(asked.as_bytes()).await.unwrap();
    conn
}

/// The logbook entry is posted just before the wait for a place, with
/// nothing to wait for between them. On a runtime with one thread, a test
/// that sees the entry knows that the call waits for its place.
#[tokio::test]
async fn a_call_still_waiting_for_a_place_when_the_stop_ends_never_starts() {
    let (w, cookie, other) = alice().await;
    let path = format!("{F}/t/431");
    let r = w.call(Method::GET, &path, None, Some(&cookie)).await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let comment = json!({"url": "https://t/431#c"});
    w.industry.set(Ask::Comment(431), comment);
    let gate = Gate::new(&w, vec![std::thread::current().id()]);
    let mut full = Full::of(Call::Upload, &w, &cookie, &other, gate).await;
    let heard = w.memory.heard.load(Ordering::SeqCst);

    let (stop, serving, at) = w.serving(Duration::from_millis(100)).await;
    let _conn = ask_to_remove(at, &cookie, &cid, true).await;
    let posted = || w.industry.calls(&Ask::Comment(431)).len() == 1;
    until("the entry is posted", posted).await;
    stop.send(()).unwrap();
    let served = tokio::time::timeout(LIMIT, serving).await;
    served.expect("the serve returns").unwrap();

    assert_eq!(full.end().await, [Call::Upload.done(); PLACES]);
    let settled = tokio::time::timeout(LIMIT, w.app.settled()).await;
    assert!(settled.is_ok(), "nothing is left running");
    assert!(full.gate.nothing_came(), "the store was never called");
    every_place_is_free(&w, &cookie).await;
    assert_eq!(w.memory.heard.load(Ordering::SeqCst), heard, "unforgotten");
    assert!(still_there(&w, &cookie, &cid).await, "the chat stands");
}

/// A call that has its place has started, and the stop doesn't end its wait
/// for the files lock. If the lock is let go after the stop's grace, while
/// the process still runs, the call goes on to change bytes then. By
/// reading tokio, the end of the process waits for a running blocking
/// task, so the call goes on until the stop's watch ends the process, or a
/// kill (`docs/architecture.md`).
#[tokio::test]
async fn a_call_waiting_for_the_files_lock_when_the_stop_ends_still_goes_on() {
    let (w, cookie, cid) = alice_over_the_real_store().await;
    let held = alices_files_lock(&w);
    let heard = w.memory.heard.load(Ordering::SeqCst);
    let (stop, serving, at) = w.serving(Duration::from_millis(100)).await;
    let _conn = ask_to_remove(at, &cookie, &cid, false).await;
    // Memory is asked to forget in the same task, just before the store.
    let started = || w.memory.heard.load(Ordering::SeqCst) > heard;
    until("the call has started", started).await;
    stop.send(()).unwrap();
    let served = tokio::time::timeout(LIMIT, serving).await;
    served.expect("the serve returns").unwrap();
    let mut running = Box::pin(w.app.settled());
    assert!(polled(&mut running).await.is_none(), "the call still runs");
    drop(running);
    drop(held);
    let settled = tokio::time::timeout(LIMIT, w.app.settled()).await;
    assert!(settled.is_ok(), "the call ends");
    assert!(!still_there(&w, &cookie, &cid).await, "the chat is removed");
}
