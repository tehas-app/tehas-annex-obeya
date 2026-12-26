//! What happens as the person's upstream ends, through the app: whether it
//! starts again, and whether their pages are told to sign in.
//!
//! The stream is played by the test, so it decides when an upstream ends
//! and can act in the gap after it: once the end is decided, and before
//! the app does anything about it. See `Play::at_the_end`.

use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::ThreadId;
use std::time::Duration;

use obeya::live::News;
use obeya::session::IDLE_MS;
use obeya_core::outcomes::Down;
use obeya_port::Fut;
use obeya_port::industry::{Asker, Feed, Link, Said, Stream};
use tokio::runtime::{Builder, Handle};
use tokio::sync::mpsc;

use crate::common::{Heard, HintsAs, World, own};
use crate::stream_asker::{A, B, limited, limited_on, me, page, secs, sign_in, sign_ins, sign_out};
use crate::web::{Live, connect, heard, hello, reaches, said_in, told};

/// Keeps no stream of its own: each feed asked for goes to the test.
struct Played(mpsc::UnboundedSender<Play>);

/// One feed the app holds, and the adapter's side of it.
struct Play {
    asker: Arc<dyn Asker>,
    link: mpsc::Sender<Link>,
    said: mpsc::Receiver<Said>,
    /// Waits for the feed's end, with the waker that acts in the gap.
    end: Option<Pin<Box<dyn Future<Output = ()> + Send>>>,
}

impl Stream for Played {
    fn keep<'a>(&'a self, asker: Arc<dyn Asker>, _factory: &'a str) -> Fut<'a, Feed> {
        let (link, from_link) = mpsc::channel(8);
        let (said, from_said) = mpsc::channel(8);
        let _ = self.0.send(Play {
            asker,
            link,
            said: from_said,
            end: None,
        });
        Box::pin(async move {
            Feed {
                link: from_link,
                said,
            }
        })
    }
}

/// A waker that acts once, the first time it is woken.
struct Act(Mutex<Option<Box<dyn FnOnce() + Send>>>);

impl Wake for Act {
    fn wake(self: Arc<Self>) {
        let act = self.0.lock().unwrap().take();
        if let Some(act) = act {
            act();
        }
    }
}

impl Play {
    async fn says(&self, link: Link) {
        assert!(self.link.send(link).await.is_ok(), "the feed is gone");
    }

    /// Does `act` in the gap. The upstream's feed is dropped as
    /// `chat::upstream` returns, with its end decided. That wakes
    /// whoever waits for the feed to close, there and then, on the same
    /// thread: the app takes the reach lock only after it. So the order
    /// is sure, on any runtime, with no wait.
    fn at_the_end(&mut self, act: impl FnOnce() + Send + 'static) {
        let link = self.link.clone();
        let mut end: Pin<Box<dyn Future<Output = ()> + Send>> =
            Box::pin(async move { link.closed().await });
        let waker = Waker::from(Arc::new(Act(Mutex::new(Some(Box::new(act))))));
        let polled = end.as_mut().poll(&mut Context::from_waker(&waker));
        assert!(polled.is_pending(), "the feed is gone");
        self.end = Some(end);
    }
}

/// What `f` comes to, with no wait: the fakes answer at once.
fn at_once<T>(f: impl Future<Output = T>) -> T {
    match pin!(f).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("it waited"),
    }
}

/// An Obeya whose stream the test plays, and the feeds it asks for.
fn played() -> (Arc<World>, mpsc::UnboundedReceiver<Play>) {
    let mut w = World::new();
    let (to, feeds) = mpsc::unbounded_channel();
    let mut app = Arc::try_unwrap(w.app).ok().expect("only this holds it");
    app.stream = Arc::new(Played(to));
    w.app = Arc::new(app);
    (Arc::new(w), feeds)
}

/// The next feed the app asks for. None within ten seconds is a failure.
async fn feed(feeds: &mut mpsc::UnboundedReceiver<Play>) -> Play {
    let next = tokio::time::timeout(secs(10), feeds.recv()).await;
    let kept = next.ok().flatten();
    kept.expect("no stream is kept for the person's page")
}

