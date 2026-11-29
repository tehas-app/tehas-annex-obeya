//! Who industry's stream is asked as, through the app: the person's
//! session as it is when each ask is made, and what a refused session
//! means for the person's other one.
//!
//! The clock is paused, so no wait is a real one, and the fake holds an
//! answer where a test needs an ask to be under way.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use hyper::Method;
use obeya::live::News;
use obeya_core::answers::Hint;
use obeya_core::outcomes::Down;
use tokio::time::Instant;

use crate::common::{Ask, Heard, HintsAs, World};
use crate::web::{Live, heard, reaches, said_in, stream, told};

/// Industry's sessions of alice's two sign-ins.
const A: &str = "frame-alice";
const B: &str = "frame-alice-two";

/// Runs `test` on the paused clock, in a thread of its own, and fails if
/// it is not done in a real minute. A loop that never rests keeps the
/// paused clock still, and with it every limit kept on that clock.
pub(crate) fn limited<F: Future<Output = ()>>(test: impl FnOnce() -> F + Send + 'static) {
    use std::sync::mpsc::RecvTimeoutError;
    let (done, ended) = std::sync::mpsc::channel();
    let run = std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap()
            .block_on(test());
        let _ = done.send(());
    });
    match ended.recv_timeout(Duration::from_secs(60)) {
        Err(RecvTimeoutError::Timeout) => panic!("not done in a real minute"),
        Ok(()) | Err(RecvTimeoutError::Disconnected) => {
            if let Err(why) = run.join() {
                std::panic::resume_unwind(why);
            }
        }
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Moves the sessions' clock on, so which session was used last is sure.
fn later(w: &World) {
    w.clock.fetch_add(1000, Ordering::SeqCst);
}

/// Alice signs in, holding industry's session `frame`; her cookie. It is
/// the session used last.
async fn sign_in(w: &World, frame: &str) -> String {
    later(w);
    w.sign_in_with("alice", frame).await
}

/// A page of alice's, open on the factory. Its session is the one used
/// last.
async fn page(w: &World, cookie: &str) -> Live {
    later(w);
    stream(w, cookie).await
}

async fn sign_out(w: &World, cookie: &str) {
    let r = w
        .call(Method::POST, "/api/signout", None, Some(cookie))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
}

/// What `/api/me` answers the session of `cookie`.
async fn me(w: &World, cookie: &str) -> u16 {
    w.call(Method::GET, "/api/me", None, Some(cookie))
        .await
        .status
}

/// Closes a page, and has its stream find that out.
async fn close(w: &World, live: Live) {
    drop(live);
    w.app.hub.to_person("alice", "acme", News::Opened { at: 0 });
    tokio::time::sleep(Duration::from_millis(50)).await;
}

/// Who each ask for the stream so far was made as, in order.
fn asked_as(w: &World) -> Vec<String> {
    let asks = w.industry.hints_asks();
    asks.into_iter().map(|a| a.session).collect()
}

/// Waits until industry has been asked for its stream `n` times. Not
/// within a minute is a failure.
async fn asks(w: &World, n: usize) {
    let end = Instant::now() + secs(60);
    while w.industry.hints_asks().len() < n {
        assert!(Instant::now() < end, "asked as {:?}", asked_as(w));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// How many times the page was told to sign in.
fn sign_ins(said: &[Heard]) -> usize {
    said.iter().filter(|e| e.event == "signed_out").count()
}

/// The page is told to sign in, within `limit`, and once; its stream ends.
async fn told_to_sign_in(live: &mut Live, limit: Duration) {
    let start = Instant::now();
    let mut said = told(live, |e| e.event == "signed_out").await;
    assert!(start.elapsed() < limit, "{:?}: {said:?}", start.elapsed());
    let (more, ended) = heard(live).await;
    said.extend(more);
    assert_eq!(sign_ins(&said), 1, "{said:?}");
    assert!(ended, "{said:?}");
}

/// The page hears no `signed_out` in `span`.
async fn not_told_to_sign_in(live: &mut Live, span: Duration) -> Vec<Heard> {
    let said = said_in(live, span).await;
    assert_eq!(sign_ins(&said), 0, "{said:?}");
    said
}

/// Alice on session A, a page open, and industry out of reach: its stream
/// asked three times, and a second into the wait of four after them.
async fn in_a_wait() -> (World, String, Live) {
    let w = World::new();
    let a = sign_in(&w, A).await;
    w.industry.hints_answer(Some(Down::Unreachable));
    let live = page(&w, &a).await;
    asks(&w, 3).await;
    tokio::time::sleep(secs(1)).await;
    assert_eq!(asked_as(&w), [A, A, A]);
    (w, a, live)
}

/// Alice on session A, a page open, and the ask made as A held.
async fn in_an_ask() -> (World, String, Live) {
    let w = World::new();
    let a = sign_in(&w, A).await;
    w.industry.hints_answer_as(A, HintsAs::Held);
    let live = page(&w, &a).await;
    asks(&w, 1).await;
    assert_eq!(asked_as(&w), [A]);
    (w, a, live)
}

/// As `in_an_ask`, with alice signed in again on session B and a page of
/// it open. An ask made as B answers `b`.
async fn in_an_ask_with_b(b: HintsAs) -> (World, [String; 2], [Live; 2]) {
    let (w, a, page_a) = in_an_ask().await;
    w.industry.hints_answer_as(B, b);
    let cookie_b = sign_in(&w, B).await;
    let page_b = page(&w, &cookie_b).await;
    (w, [a, cookie_b], [page_a, page_b])
}

/// A new sign-in, then the old session's sign-out, in a wait: the next ask
/// is made as the new session, and its page is not told to sign in.
#[test]
fn a_session_changed_in_a_wait_is_the_one_asked_as_next() {
    limited(|| async {
        let (w, a, page_a) = in_a_wait().await;
        let b = sign_in(&w, B).await;
        let mut page_b = page(&w, &b).await;
        close(&w, page_a).await;
        sign_out(&w, &a).await;
        w.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        w.industry.hints_answer_as(B, HintsAs::Open);
        asks(&w, 4).await;
        assert_eq!(asked_as(&w), [A, A, A, B]);
        let said = not_told_to_sign_in(&mut page_b, secs(20)).await;
        assert_eq!(reaches(&said).last().map(String::as_str), Some(""));
        assert_eq!(asked_as(&w), [A, A, A, B]);
    });
}

/// A sign-out in a wait, with no other session: industry is not asked, the
/// page still listening is told when the wait ends, and a later sign-in's
/// page has the stream asked for again.
#[test]
fn a_sign_out_in_a_wait_asks_nothing_more_and_tells_the_page() {
    limited(|| async {
        let (w, a, mut live) = in_a_wait().await;
        sign_out(&w, &a).await;
        // The wait has three seconds left. The page's own check comes
        // only at its keep-alive, fifteen seconds after it opened.
        let said = said_in(&mut live, secs(4)).await;
        assert_eq!(asked_as(&w), [A, A, A]);
        assert_eq!(sign_ins(&said), 1, "{said:?}");
        let (more, ended) = heard(&mut live).await;
        assert!(ended && more.is_empty(), "{more:?}");
        tokio::time::sleep(secs(120)).await;
        assert_eq!(asked_as(&w), [A, A, A]);
        let b = sign_in(&w, B).await;
        let _page_b = page(&w, &b).await;
        asks(&w, 4).await;
        assert_eq!(asked_as(&w), [A, A, A, B]);
    });
}

/// The last page closes in a wait: industry is not asked until one opens.
#[test]
fn the_last_page_closed_in_a_wait_asks_nothing_more() {
    limited(|| async {
        let (w, a, live) = in_a_wait().await;
        close(&w, live).await;
        tokio::time::sleep(secs(120)).await;
        assert_eq!(asked_as(&w), [A, A, A]);
        let _again = page(&w, &a).await;
        asks(&w, 4).await;
        assert_eq!(asked_as(&w), [A, A, A, A]);
    });
}

/// The session changes before a steady open ends: the ask made as it ends,
/// with no wait, is made as the new session.
#[test]
fn a_session_changed_by_the_end_of_a_steady_open_is_the_one_asked_as_next() {
    limited(|| async {
        let w = World::new();
        let a = sign_in(&w, A).await;
        let mut page_a = page(&w, &a).await;
        asks(&w, 1).await;
        said_in(&mut page_a, secs(11)).await;
        let b = sign_in(&w, B).await;
        let mut page_b = page(&w, &b).await;
        close(&w, page_a).await;
        sign_out(&w, &a).await;
        w.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        let dropped = Instant::now();
        w.industry.hints_end();
        asks(&w, 2).await;
        assert!(dropped.elapsed() < secs(1), "{:?}", dropped.elapsed());
        assert_eq!(asked_as(&w), [A, B]);
        not_told_to_sign_in(&mut page_b, secs(20)).await;
    });
}

/// The person signs out while an ask is under way, and it opens: nothing
/// is read as the session that is gone, no hint is passed on, the open
/// stream is let go, and the page is told.
#[test]
fn an_open_after_a_sign_out_is_dropped_before_anything_is_read() {
    limited(|| async {
        let (w, a, mut live) = in_an_ask().await;
        sign_out(&w, &a).await;
        let read = w.industry.calls(&Ask::Tickets).len();
        w.industry.hints_answer_as(A, HintsAs::Open);
        tokio::time::sleep(secs(1)).await;
        assert_eq!(w.industry.calls(&Ask::Tickets).len(), read);
        assert_eq!(w.industry.hints_open(), 0);
        w.industry.hint(Hint::Queue).await;
        w.industry.hint(Hint::Releases).await;
        let (said, ended) = heard(&mut live).await;
        assert!(ended, "{said:?}");
        let said: Vec<&str> = said.iter().map(|e| e.event.as_str()).collect();
        assert_eq!(said, ["signed_out"]);
        assert_eq!(w.industry.calls(&Ask::Tickets).len(), read);
        assert_eq!(asked_as(&w), [A]);
    });
}

/// An ask made as A is refused, and B signed in while it was under way: A
/// alone ends, B's page is not told, and the next ask is made as B, at
/// once.
#[test]
fn a_refused_session_is_followed_at_once_by_the_one_signed_in_since() {
    limited(|| async {
        let (w, [a, b], [_page_a, mut page_b]) = in_an_ask_with_b(HintsAs::Open).await;
        let refused = Instant::now();
        w.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        not_told_to_sign_in(&mut page_b, secs(20)).await;
        assert_eq!(asked_as(&w), [A, B]);
        let waited = w.industry.hints_asks()[1].at - refused;
        assert!(waited < Duration::from_millis(100), "{waited:?}");
        assert_eq!((me(&w, &a).await, me(&w, &b).await), (401, 200));
        assert_eq!(asked_as(&w), [A, B]);
    });
}

/// An ask made as A is refused, and nobody else is signed in: the page is
/// told once, and industry is not asked again.
#[test]
fn a_refused_session_with_no_other_tells_the_page_once() {
    limited(|| async {
        let (w, a, mut live) = in_an_ask().await;
        w.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        told_to_sign_in(&mut live, secs(1)).await;
        tokio::time::sleep(secs(120)).await;
        assert_eq!(asked_as(&w), [A]);
        assert_eq!(me(&w, &a).await, 401);
    });
}

/// With two sessions live, the one the ask was made as is refused: that
/// one ends, and the other still answers.
#[test]
fn a_refused_session_leaves_the_persons_other_one() {
    limited(|| async {
        let w = World::new();
        let b = sign_in(&w, B).await;
        let a = sign_in(&w, A).await;
        w.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        let _page_a = page(&w, &a).await;
        asks(&w, 1).await;
        tokio::time::sleep(secs(1)).await;
        assert_eq!(asked_as(&w)[0], A);
        assert_eq!((me(&w, &a).await, me(&w, &b).await), (401, 200));
    });
}

/// The fixture's session is always the same one, however often industry
/// refuses it: the page is told once, and the stream is not asked again.
#[test]
fn a_refused_session_that_is_still_the_persons_tells_the_page_once() {
    limited(|| async {
        let mut w = World::new();
        let app = Arc::try_unwrap(w.app).ok().expect("only this holds it");
        let sample = Arc::new(obeya::fixture::World::new());
        w.app = Arc::new(app.with_fixture(sample, Duration::ZERO));
        let fixture = "fixture";
        w.industry
            .hints_answer_as(fixture, HintsAs::Down(Down::SignIn));
        let mut live = page(&w, "").await;
        told_to_sign_in(&mut live, secs(1)).await;
        tokio::time::sleep(secs(120)).await;
        assert_eq!(asked_as(&w), [fixture]);
    });
}

/// A session is refused in the middle of a run of failures: the ask that
/// follows it at once does not begin the waits again or count as one, so
/// the next wait is the one that would have come without it.
#[test]
fn a_refused_session_leaves_the_waits_as_they_were() {
    limited(|| async {
        let w = World::new();
        sign_in(&w, B).await;
        let a = sign_in(&w, A).await;
        w.industry.hints_answer(Some(Down::Unreachable));
        let _page_a = page(&w, &a).await;
        asks(&w, 2).await;
        w.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        tokio::time::sleep(secs(8)).await;
        assert_eq!(asked_as(&w), [A, A, A, B, B]);
        let at: Vec<Instant> = w.industry.hints_asks().iter().map(|a| a.at).collect();
        let waits: Vec<u64> = at.windows(2).map(|p| (p[1] - p[0]).as_secs()).collect();
        assert_eq!(waits, [1, 2, 0, 4]);
    });
}

/// How industry says, during an open, that the session it was asked as is
/// over.
#[derive(Clone, Copy, Debug)]
enum Over {
    /// It refuses the read made as the stream opens.
    OpenRead,
    /// A hint says so.
    Said,
    /// It refuses the read a hint asks for.
    HintRead,
}

/// Opens the ask held as A, and has industry end A as `over` says.
async fn end_a(w: &World, over: Over) {
    if let Over::OpenRead = over {
        w.industry.reads_end(A);
    }
    w.industry.hints_answer_as(A, HintsAs::Open);
    tokio::time::sleep(secs(1)).await;
    match over {
        Over::OpenRead => {}
        Over::Said => w.industry.hint(Hint::SignedOut).await,
        Over::HintRead => {
            w.industry.reads_end(A);
            w.industry.hint(Hint::Queue).await;
        }
    }
}

async fn a_session_over_in_an_open_goes_on_as_the_other(over: Over) {
    let (w, [a, b], [_page_a, mut page_b]) = in_an_ask_with_b(HintsAs::Open).await;
    end_a(&w, over).await;
    not_told_to_sign_in(&mut page_b, secs(20)).await;
    assert_eq!(asked_as(&w), [A, B], "{over:?}");
    assert_eq!((me(&w, &a).await, me(&w, &b).await), (401, 200));
    // Only B's stream is still held, and nothing asked again.
    assert_eq!(w.industry.hints_open(), 1, "{over:?}");
    assert_eq!(asked_as(&w), [A, B], "{over:?}");
}

/// The read as the stream opens is refused, with B live: A alone ends, B's
/// page is not told, and the next ask is made as B.
#[test]
fn a_read_refused_as_the_stream_opens_ends_that_session_alone() {
    limited(|| a_session_over_in_an_open_goes_on_as_the_other(Over::OpenRead));
}

/// The same when a hint says the session is over.
#[test]
fn a_hint_that_the_session_is_over_ends_that_session_alone() {
    limited(|| a_session_over_in_an_open_goes_on_as_the_other(Over::Said));
}

/// The same when the read that a hint asks for is refused.
#[test]
fn a_read_refused_for_a_hint_ends_that_session_alone() {
    limited(|| a_session_over_in_an_open_goes_on_as_the_other(Over::HintRead));
}

async fn a_session_over_in_an_open_with_no_other(over: Over) {
    let (w, a, mut live) = in_an_ask().await;
    end_a(&w, over).await;
    // Well before the page's own check, at its keep-alive.
    let said = said_in(&mut live, secs(2)).await;
    assert_eq!(sign_ins(&said), 1, "{said:?}");
    let (more, ended) = heard(&mut live).await;
    assert!(ended && more.is_empty(), "{more:?}");
    tokio::time::sleep(secs(120)).await;
    assert_eq!(asked_as(&w), [A], "{over:?}");
    assert_eq!(w.industry.hints_open(), 0, "{over:?}");
    assert_eq!(me(&w, &a).await, 401, "{over:?}");
}

/// The read as the stream opens is refused, with nobody else signed in:
/// the page is told at once, and once, and industry is not asked again.
#[test]
fn a_read_refused_as_the_stream_opens_with_no_other_tells_the_page_once() {
    limited(|| a_session_over_in_an_open_with_no_other(Over::OpenRead));
}

/// The same when a hint says the session is over.
#[test]
fn a_hint_that_the_session_is_over_with_no_other_tells_the_page_once() {
    limited(|| a_session_over_in_an_open_with_no_other(Over::Said));
}

/// The same when the read that a hint asks for is refused.
#[test]
fn a_read_refused_for_a_hint_with_no_other_tells_the_page_once() {
    limited(|| a_session_over_in_an_open_with_no_other(Over::HintRead));
}

/// Industry ended the whole person: A is over during an open, and then the
/// ask made as B is refused too. Nobody is told while that ask is under
/// way. B ends with its refusal, and each page is told once, then.
async fn a_person_over_in_an_open(over: Over) {
    let (w, [a, b], [mut page_a, mut page_b]) = in_an_ask_with_b(HintsAs::Held).await;
    end_a(&w, over).await;
    not_told_to_sign_in(&mut page_b, secs(1)).await;
    not_told_to_sign_in(&mut page_a, secs(1)).await;
    assert_eq!(asked_as(&w), [A, B], "{over:?}");
    w.industry.hints_answer_as(B, HintsAs::Down(Down::SignIn));
    told_to_sign_in(&mut page_b, secs(1)).await;
    told_to_sign_in(&mut page_a, secs(1)).await;
    tokio::time::sleep(secs(120)).await;
    assert_eq!(asked_as(&w), [A, B], "{over:?}");
    assert_eq!(w.industry.hints_open(), 0, "{over:?}");
    assert_eq!((me(&w, &a).await, me(&w, &b).await), (401, 401));
}

/// The person's end is first heard from the read as the stream opens.
#[test]
fn a_person_ended_is_told_once_after_the_read_as_the_stream_opens() {
    limited(|| a_person_over_in_an_open(Over::OpenRead));
}

/// The person's end is first heard from a hint.
#[test]
fn a_person_ended_is_told_once_after_the_hint() {
    limited(|| a_person_over_in_an_open(Over::Said));
}

/// The person's end is first heard from the read that a hint asks for.
#[test]
fn a_person_ended_is_told_once_after_the_read_for_a_hint() {
    limited(|| a_person_over_in_an_open(Over::HintRead));
}

/// The stream becomes steady while the shell is still in a read for a
/// hint, and that read is then refused. So the shell's word to ask again
/// and the stream's word that it is back, not read yet, are said across
/// each other. Neither side waits for the other: the next ask is made as
/// B, its stream becomes steady, and its hints are still read.
#[test]
fn a_refusal_that_crosses_the_word_that_the_stream_is_back_goes_on() {
    limited(|| async {
        let (w, [a, b], [_page_a, mut page_b]) = in_an_ask_with_b(HintsAs::Open).await;
        w.industry.hints_answer_as(A, HintsAs::Open);
        tokio::time::sleep(secs(1)).await;
        w.industry.tickets_take(secs(12));
        w.industry.hint(Hint::Queue).await;
        tokio::time::sleep(secs(11)).await;
        assert_eq!(asked_as(&w), [A]);
        w.industry.reads_end(A);
        w.industry.tickets_take(Duration::ZERO);
        not_told_to_sign_in(&mut page_b, secs(20)).await;
        assert_eq!(asked_as(&w), [A, B]);
        assert_eq!(w.industry.hints_open(), 1);
        let read = w.industry.calls(&Ask::Tickets).len();
        w.industry.hint(Hint::Queue).await;
        not_told_to_sign_in(&mut page_b, secs(1)).await;
        assert_eq!(w.industry.calls(&Ask::Tickets).len(), read + 1);
        assert_eq!((me(&w, &a).await, me(&w, &b).await), (401, 200));
    });
}
