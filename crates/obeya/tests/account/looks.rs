//! Looks that are taken twice, since a file can go to an account between a
//! question and its answer: whoever came by the first look alone does
//! nothing in the file, and hears nothing of it.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use hyper::Method;
use hyper::body::Body as _;
use obeya::web::Out;
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::advance;

use crate::world::{Got, Says, World, account};

/// Lets every other task run until it waits. No time passes in the program.
async fn settle() {
    for _ in 0..500 {
        tokio::task::yield_now().await;
    }
}

/// Waits, in real time, for what another thread does.
async fn until(what: &str, met: impl Fn() -> bool) {
    for _ in 0..10_000 {
        if met() {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
        tokio::task::yield_now().await;
    }
    panic!("{what}");
}

fn asks(w: &Arc<World>, m: Method, path: &str, body: Option<Value>, by: &str) -> JoinHandle<Got> {
    let (w, path, by) = (Arc::clone(w), path.to_owned(), by.to_owned());
    tokio::spawn(async move { w.call(m, &path, body, &by).await })
}

fn signs_in(w: &Arc<World>, frame: &str) -> JoinHandle<Got> {
    let (w, frame) = (Arc::clone(w), frame.to_owned());
    tokio::spawn(async move { w.sign_in(&frame).await })
}

fn asked(w: &World, frame: &str) -> usize {
    let asked = w.industry.asked.lock().unwrap();
    asked.iter().filter(|(f, _)| f == frame).count()
}

/// person-1 by the login alone, with a chat in acme, whom industry then
/// names an account: the world, their earlier cookie and the chat.
async fn person_1() -> (Arc<World>, String, String) {
    let w = Arc::new(World::new());
    let (cookie, cid) = w.earlier("person-1", "acme").await;
    w.industry.is("one", "person-1", account("7"));
    (w, cookie, cid)
}

/// What a stream says until it ends, or until it says nothing more now.
async fn said(live: &mut Out) -> (String, bool) {
    let mut said = String::new();
    loop {
        settle().await;
        let next = std::future::poll_fn(|cx| {
            std::task::Poll::Ready(std::pin::Pin::new(&mut *live).poll_frame(cx))
        });
        match next.await {
            std::task::Poll::Pending => return (said, false),
            std::task::Poll::Ready(None) => return (said, true),
            std::task::Poll::Ready(Some(frame)) => {
                if let Ok(d) = frame.unwrap().into_data() {
                    said.push_str(std::str::from_utf8(&d).unwrap());
                }
            }
        }
    }
}

/// A call that waited for industry's word while the file changed hands.
#[tokio::test]
async fn a_call_let_in_before_the_change_does_nothing_after_it() {
    let (w, old, cid) = person_1().await;
    w.industry.says("old-person-1", "beta", Says::Waits);
    let before = asked(&w, "old-person-1");
    let call = asks(&w, Method::POST, "/api/f/beta/chats", Some(json!({})), &old);
    until("industry is asked", || asked(&w, "old-person-1") > before).await;
    let one = w.sign_in("one").await.cookie();
    w.industry.yes.add_permits(1);
    let r = call.await.unwrap();
    assert_eq!(r.status, 401, "{}", r.body);
    assert_eq!(w.reads(&one, "acme", &cid).await, 200);
    let beta = w.call(Method::GET, "/api/f/beta/state", None, &one).await;
    assert_eq!(beta.body["chats"], json!([]));
}

/// Somebody signs in by the login alone in the moment before the file goes
/// to the account: the two are never in it together.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn whoever_came_before_the_last_step_is_not_left_in_the_file() {
    let (w, _, cid) = person_1().await;
    w.ids.hold_next();
    let by_login = signs_in(&w, "old-person-1");
    until("the first is at its last step", || w.ids.held() == 1).await;
    let proofs = asked(&w, "one");
    let by_account = signs_in(&w, "one");
    until("the account is asked about", || asked(&w, "one") > proofs).await;
    // It ends the work on the file and comes to the last step meanwhile.
    std::thread::sleep(Duration::from_millis(300));
    assert!(!by_account.is_finished());
    w.ids.let_go();
    let old = by_login.await.unwrap().cookie();
    let r = by_account.await.unwrap();
    assert_eq!(r.status, 502, "{}", r.body);
    assert_eq!(w.numbered(), 0, "nothing is taken over");
    assert_eq!(w.reads(&old, "acme", &cid).await, 200);
    // The next time it is.
    let one = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&one, "acme", &cid).await, 200);
    assert_eq!(w.reads(&old, "acme", &cid).await, 401);
}