/// The app asks for no feed for longer than any wait of its own.
async fn no_feed(feeds: &mut mpsc::UnboundedReceiver<Play>) {
    let next = tokio::time::timeout(secs(60), feeds.recv()).await;
    assert!(next.is_err(), "a stream was kept again");
}

/// The page hears that industry is out of reach, said now by `play`, and
/// nothing about signing in before it. So its stream is the one `play`
/// feeds, and it was not told.
async fn fed_and_not_told(play: &Play, live: &mut Live) {
    play.says(Link::Out).await;
    let said = told(live, |e| e.event == "reach").await;
    assert_eq!(sign_ins(&said), 0, "{said:?}");
}

/// The page is told to sign in once, and its stream ends.
async fn told_once(live: &mut Live) {
    let mut said = told(live, |e| e.event == "signed_out").await;
    let (more, ended) = heard(live).await;
    said.extend(more);
    assert_eq!(sign_ins(&said), 1, "{said:?}");
    assert!(ended, "{said:?}");
}

/// Runs the race both on one thread, its clock paused, and on four.
fn on_both<F: Future<Output = ()> + 'static>(test: fn() -> F) {
    limited(test);
    let mut four = Builder::new_multi_thread();
    four.enable_all().worker_threads(4);
    limited_on(four, test);
}

type Slot = Arc<Mutex<Option<Live>>>;

fn taken(slot: &Slot) -> Live {
    let live = slot.lock().unwrap().take();
    live.expect("the gap came and went")
}

/// Alice signs in as B and opens a page, in the gap of `play`'s end.
fn b_comes_at_the_end(w: &Arc<World>, play: &mut Play) -> Slot {
    let slot = Slot::default();
    let (w, into) = (Arc::clone(w), Arc::clone(&slot));
    play.at_the_end(move || {
        let b = at_once(sign_in(&w, B));
        *into.lock().unwrap() = Some(at_once(connect(&w, &b)));
    });
    slot
}

/// Alice signed out with her page still open, so the upstream ends. In the
/// gap she signs in again and opens a page: that page gets the stream, and
/// is not told to sign in.
async fn in_the_gap() {
    let (w, mut feeds) = played();
    let a = sign_in(&w, A).await;
    let _page_a = page(&w, &a).await;
    let mut first = feed(&mut feeds).await;
    let slot = b_comes_at_the_end(&w, &mut first);
    sign_out(&w, &a).await;
    first.says(Link::Nobody).await;
    let second = feed(&mut feeds).await;
    assert_eq!(second.asker.session().as_deref(), Some(B));
    let mut page_b = taken(&slot);
    hello(&mut page_b).await;
    fed_and_not_told(&second, &mut page_b).await;
}

#[test]
fn a_page_opened_in_the_gap_gets_the_stream_and_is_not_told() {
    on_both(in_the_gap);
}

/// The same when the end is a session that industry refused.
async fn in_the_gap_of_a_refusal() {
    let (w, mut feeds) = played();
    let a = sign_in(&w, A).await;
    let _page_a = page(&w, &a).await;
    let mut first = feed(&mut feeds).await;
    let slot = b_comes_at_the_end(&w, &mut first);
    let asked = A.to_owned();
    first.says(Link::Refused { asked }).await;
    let second = feed(&mut feeds).await;
    let mut page_b = taken(&slot);
    hello(&mut page_b).await;
    fed_and_not_told(&second, &mut page_b).await;
    assert_eq!(me(&w, &a).await, 401);
}

#[test]
fn a_page_opened_in_the_gap_of_a_refusal_gets_the_stream_and_is_not_told() {
    on_both(in_the_gap_of_a_refusal);
}

/// B's page opened before the end. Its session is not live when the end is
/// decided, and is when the app looks: the one way to have that order with
/// no hook in the program is for the clock to step over the idle limit and
/// back. The page is not told, and gets the stream.
async fn opened_before_the_end() {
    let (w, mut feeds) = played();
    let b = sign_in(&w, B).await;
    let mut page_b = page(&w, &b).await;
    let mut first = feed(&mut feeds).await;
    let w2 = Arc::clone(&w);
    first.at_the_end(move || {
        w2.clock.fetch_sub(IDLE_MS, Ordering::SeqCst);
        // Read below, after all that was said as the end was decided.
        let mark = News::Opened { at: 0 };
        w2.app.hub.to_person(&own("alice"), "acme", mark);
    });
    w.clock.fetch_add(IDLE_MS, Ordering::SeqCst);
    first.says(Link::Nobody).await;
    let said = told(&mut page_b, |e| e.event == "hello").await;
    assert_eq!(sign_ins(&said), 0, "{said:?}");
    let second = feed(&mut feeds).await;
    fed_and_not_told(&second, &mut page_b).await;
    assert_eq!(me(&w, &b).await, 200);
}

