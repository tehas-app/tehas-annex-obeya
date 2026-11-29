//! The calls that change a person's files run off the runtime's threads:
//! nothing else waits for them, and one that has started ends whether or
//! not its caller stays. The fake store holds each call at a gate, so no
//! test sleeps to force an order, and each wait has a limit.

use std::sync::{Arc, Condvar, Mutex};
use std::thread::ThreadId;
use std::time::Duration;

use hyper::Method;
use serde_json::json;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::common::{Got, World};

const F: &str = "/api/f/acme";

/// The longest a test waits for a call.
const LIMIT: Duration = Duration::from_secs(30);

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

/// Where the fake store holds each call, until it is opened. A call on a
/// thread of the runtime is not held, since that could stop the runtime
/// and the test with it. It is only said.
struct Gate {
    open: Arc<(Mutex<bool>, Condvar)>,
    /// Each call that has come: whether it came on a thread of the runtime.
    came: UnboundedReceiver<bool>,
}

impl Gate {
    fn new(w: &World, runtime: Vec<ThreadId>) -> Gate {
        let open = Arc::new((Mutex::new(false), Condvar::new()));
        let (say, came) = unbounded_channel();
        let gate = Arc::clone(&open);
        *w.store.at_files.lock().unwrap() = Some(Arc::new(move || {
            let on_runtime = runtime.contains(&std::thread::current().id());
            let _ = say.send(on_runtime);
            if !on_runtime {
                let (open, opened) = &*gate;
                let shut = open.lock().unwrap();
                let _ = opened.wait_timeout_while(shut, LIMIT, |o| !*o).unwrap();
            }
        }));
        Gate { open, came }
    }

    /// The next call has come, and not on a thread of the runtime.
    async fn comes_off_the_runtime(&mut self, what: &str) {
        let came = tokio::time::timeout(LIMIT, self.came.recv()).await;
        let on_runtime = came.expect("a call comes").expect("the gate stands");
        assert!(
            !on_runtime,
            "{what}: the store is called on a thread of the runtime"
        );
    }

    fn open(&self) {
        *self.open.0.lock().unwrap() = true;
        self.open.1.notify_all();
    }
}

// A failed test still lets its held calls end.
impl Drop for Gate {
    fn drop(&mut self) {
        self.open();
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
        let mut live = crate::web::stream(&w, &cookie).await;
        let mut gate = Gate::new(&w, one_workers_threads().await);
        let held = asked(call, &w, &cookie, &cid);
        gate.comes_off_the_runtime(&format!("{call:?}")).await;
        held.abort();
        assert!(
            held.await.unwrap_err().is_cancelled(),
            "{call:?}: the caller has gone"
        );
        gate.open();
        let settled = tokio::time::timeout(LIMIT, w.app.settled()).await;
        assert!(settled.is_ok(), "{call:?}: it ends");
        let r = w
            .call(
                Method::GET,
                &format!("{F}/chats/{cid}"),
                None,
                Some(&cookie),
            )
            .await;
        assert_eq!(r.status, 404, "{call:?}: the chat is gone: {}", r.text);
        let (said, _) = crate::web::heard(&mut live).await;
        let gone = said
            .iter()
            .filter(|e| e.event == "gone" && e.data["cid"] == cid.as_str());
        assert_eq!(gone.count(), 1, "{call:?}: the pages are told once");
    }
}
