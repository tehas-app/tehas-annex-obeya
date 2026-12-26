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

use crate::common::{Ask, Heard, HintsAs, World, own};
use crate::web::{Live, heard, reaches, said_in, stream, told};

/// Industry's sessions of alice's two sign-ins.
pub(crate) const A: &str = "frame-alice";
pub(crate) const B: &str = "frame-alice-two";

/// Runs `test` on the paused clock, in a thread of its own, and fails if
/// it is not done in a real minute. A loop that never rests keeps the
/// paused clock still, and with it every limit kept on that clock.
pub(crate) fn limited<F: Future<Output = ()>>(test: impl FnOnce() -> F + Send + 'static) {
    let mut paused = tokio::runtime::Builder::new_current_thread();
    paused.enable_all().start_paused(true);
    limited_on(paused, test);
}

/// Runs `test` as `limited` does, on the runtime that `of` builds.
pub(crate) fn limited_on<F: Future<Output = ()>>(
    mut of: tokio::runtime::Builder,
    test: impl FnOnce() -> F + Send + 'static,
) {
    use std::sync::mpsc::RecvTimeoutError;
    let (done, ended) = std::sync::mpsc::channel();
    let run = std::thread::spawn(move || {
        of.build().unwrap().block_on(test());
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

pub(crate) fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Moves the sessions' clock on, so which session was used last is sure.
pub(crate) fn later(w: &World) {
    w.clock.fetch_add(1000, Ordering::SeqCst);
}

/// Alice signs in, holding industry's session `frame`; her cookie. It is
/// the session used last.
pub(crate) async fn sign_in(w: &World, frame: &str) -> String {
    later(w);
    w.sign_in_with("alice", frame).await
}

/// A page of alice's, open on the factory. Its session is the one used
/// last.
pub(crate) async fn page(w: &World, cookie: &str) -> Live {
    later(w);
    stream(w, cookie).await
}

pub(crate) async fn sign_out(w: &World, cookie: &str) {
    let r = w
        .call(Method::POST, "/api/signout", None, Some(cookie))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
}

/// What `/api/me` answers the session of `cookie`.
pub(crate) async fn me(w: &World, cookie: &str) -> u16 {
    w.call(Method::GET, "/api/me", None, Some(cookie))
        .await
        .status
}

/// Closes a page, and has its stream find that out.
async fn close(w: &World, live: Live) {
    drop(live);
    w.app
        .hub
        .to_person(&own("alice"), "acme", News::Opened { at: 0 });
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
pub(crate) fn sign_ins(said: &[Heard]) -> usize {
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

/// Alice and bob are both signed in, with a page each, and bob was the
/// last to do anything. Every ask for one of them is made as a session of
/// theirs. When one of alice's is refused, her next ask is made as her
/// other one, not as bob's. When that one is refused too, only her pages
/// are told, and bob's session, page and stream go on.
#[test]
fn each_login_is_asked_as_its_own_session_and_refused_alone() {
    const BOB: &str = "frame-bob";
    limited(|| async {
        let w = World::new();
        w.industry.hints_answer(Some(Down::Unreachable));
        // Bob is signed in from the start, so a wrong look finds somebody.
        let bob = w.sign_in("bob").await;
        let a = sign_in(&w, A).await;
        let b = sign_in(&w, B).await;
        let _page_a = page(&w, &a).await;
        asks(&w, 1).await;
        // Bob's asks come between alice's: hers are made 0, 1, 3 and 7
        // seconds after her first, and his the same after his.
        tokio::time::sleep(Duration::from_millis(500)).await;
        let mut page_bob = page(&w, &bob).await;
        asks(&w, 6).await;
        assert_eq!(asked_as(&w), [A, BOB, A, BOB, A, BOB]);

        w.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        w.industry.hints_answer_as(B, HintsAs::Open);
        w.industry.hints_answer_as(BOB, HintsAs::Open);
        tokio::time::sleep(secs(6)).await;
        assert_eq!(asked_as(&w)[6..], [A, B, BOB]);
        assert_eq!((me(&w, &a).await, me(&w, &b).await), (401, 200));
        // Alice's page on A ends with A, so she opens one on B. Bob's was
        // the last session used, and alice's stream still ends as hers:
        // the read for a hint on B's open is refused.
        let mut page_b = page(&w, &b).await;
        later(&w);
        assert_eq!(me(&w, &bob).await, 200);
        let before = said_in(&mut page_bob, Duration::from_millis(1)).await;
        assert_eq!(sign_ins(&before), 0, "{before:?}");
        w.industry.reads_end(B);
        w.industry.hint(Hint::Queue).await;
        told_to_sign_in(&mut page_b, secs(1)).await;
        not_told_to_sign_in(&mut page_bob, secs(20)).await;
        assert_eq!(me(&w, &b).await, 401);
        assert_eq!(me(&w, &bob).await, 200);
        assert_eq!(w.industry.hints_open(), 1);
        assert_eq!(asked_as(&w)[6..], [A, B, BOB]);
    });
}

/// How long after `over` ended A the ask made as B came, with B live.
async fn asked_as_b_after(over: Over) -> Duration {
    let (w, _cookies, _pages) = in_an_ask_with_b(HintsAs::Open).await;
    end_a(&w, over).await;
    let ended = Instant::now();
    tokio::time::sleep(secs(5)).await;
    assert_eq!(asked_as(&w), [A, B], "{over:?}");
    w.industry.hints_asks()[1]
        .at
        .saturating_duration_since(ended)
}

/// A hint says A is over, with B live: B is asked at once, with no wait as
/// after a drop.
#[test]
fn a_hint_that_the_session_is_over_asks_as_the_other_at_once() {
    limited(|| async {
        let after = asked_as_b_after(Over::Said).await;
        assert!(after < Duration::from_millis(100), "{after:?}");
    });
}

/// The same when the read that a hint asks for is refused.
#[test]
fn a_read_refused_for_a_hint_asks_as_the_other_at_once() {
    limited(|| async {
        let after = asked_as_b_after(Over::HintRead).await;
        assert!(after < Duration::from_millis(100), "{after:?}");
    });
}

/// Alice's stream open as A, hints every five seconds, never a lull of
/// fifteen; how many reads of the tickets there were.
async fn hints_every_five_seconds() -> (World, String, Live, usize) {
    let w = World::new();
    let a = sign_in(&w, A).await;
    let live = page(&w, &a).await;
    asks(&w, 1).await;
    for _ in 0..6 {
        tokio::time::sleep(secs(5)).await;
        w.industry.hint(Hint::Queue).await;
    }
    tokio::time::sleep(secs(1)).await;
    let read = w.industry.calls(&Ask::Tickets).len();
    assert_eq!(read, 7, "one as the stream opened, and one a hint");
    (w, a, live, read)
}

/// With hints that never leave a lull, the first after a sign-out is not
/// read: the stream is let go, and the page is told.
#[test]
fn the_first_hint_after_a_sign_out_is_not_read() {
    limited(|| async {
        let (w, a, mut live, read) = hints_every_five_seconds().await;
        said_in(&mut live, Duration::from_millis(1)).await;
        sign_out(&w, &a).await;
        tokio::time::sleep(secs(4)).await;
        w.industry.hint(Hint::Queue).await;
        let said = said_in(&mut live, secs(1)).await;
        assert_eq!(w.industry.calls(&Ask::Tickets).len(), read);
        assert_eq!(w.industry.hints_open(), 0);
        assert_eq!(sign_ins(&said), 1, "{said:?}");
        assert_eq!(asked_as(&w), [A]);
    });
}

/// The same once the last page has closed: the stream is let go, and the
/// next page has it asked for again.
#[test]
fn the_first_hint_after_the_last_page_closed_is_not_read() {
    limited(|| async {
        let (w, a, live, read) = hints_every_five_seconds().await;
        close(&w, live).await;
        tokio::time::sleep(secs(4)).await;
        w.industry.hint(Hint::Queue).await;
        tokio::time::sleep(secs(1)).await;
        assert_eq!(w.industry.calls(&Ask::Tickets).len(), read);
        assert_eq!(w.industry.hints_open(), 0);
        assert_eq!(asked_as(&w), [A]);
        let _again = page(&w, &a).await;
        asks(&w, 2).await;
        assert_eq!(asked_as(&w), [A, A]);
    });
}

/// The check that a page still listens comes every fifteen seconds of an
/// open, whatever else is said in it. The word that the stream is back,
/// ten seconds in, does not put it off.
#[test]
fn the_page_check_of_an_open_keeps_its_own_time() {
    limited(|| async {
        let w = World::new();
        let a = sign_in(&w, A).await;
        let live = page(&w, &a).await;
        asks(&w, 1).await;
        tokio::time::sleep(secs(9)).await;
        close(&w, live).await;
        tokio::time::sleep(secs(5)).await;
        assert_eq!(w.industry.hints_open(), 1, "fourteen seconds in");
        tokio::time::sleep(secs(2)).await;
        assert_eq!(w.industry.hints_open(), 0, "sixteen seconds in");
    });
}

/// Nor does a hint read eight seconds in put it off: the page closed after
/// it is found out fifteen seconds into the open, not fifteen after the
/// hint.
#[test]
fn the_page_check_of_an_open_is_not_put_off_by_a_hint() {
    limited(|| async {
        let w = World::new();
        let a = sign_in(&w, A).await;
        let live = page(&w, &a).await;
        asks(&w, 1).await;
        tokio::time::sleep(secs(8)).await;
        let read = w.industry.calls(&Ask::Tickets).len();
        w.industry.hint(Hint::Queue).await;
        tokio::time::sleep(secs(1)).await;
        assert_eq!(w.industry.calls(&Ask::Tickets).len(), read + 1, "the hint");
        close(&w, live).await;
        tokio::time::sleep(secs(5)).await;
        assert_eq!(w.industry.hints_open(), 1, "fourteen seconds in");
        tokio::time::sleep(secs(2)).await;
        assert_eq!(w.industry.hints_open(), 0, "sixteen seconds in");
    });
}

/// An open asked as a session that has signed out goes on while another
/// of the person's is live: its hints are still read.
#[test]
fn an_open_of_a_signed_out_session_goes_on_while_another_is_live() {
    limited(|| async {
        let (w, a, _live, read) = hints_every_five_seconds().await;
        let b = sign_in(&w, B).await;
        let _page_b = page(&w, &b).await;
        sign_out(&w, &a).await;
        w.industry.hint(Hint::Queue).await;
        tokio::time::sleep(secs(1)).await;
        assert_eq!(w.industry.calls(&Ask::Tickets).len(), read + 1);
        assert_eq!(w.industry.hints_open(), 1);
        assert_eq!(asked_as(&w), [A]);
    });
}

/// A page opened on an ask that industry holds, and closed again, ten
/// times: each ask is let go with its page, and so is what it held of the
/// app. Counted by the asks under way, not by how many were made.
#[test]
fn held_asks_of_closed_pages_do_not_add_up() {
    limited(|| async {
        let w = World::new();
        let a = sign_in(&w, A).await;
        w.industry.hints_answer_as(A, HintsAs::Held);
        let apps = Arc::strong_count(&w.app);
        for n in 1..=10 {
            let live = page(&w, &a).await;
            asks(&w, n).await;
            close(&w, live).await;
            tokio::time::sleep(secs(31)).await;
        }
        assert_eq!(asked_as(&w).len(), 10);
        assert_eq!(w.industry.hints_running(), 0);
        assert_eq!(Arc::strong_count(&w.app), apps);
    });
}