/// While the work on the earlier file is waited for, the account gets a file
/// of its own by another browser, whose session is over again, but not its
/// work. Nothing is known of what that file holds, so it is theirs, and is
/// not given up.
#[tokio::test(start_paused = true)]
async fn a_file_that_came_meanwhile_is_not_given_up_with_work_on_it() {
    let (w, old, cid) = person_1().await;
    w.memory.hold();
    let gone = w.chat(&old, "beta").await;
    let ask = json!({"log": false, "answers_ask": false});
    let path = format!("/api/f/beta/chats/{gone}");
    let removal = asks(&w, Method::DELETE, &path, Some(ask), &old);
    until("the removal is under way", || w.memory.waiting() == 1).await;
    let one = signs_in(&w, "one");
    settle().await;
    assert!(!one.is_finished(), "the removal is waited for");
    // Industry's word on this session proves nothing, so the account gets
    // its own file.
    w.industry.is("other", "person-1", account("7"));
    for factory in ["acme", "beta"] {
        w.industry.says("other", factory, Says::Reads("public"));
    }
    let other = w.sign_in("other").await.cookie();
    w.industry.releases_hang.store(true, Ordering::SeqCst);
    let call = asks(&w, Method::GET, "/api/f/acme/releases", None, &other);
    settle().await;
    assert_eq!(w.industry.hanging.load(Ordering::SeqCst), 1);
    let r = w.call(Method::POST, "/api/signout", Some(json!({})), &other);
    assert_eq!(r.await.status, 200);
    w.memory.let_go();
    until("the sign-in ends", || one.is_finished()).await;
    let one = one.await.unwrap().cookie();
    assert_eq!(w.reads(&one, "acme", &cid).await, 404);
    assert_eq!(w.count("SELECT count(*) FROM given_up"), 0);
    assert!(!call.is_finished(), "nobody ended it");
    removal.await.unwrap();
    // The next one ends the work on both.
    let one = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&one, "acme", &cid).await, 200);
    assert_eq!(call.await.unwrap().status, 401);
}

/// An upload goes on where nobody can cut it, so it is waited for, though
/// its call is let go.
#[tokio::test(start_paused = true)]
async fn an_upload_under_way_is_waited_for() {
    let (w, old, cid) = person_1().await;
    let held = w.attachments_held("person-1");
    let path = format!("/api/f/acme/chats/{cid}/files");
    let file = json!({"name": "notes.txt", "data": "V29tYmF0cw=="});
    let upload = asks(&w, Method::POST, &path, Some(file), &old);
    settle().await;
    std::thread::sleep(Duration::from_millis(100));
    settle().await;
    assert!(!upload.is_finished());
    let one = signs_in(&w, "one");
    settle().await;
    assert_eq!(upload.await.unwrap().status, 401, "its call is let go");
    settle().await;
    assert!(!one.is_finished(), "the upload is waited for");
    drop(held);
    until("the upload ends", || one.is_finished()).await;
    let one = one.await.unwrap().cookie();
    assert_eq!(w.reads(&one, "acme", &cid).await, 200);
}

