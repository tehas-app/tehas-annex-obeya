//! How a file that went by a login comes to an account: the work on it ends
//! first, and what does not end keeps nobody else waiting.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use http_body_util::BodyExt as _;
use hyper::Method;
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::{Instant, advance};

use crate::world::{Got, World, account};

/// The whole of a take-over's wait.
const WAIT: Duration = Duration::from_secs(10);

/// Lets every other task run until it waits. No time passes.
async fn settle() {
    for _ in 0..500 {
        tokio::task::yield_now().await;
    }
}

/// Waits, in real time, for what another thread does.
async fn until(what: &str, met: impl Fn() -> bool) {
    for _ in 0..30_000 {
        if met() {
            return settle().await;
        }
        std::thread::sleep(Duration::from_millis(1));
        tokio::task::yield_now().await;
    }
    panic!("{what}");
}

fn asked(w: &Arc<World>, m: Method, path: &str, body: Value, cookie: &str) -> JoinHandle<Got> {
    let (w, path, cookie) = (Arc::clone(w), path.to_owned(), cookie.to_owned());
    tokio::spawn(async move { w.call(m, &path, Some(body), &cookie).await })
}

fn signs_in(w: &Arc<World>, frame: &str) -> JoinHandle<Got> {
    let (w, frame) = (Arc::clone(w), frame.to_owned());
    tokio::spawn(async move { w.sign_in(&frame).await })
}

/// person-1, by the login alone, with a chat in acme and one in beta; then
/// industry names their account: the world, the cookie and the two chats.
async fn person_1() -> (Arc<World>, String, String, String) {
    let w = Arc::new(World::new());
    let (cookie, acme) = w.earlier("person-1", "acme").await;
    let beta = w.chat(&cookie, "beta").await;
    w.industry.is("one", "person-1", account("7"));
    (w, cookie, acme, beta)
}

/// A removal of `cid` in acme that waits in memory until it is let go.
async fn removal(w: &Arc<World>, cookie: &str, cid: &str) -> JoinHandle<Got> {
    w.memory.hold();
    let path = format!("/api/f/acme/chats/{cid}");
    let ask = json!({"log": false, "answers_ask": false});
    let r = asked(w, Method::DELETE, &path, ask, cookie);
    until("the removal is under way", || w.memory.waiting() == 1).await;
    r
}

#[tokio::test(start_paused = true)]
async fn work_that_does_not_end_keeps_nobody_else_waiting() {
    let (w, cookie, acme, _) = person_1().await;
    let (_, third) = w.earlier("person-3", "acme").await;
    let _removal = removal(&w, &cookie, &acme).await;
    let one = signs_in(&w, "one");
    settle().await;
    assert!(!one.is_finished(), "the removal is waited for");
    let before = Instant::now();
    // Somebody new, and somebody whose own earlier file is taken over.
    for (frame, login, id) in [("two", "person-2", "8"), ("three", "person-3", "9")] {
        w.industry.is(frame, login, account(id));
        let other = signs_in(&w, frame);
        settle().await;
        assert!(other.is_finished(), "{login} waits for somebody else's");
        let cookie = other.await.unwrap().cookie();
        let want = if login == "person-3" { 200 } else { 404 };
        assert_eq!(w.reads(&cookie, "acme", &third).await, want);
    }
    assert_eq!(before.elapsed(), Duration::ZERO);
    assert!(!one.is_finished());
    w.memory.let_go();
}