#[test]
fn a_page_opened_before_the_end_gets_the_stream_and_is_not_told() {
    on_both(opened_before_the_end);
}

/// Industry was out of reach when the upstream ended. The page opened in
/// the gap is told so, and told it is back once the new stream is steady.
async fn out_of_reach_then_back() {
    let (w, mut feeds) = played();
    let a = sign_in(&w, A).await;
    let mut page_a = page(&w, &a).await;
    let mut first = feed(&mut feeds).await;
    fed_and_not_told(&first, &mut page_a).await;
    let slot = b_comes_at_the_end(&w, &mut first);
    sign_out(&w, &a).await;
    first.says(Link::Nobody).await;
    let second = feed(&mut feeds).await;
    let mut page_b = taken(&slot);
    hello(&mut page_b).await;
    let away = told(&mut page_b, |e| e.event == "reach").await;
    assert_ne!(reaches(&away), [""], "{away:?}");
    second.says(Link::Back).await;
    let back = told(&mut page_b, |e| e.event == "reach").await;
    assert_eq!(reaches(&back), [""], "{back:?}");
    assert_eq!(sign_ins(&away) + sign_ins(&back), 0);
}

#[test]
fn a_page_told_out_of_reach_in_the_gap_is_told_it_is_back() {
    on_both(out_of_reach_then_back);
}

/// An end for good drops what was known of industry's reach: a page opened
/// after it is told nothing of it.
#[test]
fn a_real_end_drops_the_reach_state() {
    limited(|| async {
        let (w, mut feeds) = played();
        let a = sign_in(&w, A).await;
        let mut page_a = page(&w, &a).await;
        let first = feed(&mut feeds).await;
        fed_and_not_told(&first, &mut page_a).await;
        sign_out(&w, &a).await;
        first.says(Link::Nobody).await;
        told_once(&mut page_a).await;
        let b = sign_in(&w, B).await;
        let mut page_b = page(&w, &b).await;
        let _second = feed(&mut feeds).await;
        let said = said_in(&mut page_b, secs(5)).await;
        assert!(reaches(&said).is_empty(), "{said:?}");
    });
}

/// Nobody is signed in any more: each page of the person's is told once,
/// and nothing is kept again until somebody signs in.
#[test]
fn with_no_live_session_each_page_is_told_once() {
    limited(|| async {
        let (w, mut feeds) = played();
        let a = sign_in(&w, A).await;
        let mut one = page(&w, &a).await;
        let mut two = page(&w, &a).await;
        let first = feed(&mut feeds).await;
        sign_out(&w, &a).await;
        first.says(Link::Nobody).await;
        told_once(&mut one).await;
        told_once(&mut two).await;
        no_feed(&mut feeds).await;
        let b = sign_in(&w, B).await;
        let _page_b = page(&w, &b).await;
        let second = feed(&mut feeds).await;
        assert_eq!(second.asker.session().as_deref(), Some(B));
    });
}

/// A live session with no page listening is nobody's stream: the upstream
/// ends, and the next page starts its own and is told nothing.
#[test]
fn a_live_session_with_no_page_ends_and_tells_nobody() {
    limited(|| async {
        let (w, mut feeds) = played();
        let a = sign_in(&w, A).await;
        let live = page(&w, &a).await;
        let mut first = feed(&mut feeds).await;
        drop(live);
        let nudge = News::Opened { at: 0 };
        w.app.hub.to_person(&own("alice"), "acme", nudge);
        tokio::time::sleep(Duration::from_millis(1)).await;
        sign_out(&w, &a).await;
        assert_eq!(first.asker.session(), None);
        let cookie = Arc::new(Mutex::new(None));
        let (w2, into) = (Arc::clone(&w), Arc::clone(&cookie));
        first.at_the_end(move || {
            *into.lock().unwrap() = Some(at_once(sign_in(&w2, B)));
        });
        // An open looks for a session alone, so this end is one of nobody
        // signed in, whether or not a page listens.
        let (_hints, hints) = mpsc::channel(1);
        let asked = A.to_owned();
        first.says(Link::Opened { hints, asked }).await;
        no_feed(&mut feeds).await;
        let b = cookie.lock().unwrap().take().expect("the gap came");
        let mut page_b = page(&w, &b).await;
        let second = feed(&mut feeds).await;
        fed_and_not_told(&second, &mut page_b).await;
    });
}

