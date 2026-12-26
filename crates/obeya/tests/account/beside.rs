//! Signing in beside somebody whose own file is in use: it is waited for by
//! its own person alone, and not without end.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use hyper::Method;
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::advance;

use crate::world::{Got, World, account};

/// Real time enough for a sign-in that waits for nobody. A store that waits
/// for another process does so for five seconds.
const AT_ONCE: Duration = Duration::from_secs(2);

/// Lets every other task run until it waits. No time passes in the program.
async fn settle() {
    for _ in 0..500 {
        tokio::task::yield_now().await;
    }
}

/// Runs the rest until `task` has ended.
async fn ends(task: JoinHandle<Got>) -> Got {
    for _ in 0..30_000 {
        if task.is_finished() {
            return task.await.unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
        settle().await;
    }
    panic!("it does not end");
}

fn signs_in(w: &Arc<World>, frame: &str) -> JoinHandle<Got> {
    let (w, frame) = (Arc::clone(w), frame.to_owned());
    tokio::spawn(async move { w.sign_in(&frame).await })
}

/// person-1 and person-2, each with an account, person-1 with a chat: the
/// world, and person-1's cookie and chat.
async fn two() -> (World, String, String) {
    let w = World::new();
    for (frame, login, id) in [("one", "person-1", "7"), ("two", "person-2", "8")] {
        w.industry.is(frame, login, account(id));
        w.industry.is(&format!("{frame}-again"), login, account(id));
    }
    let cookie = w.sign_in("one").await.cookie();
    let cid = w.chat(&cookie, "acme").await;
    (w, cookie, cid)
}

/// person-1 has cleared their history, and the store is at it, with their
/// file held.
async fn clearing(w: &Arc<World>, cookie: &str) -> JoinHandle<Got> {
    let (w, cookie) = (Arc::clone(w), cookie.to_owned());
    let task = tokio::spawn(async move {
        let ask: Value = json!({"confirm": "clear"});
        let path = "/api/f/acme/history/clear";
        w.call(Method::POST, path, Some(ask), &cookie).await
    });
    settle().await;
    std::thread::sleep(Duration::from_millis(300));
    task
}

/// person-2 signs in, for the first time and again, at once.
async fn others_come(w: &Arc<World>) {
    for frame in ["two", "two-again"] {
        let since = Instant::now();
        let other = ends(signs_in(w, frame)).await;
        assert!(since.elapsed() < AT_ONCE, "{frame}: {:?}", since.elapsed());
        other.cookie();
    }
}

#[tokio::test(start_paused = true)]
async fn a_history_being_cleared_keeps_nobody_elses_sign_in() {
    let (w, cookie, _) = two().await;
    let w = Arc::new(w);
    let held = w.is_written("person-1");
    let clearing = clearing(&w, &cookie).await;
    let since = Instant::now();
    let one = signs_in(&w, "one-again");
    settle().await;
    others_come(&w).await;
    assert!(since.elapsed() < AT_ONCE, "{:?}", since.elapsed());
    assert!(!clearing.is_finished(), "the store is still at it");
    assert!(!one.is_finished(), "their own file is waited for");
    held.execute_batch("ROLLBACK").unwrap();
    assert_eq!(ends(clearing).await.status, 200);
    // No longer than it takes: their second browser is in.
    let cookie = ends(one).await.cookie();
    w.chat(&cookie, "acme").await;
    // The next time is as the first: one waits, and gets in.
    let held = w.is_written("person-1");
    let clearing = self::clearing(&w, &cookie).await;
    let one = signs_in(&w, "one");
    settle().await;
    assert!(!one.is_finished(), "their own file is waited for");
    held.execute_batch("ROLLBACK").unwrap();
    assert_eq!(ends(clearing).await.status, 200);
    ends(one).await.cookie();
}

#[tokio::test(start_paused = true)]
async fn past_the_bound_a_sign_in_beside_a_clearing_hears_later() {
    let (w, cookie, cid) = two().await;
    let w = Arc::new(w);
    let held = w.is_written("person-1");
    let clearing = clearing(&w, &cookie).await;
    let one = signs_in(&w, "one-again");
    settle().await;
    advance(Duration::from_millis(9_999)).await;
    settle().await;
    assert!(!one.is_finished(), "it waits its whole time");
    advance(Duration::from_millis(1)).await;
    settle().await;
    assert!(one.is_finished(), "the wait has an end");
    assert_eq!(one.await.unwrap().status, 502);
    // The whole line, so it names nobody.
    let said = "tehas-obeya: a sign-in did not wait longer for a clearing, a removal or an upload \
                to end";
    assert_eq!(w.logged("did not wait longer"), [said]);
    assert!(!clearing.is_finished());
    held.execute_batch("ROLLBACK").unwrap();
    assert_eq!(ends(clearing).await.status, 200);
    // The sign-in that was put off has a thread that still looks at their
    // file, now that this is free. Until it lets go of it, the next one is
    // told to try again soon: that answer is asked again, and no other.
    let mut again = w.sign_in("one-again").await;
    for _ in 0..1_000 {
        let is_later = again.status == 502
            && again.body["error"]
                == "Obeya cannot reach the factory's records just now. Try again soon.";
        if !is_later {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
        again = w.sign_in("one-again").await;
    }
    let again = again.cookie();
    assert_eq!(w.reads(&again, "acme", &cid).await, 404, "it was cleared");
}

#[tokio::test(start_paused = true)]
async fn a_file_that_is_long_to_open_keeps_nobody_elses_sign_in() {
    let (w, _, cid) = two().await;
    let w = w.again(&["acme", "beta"]);
    for (frame, login, id) in [("one", "person-1", "7"), ("two", "person-2", "8")] {
        w.industry.is(frame, login, account(id));
        w.industry.is(&format!("{frame}-again"), login, account(id));
    }
    let w = Arc::new(w);
    let held = w.is_written("person-1");
    let since = Instant::now();
    let one = signs_in(&w, "one");
    settle().await;
    std::thread::sleep(Duration::from_millis(100));
    others_come(&w).await;
    assert!(since.elapsed() < AT_ONCE, "{:?}", since.elapsed());
    assert!(!one.is_finished(), "their own file is waited for");
    held.execute_batch("ROLLBACK").unwrap();
    let cookie = ends(one).await.cookie();
    assert_eq!(w.reads(&cookie, "acme", &cid).await, 200);
}

/// A draft being filed goes on without its caller, so a file does not change
/// hands before it has ended.
#[tokio::test(start_paused = true)]
async fn a_filing_is_waited_for_and_not_cut() {
    let w = World::new();
    let (cookie, cid) = w.earlier("person-1", "acme").await;
    w.industry.is("one", "person-1", account("7"));
    let version = w.draft("person-1", &cid);
    let w = Arc::new(w);
    w.industry.filing_waits.store(true, Ordering::SeqCst);
    let filing = {
        let (w, path) = (
            Arc::clone(&w),
            format!("/api/f/acme/chats/{cid}/draft/file"),
        );
        let ask = json!({"version": version});
        tokio::spawn(async move { w.call(Method::POST, &path, Some(ask), &cookie).await })
    };
    settle().await;
    assert_eq!(w.industry.hanging.load(Ordering::SeqCst), 1);
    let one = signs_in(&w, "one");
    settle().await;
    assert_eq!(filing.await.unwrap().status, 401, "the caller is let go");
    assert!(!one.is_finished(), "the filing is waited for");
    assert_eq!(w.numbered(), 0);
    w.industry.files.add_permits(1);
    let cookie = one.await.unwrap().cookie();
    let path = format!("/api/f/acme/chats/{cid}");
    let chat = w.call(Method::GET, &path, None, &cookie).await;
    assert!(
        chat.body["chat"]["filed"].is_u64(),
        "{} {:?}",
        chat.body,
        w.logged("")
    );
}

/// How many threads the program has for calls that wait.
const THREADS: usize = 2;

/// One person's file that does not open holds one thread, however often they
/// sign in, and the calls of others have the rest.
#[test]
fn one_persons_file_holds_one_thread() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .max_blocking_threads(THREADS)
        .build()
        .unwrap()
        .block_on(async {
            let (w, _, cid) = two().await;
            let w = w.again(&["acme", "beta"]);
            w.industry.is("two", "person-2", account("8"));
            let other = w.sign_in("two").await.cookie();
            let others = w.chat(&other, "acme").await;
            let w = Arc::new(w);
            let held = w.is_written("person-1");
            let since = Instant::now();
            let mut ones: Vec<_> = (0..4 * THREADS)
                .map(|n| {
                    let frame = format!("one-{n}");
                    w.industry.is(&frame, "person-1", account("7"));
                    signs_in(&w, &frame)
                })
                .collect();
            settle().await;
            let cleared = ends(clearing(&w, &other).await).await;
            assert_eq!(cleared.status, 200, "{}", cleared.body);
            assert_eq!(w.reads(&other, "acme", &others).await, 404);
            assert!(since.elapsed() < AT_ONCE, "{:?}", since.elapsed());
            // The first waits for the file, and the rest are told at once.
            let first = ones.remove(0);
            assert!(!first.is_finished());
            for one in ones {
                assert!(one.is_finished());
                assert_eq!(one.await.unwrap().status, 502);
            }
            held.execute_batch("ROLLBACK").unwrap();
            let cookie = ends(first).await.cookie();
            assert_eq!(w.reads(&cookie, "acme", &cid).await, 200);
            // Nobody waits any more, so the next one may.
            w.sign_in("one-1").await.cookie();
        });
}

/// A sign-in that was answered leaves its thread behind for as long as the
/// opening takes, and no second one meanwhile.
#[tokio::test(start_paused = true)]
async fn after_its_time_an_opening_still_holds_one_thread() {
    let (w, _, cid) = two().await;
    let w = Arc::new(w.again(&["acme", "beta"]));
    for frame in ["one", "one-again"] {
        w.industry.is(frame, "person-1", account("7"));
    }
    let held = w.is_written("person-1");
    let one = signs_in(&w, "one");
    settle().await;
    advance(Duration::from_secs(10)).await;
    settle().await;
    assert!(one.is_finished());
    assert_eq!(one.await.unwrap().status, 502);
    let again = signs_in(&w, "one-again");
    settle().await;
    assert!(again.is_finished(), "it is told at once");
    assert_eq!(again.await.unwrap().status, 502);
    held.execute_batch("ROLLBACK").unwrap();
    for _ in 0..3_000 {
        std::thread::sleep(Duration::from_millis(1));
        let r = w.sign_in("one-again").await;
        if r.status == 200 {
            assert_eq!(w.reads(&r.cookie(), "acme", &cid).await, 200);
            return;
        }
        assert_eq!(r.status, 502);
    }
    panic!("the thread is not let go");
}

/// Two browsers of one person wait for the same work to end. One of them
/// takes the file over, and the other finds it theirs.
#[tokio::test(start_paused = true)]
async fn two_that_wait_for_the_same_work_both_get_in() {
    let w = World::new();
    let (cookie, cid) = w.earlier("person-1", "acme").await;
    let kept = w.chat(&cookie, "beta").await;
    for frame in ["one", "one-again"] {
        w.industry.is(frame, "person-1", account("7"));
    }
    let w = Arc::new(w);
    w.memory.hold();
    let removal = {
        let (w, path) = (Arc::clone(&w), format!("/api/f/acme/chats/{cid}"));
        let ask = json!({"log": false, "answers_ask": false});
        tokio::spawn(async move { w.call(Method::DELETE, &path, Some(ask), &cookie).await })
    };
    settle().await;
    let both = [signs_in(&w, "one"), signs_in(&w, "one-again")];
    settle().await;
    assert!(both.iter().all(|one| !one.is_finished()));
    w.memory.let_go();
    for one in both {
        let cookie = ends(one).await.cookie();
        assert_eq!(w.reads(&cookie, "beta", &kept).await, 200);
    }
    assert_eq!(w.numbered(), 1);
    removal.await.unwrap();
}

/// The time that a sign-in waits for files is one, however often it waits;
/// what industry is asked meanwhile does not count.
#[tokio::test(start_paused = true)]
async fn the_waits_of_one_sign_in_count_together() {
    let w = Arc::new(World::new());
    // What they clear is in acme. What proves is in beta, and stays.
    let (cookie, _) = w.earlier("person-1", "acme").await;
    w.chat(&cookie, "beta").await;
    w.industry.is("one", "person-1", account("7"));
    w.industry.says("one", "beta", crate::world::Says::Waits);
    // Its first wait, for what the file has something in.
    let held = w.is_written("person-1");
    let first = clearing(&w, &cookie).await;
    let one = signs_in(&w, "one");
    settle().await;
    advance(Duration::from_secs(6)).await;
    settle().await;
    assert!(!one.is_finished());
    held.execute_batch("ROLLBACK").unwrap();
    assert_eq!(ends(first).await.status, 200);
    let is_asked = || {
        let asked = w.industry.asked.lock().unwrap();
        asked
            .iter()
            .any(|(frame, of)| frame == "one" && of == "beta")
    };
    for _ in 0..10_000 {
        if is_asked() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
        settle().await;
    }
    assert!(is_asked(), "industry is asked");
    // Its second one, of which four seconds are left.
    let held = w.is_written("person-1");
    let second = clearing(&w, &cookie).await;
    w.industry.yes.add_permits(1);
    settle().await;
    advance(Duration::from_millis(3_900)).await;
    settle().await;
    assert!(!one.is_finished(), "it has time left");
    advance(Duration::from_millis(200)).await;
    settle().await;
    assert!(one.is_finished(), "ten seconds in all");
    assert_eq!(one.await.unwrap().status, 502);
    held.execute_batch("ROLLBACK").unwrap();
    ends(second).await;
}