#[tokio::test(start_paused = true)]
async fn past_the_bound_nothing_is_taken_over_and_later_it_is() {
    let (w, cookie, acme, beta) = person_1().await;
    let removal = removal(&w, &cookie, &acme).await;
    let one = signs_in(&w, "one");
    settle().await;
    advance(WAIT - Duration::from_millis(1)).await;
    settle().await;
    assert!(!one.is_finished(), "it waits its whole time");
    advance(Duration::from_millis(1)).await;
    settle().await;
    assert!(one.is_finished(), "the wait has an end");
    let r = one.await.unwrap();
    assert_eq!(r.status, 502, "{}", r.body);
    assert_eq!(w.numbered(), 0, "no file has an account");
    // The whole line, so it names nobody.
    let said = "tehas-obeya: a sign-in did not wait longer for a clearing, a removal or an upload \
                to end";
    assert_eq!(w.logged("did not wait longer"), [said]);
    // The sessions that were ended stay so.
    assert_eq!(w.reads(&cookie, "beta", &beta).await, 401);
    w.memory.let_go();
    removal.await.unwrap();
    w.app.settled().await;
    let cookie = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&cookie, "beta", &beta).await, 200);
    assert_eq!(w.numbered(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_clearing_is_not_cut_and_not_waited_for_without_end() {
    let (w, cookie, acme, beta) = person_1().await;
    w.memory.hold();
    let ask = json!({"confirm": "clear"});
    let clearing = asked(&w, Method::POST, "/api/f/acme/history/clear", ask, &cookie);
    until("the clearing is under way", || w.memory.waiting() == 1).await;
    let one = signs_in(&w, "one");
    settle().await;
    advance(WAIT - Duration::from_millis(1)).await;
    settle().await;
    assert!(!one.is_finished(), "nothing is taken over while it runs");
    advance(Duration::from_millis(1)).await;
    settle().await;
    assert!(one.is_finished(), "the wait has an end");
    assert_eq!(one.await.unwrap().status, 502);
    assert_eq!(w.memory.waiting(), 1, "it still runs");
    assert_eq!(w.numbered(), 0);
    w.memory.let_go();
    clearing.await.unwrap();
    w.app.settled().await;
    // It did all it was asked for, and nothing else.
    let cookie = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&cookie, "acme", &acme).await, 404);
    assert_eq!(w.reads(&cookie, "beta", &beta).await, 200);
}

#[tokio::test(start_paused = true)]
async fn a_sign_in_given_up_in_its_wait_keeps_nobody_out() {
    let (w, cookie, acme, beta) = person_1().await;
    let removal = removal(&w, &cookie, &acme).await;
    let one = signs_in(&w, "one");
    settle().await;
    assert!(!one.is_finished());
    one.abort();
    assert!(one.await.is_err());
    // The file is as open as it was, before anything else has ended.
    let cookie = w.sign_in("old-person-1").await.cookie();
    assert_eq!(w.reads(&cookie, "beta", &beta).await, 200);
    w.memory.let_go();
    removal.await.unwrap();
    w.app.settled().await;
    let new = signs_in(&w, "one");
    settle().await;
    assert!(new.is_finished(), "the next one waits for nobody");
    let new = new.await.unwrap().cookie();
    assert_eq!(w.reads(&new, "beta", &beta).await, 200);
    assert_eq!(w.reads(&cookie, "beta", &beta).await, 401);
}

#[tokio::test(start_paused = true)]
async fn an_open_call_is_let_go_and_not_waited_for() {
    let (w, cookie, acme, _) = person_1().await;
    w.industry.releases_hang.store(true, Ordering::SeqCst);
    let call = asked(&w, Method::GET, "/api/f/acme/releases", json!({}), &cookie);
    settle().await;
    assert_eq!(w.industry.hanging.load(Ordering::SeqCst), 1);
    let before = Instant::now();
    let new = w.sign_in("one").await.cookie();
    assert_eq!(before.elapsed(), Duration::ZERO);
    assert_eq!(call.await.unwrap().status, 401);
    assert_eq!(w.reads(&new, "acme", &acme).await, 200);
    assert_eq!(w.reads(&cookie, "acme", &acme).await, 401);
}

/// Says something in `cid`, to a model that never answers.
async fn turn(w: &Arc<World>, cookie: &str, cid: &str) {
    w.model.hangs.store(true, Ordering::SeqCst);
    let at = format!("/api/f/acme/chats/{cid}");
    let chat = w.call(Method::GET, &at, None, cookie).await;
    let ask = json!({
        "text": "Can tickets have due dates",
        "files": [],
        "version": chat.body["chat"]["version"],
    });
    let say = format!("{at}/say");
    let r = w.call(Method::POST, &say, Some(ask), cookie).await;
    assert!((200..300).contains(&r.status), "{}", r.body);
    until("the model is asked", || {
        w.model.asked.load(Ordering::SeqCst) == 1
    })
    .await;
}