/// The fixture's one session is always live: refused, its page is told
/// once, and the stream is never kept again.
#[test]
fn the_fixture_tells_its_page_and_never_starts_again() {
    limited(|| async {
        let mut w = World::new();
        let (to, mut feeds) = mpsc::unbounded_channel();
        let mut app = Arc::try_unwrap(w.app).ok().expect("only this holds it");
        app.stream = Arc::new(Played(to));
        let sample = Arc::new(obeya::fixture::World::new());
        w.app = Arc::new(app.with_fixture(sample, Duration::ZERO));
        let mut live = page(&w, "").await;
        let first = feed(&mut feeds).await;
        let asked = "fixture".to_owned();
        first.says(Link::Refused { asked }).await;
        told_once(&mut live).await;
        no_feed(&mut feeds).await;
    });
}

/// Industry says alice may not read the factory while she is signed in and
/// has a page open: that page's stream ends, untold, and industry's is not
/// asked for again.
#[test]
fn a_person_who_may_not_read_is_never_started_again() {
    limited(|| async {
        let w = World::new();
        let a = sign_in(&w, A).await;
        w.industry
            .hints_answer_as(A, HintsAs::Down(Down::NotReader));
        let mut live = page(&w, &a).await;
        let (said, ended) = heard(&mut live).await;
        assert!(ended, "{said:?}");
        assert_eq!(sign_ins(&said), 0, "{said:?}");
        tokio::time::sleep(secs(120)).await;
        assert_eq!(w.industry.hints_asks().len(), 1);
        assert_eq!(me(&w, &a).await, 200);
    });
}

/// A session is refused and appears again in the gap, twenty times. Each
/// start needed a sign-in of its own, though all of them hold the same
/// session of industry's. With no more sign-ins the last refusal ends it,
/// and the pages are told, once.
async fn sign_ins_that_are_refused() {
    let (w, mut feeds) = played();
    let a = sign_in(&w, A).await;
    let mut live = page(&w, &a).await;
    let mut play = feed(&mut feeds).await;
    for _ in 0..20 {
        let w2 = Arc::clone(&w);
        play.at_the_end(move || {
            at_once(sign_in(&w2, A));
        });
        let asked = play.asker.session().expect("signed in");
        play.says(Link::Refused { asked }).await;
        play = feed(&mut feeds).await;
    }
    let asked = play.asker.session().expect("signed in");
    play.says(Link::Refused { asked }).await;
    told_once(&mut live).await;
    let again = tokio::time::timeout(secs(1), feeds.recv()).await;
    assert!(again.is_err(), "started again with no sign-in");
}

#[test]
fn each_start_after_a_refusal_needs_a_sign_in() {
    on_both(sign_ins_that_are_refused);
}

/// The same for quick sign-outs: each start needed the sign-in that came
/// in the gap, and the last sign-out ends it.
async fn sign_ins_and_outs() {
    let (w, mut feeds) = played();
    let mut cookie = sign_in(&w, A).await;
    let mut live = page(&w, &cookie).await;
    let mut play = feed(&mut feeds).await;
    for _ in 0..20 {
        let next = Arc::new(Mutex::new(None));
        let (w2, into) = (Arc::clone(&w), Arc::clone(&next));
        play.at_the_end(move || {
            *into.lock().unwrap() = Some(at_once(sign_in(&w2, B)));
        });
        sign_out(&w, &cookie).await;
        play.says(Link::Nobody).await;
        play = feed(&mut feeds).await;
        cookie = next.lock().unwrap().take().expect("the gap came");
    }
    sign_out(&w, &cookie).await;
    play.says(Link::Nobody).await;
    told_once(&mut live).await;
    let again = tokio::time::timeout(secs(1), feeds.recv()).await;
    assert!(again.is_err(), "started again with no sign-in");
}