/// A line that waited while its ticket was frozen is answered once whoever
/// has the file opens the chat. What began for who had it before begins
/// nothing in it.
#[tokio::test]
async fn a_line_kept_for_later_is_not_answered_for_who_was_there_before() {
    let (w, old, _) = person_1().await;
    // One that is not frozen any more.
    let moved = (444, "in_review".to_owned());
    w.industry.moved.lock().unwrap().extend([moved]);
    let ticket = "/api/f/acme/t/444";
    let r = w.call(Method::GET, ticket, None, &old).await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    w.waits_in("person-1", &cid);
    let (said, before) = (
        w.model.asked.load(Ordering::SeqCst),
        asked(&w, "old-person-1"),
    );
    w.industry.says("old-person-1", "acme", Says::Waits);
    let path = format!("/api/f/acme/chats/{cid}/read");
    let read = asks(&w, Method::POST, &path, Some(json!({})), &old);
    until("industry is asked", || asked(&w, "old-person-1") > before).await;
    w.industry.says("one", "acme", Says::Reads("private"));
    let one = w.sign_in("one").await.cookie();
    w.industry.yes.add_permits(5);
    read.await.unwrap();
    w.app.settled().await;
    assert_eq!(w.model.asked.load(Ordering::SeqCst), said, "no turn began");
    let r = w.call(Method::POST, &path, Some(json!({})), &one).await;
    assert_eq!(r.status, 200, "{}", r.body);
    w.app.settled().await;
    assert!(w.model.asked.load(Ordering::SeqCst) > said);
}

/// That industry's stream was out of reach was said to who was there then.
#[tokio::test(start_paused = true)]
async fn an_earlier_word_on_industrys_stream_does_not_go_with_the_file() {
    let (w, old, _) = person_1().await;
    w.industry.no_hints.store(true, Ordering::SeqCst);
    let mut live = w.live(&old).await;
    for _ in 0..8 {
        settle().await;
        advance(Duration::from_secs(5)).await;
    }
    assert!(said(&mut live).await.0.contains("cannot be reached"));
    // Its page is closed, and what follows industry's stream for it ends.
    drop(live);
    for _ in 0..40 {
        settle().await;
        advance(Duration::from_secs(5)).await;
    }
    let mut again = w.live(&old).await;
    let (first, _) = said(&mut again).await;
    assert!(first.contains("reach"), "it is kept for them: {first}");
    drop(again);
    for _ in 0..40 {
        settle().await;
        advance(Duration::from_secs(5)).await;
    }
    w.industry.no_hints.store(false, Ordering::SeqCst);
    let one = w.sign_in("one").await.cookie();
    let (first, _) = said(&mut w.live(&one).await).await;
    assert!(!first.is_empty() && !first.contains("reach"), "{first}");
}

/// A page in the room's view is told at once that its session is over when
/// the file goes to an account.
#[tokio::test(start_paused = true)]
async fn a_stream_at_the_door_ends_with_the_file() {
    let (w, _, cid) = person_1().await;
    w.industry.is("room", "person-1", Default::default());
    let mut live = w.live_at_door("room").await;
    assert!(!said(&mut live).await.1, "it stays open");
    let one = w.sign_in("one").await.cookie();
    let (last, is_over) = said(&mut live).await;
    assert!(is_over && last.contains("Sign in"), "{is_over} {last}");
    assert_eq!(w.reads(&one, "acme", &cid).await, 200);
}

/// The id of a session at the door comes back with whoever signs in there
/// next. A stream that was opened for the one before says nothing to them.
#[tokio::test(start_paused = true)]
async fn a_stream_at_the_door_is_not_the_next_persons() {
    let w = World::new();
    w.industry.is("room", "person-1", account("7"));
    let mut live = w.live_at_door("room").await;
    assert!(!said(&mut live).await.1, "it stays open");
    // The same session of industry's is somebody else's.
    w.industry.is("room", "person-2", account("8"));
    let beta = "/api/f/beta/state";
    assert_eq!(w.at_door("room", beta).await.status, 401);
    let r = w.at_door("room", beta).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["login"], "person-2");
    // The next thing it would say, if only that it is still open.
    let (_, is_over) = said(&mut live).await;
    assert!(!is_over, "nothing is due yet");
    advance(Duration::from_secs(15)).await;
    let (last, is_over) = said(&mut live).await;
    assert!(is_over && last.contains("Sign in"), "{is_over} {last}");
}