/// The chat of [`turn`], once its turn was cut: it says so, once, and offers
/// to try again.
async fn is_cut(w: &World, cookie: &str, cid: &str) {
    let r = w
        .call(
            Method::GET,
            &format!("/api/f/acme/chats/{cid}"),
            None,
            cookie,
        )
        .await;
    let lines = r.body["lines"].as_array().unwrap();
    let said = lines.iter().filter(|l| l["text"] == obeya::turn::FAILED);
    assert_eq!(said.count(), 1, "{}", r.body);
    assert_eq!(r.body["chat"]["busy"], false, "{}", r.body);
}

#[tokio::test(start_paused = true)]
async fn a_turn_and_the_streams_end_with_the_file() {
    let (w, cookie, acme, _) = person_1().await;
    let mut live = w.live(&cookie).await;
    settle().await;
    assert_eq!(w.industry.streams(), 1);
    turn(&w, &cookie, &acme).await;
    let new = w.sign_in("one").await.cookie();
    is_cut(&w, &new, &acme).await;
    settle().await;
    assert_eq!(w.industry.streams(), 0, "industry's stream has ended");
    let mut said = String::new();
    while let Some(frame) = live.frame().await {
        if let Ok(d) = frame.unwrap().into_data() {
            said.push_str(std::str::from_utf8(&d).unwrap());
        }
    }
    let last = said.trim_end().rsplit("\n\n").next().unwrap();
    assert!(last.contains("Sign in"), "the last word: {last}");
}

#[tokio::test(start_paused = true)]
async fn a_turn_that_was_cut_says_so_also_when_nothing_is_taken_over() {
    let (w, cookie, acme, beta) = person_1().await;
    turn(&w, &cookie, &acme).await;
    w.memory.hold();
    let path = format!("/api/f/beta/chats/{beta}");
    let ask = json!({"log": false, "answers_ask": false});
    let removal = asked(&w, Method::DELETE, &path, ask, &cookie);
    until("the removal is under way", || w.memory.waiting() == 1).await;
    let one = signs_in(&w, "one");
    settle().await;
    one.abort();
    let _ = one.await;
    w.memory.let_go();
    removal.await.unwrap();
    let cookie = w.sign_in("old-person-1").await.cookie();
    is_cut(&w, &cookie, &acme).await;
}

#[tokio::test(start_paused = true)]
async fn two_sign_ins_at_once_are_one_take_over_and_two_sessions() {
    let (w, _, acme, _) = person_1().await;
    let (a, b) = tokio::join!(w.sign_in("one"), w.sign_in("one"));
    for cookie in [a.cookie(), b.cookie()] {
        assert_eq!(w.reads(&cookie, "acme", &acme).await, 200);
    }
    assert_eq!(w.numbered(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_store_that_refuses_the_take_over_leaves_the_file_to_the_next() {
    let (w, cookie, acme, _) = person_1().await;
    w.shared(
        "CREATE TRIGGER full BEFORE UPDATE OF account ON people
         BEGIN SELECT RAISE(ABORT, 'full'); END;",
    );
    let r = w.sign_in("one").await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(w.numbered(), 0);
    assert_eq!(w.reads(&cookie, "acme", &acme).await, 401);
    w.shared("DROP TRIGGER full;");
    let cookie = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&cookie, "acme", &acme).await, 200);
}

/// A body that comes slowly holds the file no longer than a call does.
#[tokio::test(start_paused = true)]
async fn a_body_that_does_not_end_is_not_waited_for() {
    let (w, cookie, acme, _) = person_1().await;
    let path = format!("/api/f/acme/chats/{acme}/say");
    let sent = Arc::clone(&w);
    let call = tokio::spawn(async move { sent.never_sent(&path, &cookie).await });
    settle().await;
    let before = Instant::now();
    let new = w.sign_in("one").await.cookie();
    assert_eq!(before.elapsed(), Duration::ZERO);
    assert_eq!(call.await.unwrap(), 401);
    assert_eq!(w.reads(&new, "acme", &acme).await, 200);
}