#[test]
fn each_start_after_a_sign_out_needs_a_sign_in() {
    on_both(sign_ins_and_outs);
}

/// A session of the same name as the refused one appears between the
/// refusal and the look for another, so it is there when the end is
/// decided. It did not exist when the refused one was ended, and each
/// start still needs a sign-in: with no more, it ends.
#[test]
fn a_sign_in_between_the_refusal_and_the_look_starts_one_stream() {
    limited(|| async {
        let (w, mut feeds) = played();
        let mut w = Arc::try_unwrap(w).ok().expect("only this holds it");
        // Read as `session_of` looks, so a sign-in put here comes after
        // the refused session was ended.
        let sign_in_now = Arc::new(AtomicBool::new(false));
        let app = Arc::try_unwrap(w.app).ok().expect("only this holds it");
        let (on, sessions) = (Arc::clone(&sign_in_now), Arc::clone(&app.sessions));
        let clock = Arc::clone(&w.clock);
        w.app = Arc::new(app.with_clock(move || {
            let now = clock.load(Ordering::SeqCst);
            if on.swap(false, Ordering::SeqCst) {
                let from = obeya::random::System;
                sessions.start(&from, &own("alice"), A, now).unwrap();
            }
            now
        }));
        let a = sign_in(&w, A).await;
        let mut live = page(&w, &a).await;
        let mut play = feed(&mut feeds).await;
        for _ in 0..20 {
            sign_in_now.store(true, Ordering::SeqCst);
            let asked = A.to_owned();
            play.says(Link::Refused { asked }).await;
            play = feed(&mut feeds).await;
        }
        let asked = A.to_owned();
        play.says(Link::Refused { asked }).await;
        // Its own session ended with the first refusal, so the page may
        // hear that from its own check instead. It is told once all the
        // same.
        told_once(&mut live).await;
        no_feed(&mut feeds).await;
    });
}

/// Pages that close and open again in the gap: each start needed a page
/// opened after the check that found none, and with no more it ends.
#[test]
fn each_start_after_the_last_page_closed_needs_a_page() {
    limited(|| async {
        let (w, mut feeds) = played();
        let a = sign_in(&w, A).await;
        let mut live = page(&w, &a).await;
        let mut play = feed(&mut feeds).await;
        for _ in 0..20 {
            drop(live);
            let nudge = News::Opened { at: 0 };
            w.app.hub.to_person(&own("alice"), "acme", nudge);
            tokio::time::sleep(Duration::from_millis(1)).await;
            let slot = Slot::default();
            let (w2, a2, into) = (Arc::clone(&w), a.clone(), Arc::clone(&slot));
            play.at_the_end(move || {
                *into.lock().unwrap() = Some(at_once(connect(&w2, &a2)));
            });
            play.says(Link::Nobody).await;
            play = feed(&mut feeds).await;
            live = taken(&slot);
            hello(&mut live).await;
        }
        drop(live);
        let nudge = News::Opened { at: 0 };
        w.app.hub.to_person(&own("alice"), "acme", nudge);
        tokio::time::sleep(Duration::from_millis(1)).await;
        play.says(Link::Nobody).await;
        no_feed(&mut feeds).await;
    });
}

/// The adapter found nobody to ask as, and by the time it says so someone
/// is signed in with a page open: the word is to ask again, on the same
/// feed, and the page is not told.
#[test]
fn nobody_to_ask_as_with_someone_signed_in_since_asks_again() {
    limited(|| async {
        let (w, mut feeds) = played();
        let a = sign_in(&w, A).await;
        let mut live = page(&w, &a).await;
        let mut first = feed(&mut feeds).await;
        first.says(Link::Nobody).await;
        let word = tokio::time::timeout(secs(10), first.said.recv()).await;
        assert!(matches!(word, Ok(Some(Said::Again))), "{word:?}");
        let said: Vec<Heard> = said_in(&mut live, secs(20)).await;
        assert_eq!(sign_ins(&said), 0, "{said:?}");
        assert!(feeds.try_recv().is_err(), "started again");
    });
}

/// How many of `marks` events the fixture's page hears, when they are put
/// in its queue in the gap of an end, before the app tells it. Nothing
/// else runs on this one thread until the app has told it.
async fn marks_heard(marks: usize) -> usize {
    let mut w = World::new();
    let (to, mut feeds) = mpsc::unbounded_channel();
    let mut app = Arc::try_unwrap(w.app).ok().expect("only this holds it");
    app.stream = Arc::new(Played(to));
    let sample = Arc::new(obeya::fixture::World::new());
    w.app = Arc::new(app.with_fixture(sample, Duration::ZERO));
    let mut live = page(&w, "").await;
    let mut first = feed(&mut feeds).await;
    let app = Arc::clone(&w.app);
    first.at_the_end(move || {
        for _ in 0..marks {
            let mark = News::Opened { at: 0 };
            app.hub.to_person(&own("alice"), "acme", mark);
        }
    });
    let asked = "fixture".to_owned();
    first.says(Link::Refused { asked }).await;
    let said = told(&mut live, |e| e.event == "signed_out").await;
    assert_eq!(sign_ins(&said), 1, "{said:?}");
    said.iter().filter(|e| e.event == "hello").count()
}

/// The app tells a page of an end once. A page stops at the first such
/// message, so a second would show only in the room it takes: a page's
/// queue holds 256 events, and drops the oldest past that. With 255 in it,
/// one message fills it, and the page hears them all. With 256 the page
/// loses one, which shows that the queue was full.
#[test]
fn a_page_is_sent_one_message_for_an_end() {
    limited(|| async {
        assert_eq!(marks_heard(255).await, 255);
        assert_eq!(marks_heard(256).await, 255);
    });
}

/// In the gap of alice's end, bob signs in and opens a page. The look is
/// for alice's sessions alone, so bob's does not start hers again: she is
/// told, and his page has a stream of its own, asked as him.
async fn another_person_in_the_gap() {
    let (w, mut feeds) = played();
    let a = sign_in(&w, A).await;
    let mut page_a = page(&w, &a).await;
    let mut first = feed(&mut feeds).await;
    let slot = Slot::default();
    let (w2, into) = (Arc::clone(&w), Arc::clone(&slot));
    first.at_the_end(move || {
        let bob = at_once(w2.sign_in("bob"));
        *into.lock().unwrap() = Some(at_once(connect(&w2, &bob)));
    });
    sign_out(&w, &a).await;
    first.says(Link::Nobody).await;
    let next = feed(&mut feeds).await;
    let asked = next.asker.session();
    assert_eq!(asked.as_deref(), Some("frame-bob"), "alice's started again");
    let more = tokio::time::timeout(secs(1), feeds.recv()).await;
    assert!(more.is_err(), "alice's stream started again for bob");
    told_once(&mut page_a).await;
    let mut page_bob = taken(&slot);
    hello(&mut page_bob).await;
    fed_and_not_told(&next, &mut page_bob).await;
}

#[test]
fn another_persons_sign_in_in_the_gap_starts_nothing_of_alices() {
    on_both(another_person_in_the_gap);
}

/// What the app's clock does once, the next time it is read on the thread
/// that armed it. Armed in the gap of an end, on the upstream's own
/// thread, that read is the look for a live session, inside the one hold
/// of the reach lock. The act is given the time, and says what the look
/// reads.
#[derive(Default)]
struct Look(Mutex<Option<(ThreadId, Reads)>>);

/// What the look reads, from the time.
type Reads = Box<dyn FnOnce(i64) -> i64 + Send>;

impl Look {
    fn arm(&self, act: impl FnOnce(i64) -> i64 + Send + 'static) {
        let here = std::thread::current().id();
        *self.0.lock().unwrap() = Some((here, Box::new(act)));
    }

    fn read(&self, now: i64) -> i64 {
        let here = std::thread::current().id();
        let act = {
            let mut armed = self.0.lock().unwrap();
            match armed.as_ref() {
                Some((on, _)) if *on == here => armed.take(),
                _ => None,
            }
        };
        match act {
            Some((_, act)) => act(now),
            None => now,
        }
    }
}

/// As `played`, with a clock that `Look` can act in.
fn played_with_a_look() -> (Arc<World>, mpsc::UnboundedReceiver<Play>, Arc<Look>) {
    let (w, feeds) = played();
    let mut w = Arc::try_unwrap(w).ok().expect("only this holds it");
    let app = Arc::try_unwrap(w.app).ok().expect("only this holds it");
    let look = Arc::new(Look::default());
    let (clock, at) = (Arc::clone(&w.clock), Arc::clone(&look));
    w.app = Arc::new(app.with_clock(move || at.read(clock.load(Ordering::SeqCst))));
    (Arc::new(w), feeds, look)
}

/// How long a page that connects during the look is given to get in
/// before the look goes on. It cannot get in while the look holds the
/// reach lock, so the time passes in full on each run.
const IN_THE_LOOK: Duration = Duration::from_secs(1);

/// The look for a live session is inside the one hold of the reach lock:
/// a page of the person's that connects during it, on another thread,
/// gets in only once the hold is over. This look finds nobody live, so
/// the page that listened already is told, and the new page, which came
/// after the telling, is not, and gets the next stream.
async fn a_page_in_the_look() {
    let (w, mut feeds, look) = played_with_a_look();
    let a = sign_in(&w, A).await;
    let mut page_a = page(&w, &a).await;
    let mut first = feed(&mut feeds).await;
    sign_out(&w, &a).await;
    let got_in: Arc<Mutex<Option<bool>>> = Arc::default();
    let slot = Slot::default();
    let (connected, came) = std::sync::mpsc::channel();
    let handle = Handle::current();
    let (w2, at, into, page_in) = (
        Arc::clone(&w),
        Arc::clone(&look),
        Arc::clone(&got_in),
        Arc::clone(&slot),
    );
    first.at_the_end(move || {
        let b = at_once(sign_in(&w2, B));
        at.arm(move |now| {
            let (got, gets) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _runtime = handle.enter();
                *page_in.lock().unwrap() = Some(at_once(connect(&w2, &b)));
                let _ = got.send(());
                let _ = connected.send(());
            });
            *into.lock().unwrap() = Some(gets.recv_timeout(IN_THE_LOOK).is_ok());
            // B signed in a moment ago, and is not live at the look.
            now + IDLE_MS
        });
    });
    first.says(Link::Nobody).await;
    // A blocking wait, so the paused clock does not run on past it.
    let wait = tokio::task::spawn_blocking(move || came.recv_timeout(secs(10)));
    let came = wait.await.unwrap();
    let got_in = *got_in.lock().unwrap();
    assert_eq!(got_in, Some(false), "true: in during the look; none: none");
    assert!(came.is_ok(), "the page never got in");
    told_once(&mut page_a).await;
    let mut page_b = taken(&slot);
    hello(&mut page_b).await;
    let second = feed(&mut feeds).await;
    assert_eq!(second.asker.session().as_deref(), Some(B));
    fed_and_not_told(&second, &mut page_b).await;
}

#[test]
fn a_page_that_connects_during_the_look_gets_in_after_the_hold() {
    on_both(a_page_in_the_look);
}

/// The pages are counted inside the one hold, after the look. The look
/// here finds B live, signed in in the gap, and during it the person's
/// only page closes. Counted after the look, no page listens: the upstream
/// ends, and nobody is told. Counted before, it would start again for no
/// page. On four threads only: the page's own task has to end on another
/// thread while the look waits for it.
#[test]
fn the_pages_are_counted_after_the_look() {
    let mut four = Builder::new_multi_thread();
    four.enable_all().worker_threads(4);
    limited_on(four, || async {
        let (w, mut feeds, look) = played_with_a_look();
        let a = sign_in(&w, A).await;
        let page_a: Slot = Arc::new(Mutex::new(Some(page(&w, &a).await)));
        let mut first = feed(&mut feeds).await;
        sign_out(&w, &a).await;
        let let_go: Arc<Mutex<Option<bool>>> = Arc::default();
        let cookie: Arc<Mutex<Option<String>>> = Arc::default();
        let handle = Handle::current();
        let (w2, at, into, b_into) = (
            Arc::clone(&w),
            Arc::clone(&look),
            Arc::clone(&let_go),
            Arc::clone(&cookie),
        );
        first.at_the_end(move || {
            *b_into.lock().unwrap() = Some(at_once(sign_in(&w2, B)));
            at.arm(move |now| {
                let apps = Arc::strong_count(&w2.app);
                let tasks = handle.metrics().num_alive_tasks();
                drop(page_a.lock().unwrap().take());
                // Woken from a thread of its own, so that another worker
                // runs the page's task, not this one, which waits here.
                let w3 = Arc::clone(&w2);
                let nudge = std::thread::spawn(move || {
                    let mark = News::Opened { at: 0 };
                    w3.app.hub.to_person(&own("alice"), "acme", mark);
                });
                nudge.join().unwrap();
                // Its task has ended, and let go of all it held, the
                // page's place among the listeners too, once the runtime
                // counts it gone.
                let end = std::time::Instant::now() + secs(10);
                let ended = loop {
                    let ended = Arc::strong_count(&w2.app) < apps
                        && handle.metrics().num_alive_tasks() < tasks;
                    if ended || std::time::Instant::now() > end {
                        break ended;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                };
                *into.lock().unwrap() = Some(ended);
                now
            });
        });
        // The page's task and the upstream's each hold the app once.
        let apps = Arc::strong_count(&w.app);
        first.says(Link::Nobody).await;
        let next = tokio::time::timeout(secs(10), async {
            loop {
                if let Ok(play) = feeds.try_recv() {
                    return Some(play);
                }
                if Arc::strong_count(&w.app) <= apps - 2 {
                    return None;
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await;
        let let_go = *let_go.lock().unwrap();
        assert_eq!(let_go, Some(true), "the page's task went on in the look");
        let next = next.expect("the upstream neither ended nor started again");
        assert!(next.is_none(), "it started again with no page listening");
        let b = cookie.lock().unwrap().take().expect("the gap came");
        let mut page_b = page(&w, &b).await;
        let second = feed(&mut feeds).await;
        assert_eq!(second.asker.session().as_deref(), Some(B));
        fed_and_not_told(&second, &mut page_b).await;
    });
}

/// A stream started again in the gap keeps its place: a page opened after
/// it finds it running, and no second stream is kept for the person.
#[test]
fn a_stream_started_again_is_the_one_a_later_page_finds() {
    limited(|| async {
        let (w, mut feeds) = played();
        let a = sign_in(&w, A).await;
        let _page_a = page(&w, &a).await;
        let mut first = feed(&mut feeds).await;
        let slot = b_comes_at_the_end(&w, &mut first);
        sign_out(&w, &a).await;
        first.says(Link::Nobody).await;
        let second = feed(&mut feeds).await;
        assert_eq!(second.asker.session().as_deref(), Some(B));
        let mut page_b = taken(&slot);
        hello(&mut page_b).await;
        let c = sign_in(&w, B).await;
        let mut later = page(&w, &c).await;
        no_feed(&mut feeds).await;
        fed_and_not_told(&second, &mut later).await;
    });
}

/// An end for good with a live session and no page listening also drops
/// what was known of industry's reach: a page opened after it is told
/// nothing of it.
#[test]
fn a_real_end_with_a_live_session_and_no_page_drops_the_reach_state() {
    limited(|| async {
        let (w, mut feeds) = played();
        let a = sign_in(&w, A).await;
        let mut live = page(&w, &a).await;
        let mut first = feed(&mut feeds).await;
        fed_and_not_told(&first, &mut live).await;
        drop(live);
        let nudge = News::Opened { at: 0 };
        w.app.hub.to_person(&own("alice"), "acme", nudge);
        tokio::time::sleep(Duration::from_millis(1)).await;
        sign_out(&w, &a).await;
        let cookie = Arc::new(Mutex::new(None));
        let (w2, into) = (Arc::clone(&w), Arc::clone(&cookie));
        first.at_the_end(move || {
            *into.lock().unwrap() = Some(at_once(sign_in(&w2, B)));
        });
        // An open looks for a session alone, so this end is one of nobody
        // signed in, with no page listening. B is live at the look.
        let (_hints, hints) = mpsc::channel(1);
        let asked = A.to_owned();
        first.says(Link::Opened { hints, asked }).await;
        no_feed(&mut feeds).await;
        let b = cookie.lock().unwrap().take().expect("the gap came");
        let mut page_b = page(&w, &b).await;
        let _second = feed(&mut feeds).await;
        let said = said_in(&mut page_b, secs(5)).await;
        assert!(reaches(&said).is_empty(), "{said:?}");
    });
}
