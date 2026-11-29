//! Industry's stream at its port: the adapter that keeps it up, driven by
//! the words a shell may say. Each ask is made as the asker says then,
//! a word left over acts on nothing later, and a full channel stops
//! neither side for good.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use obeya_adapters::industry::link::Keeper;
use obeya_core::answers::Hint;
use obeya_core::outcomes::Down;
use obeya_port::industry::{Asker, Feed, Link, Said, Stream as _};
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::time::Instant;

use crate::common::{FakeIndustry, HintsAs};
use crate::stream_asker::limited;

const A: &str = "frame-alice";
const B: &str = "frame-alice-two";

/// Whoever the test says is to be asked as.
struct Now(Mutex<Option<&'static str>>);

impl Now {
    fn is(&self, session: Option<&'static str>) {
        *self.0.lock().unwrap() = session;
    }
}

impl Asker for Now {
    fn session(&self) -> Option<String> {
        self.0.lock().unwrap().map(str::to_owned)
    }
}

/// A stream kept up, asked as A until the test says otherwise.
struct Kept {
    industry: Arc<FakeIndustry>,
    now: Arc<Now>,
    feed: Feed,
}

impl Kept {
    /// Kept over an industry that answers an ask made as A with `answer`,
    /// and one made as B with a stream.
    async fn new(answer: HintsAs) -> Kept {
        let industry = Arc::new(FakeIndustry::default());
        industry.hints_answer_as(A, answer);
        industry.hints_answer_as(B, HintsAs::Open);
        let now = Arc::new(Now(Mutex::new(Some(A))));
        let keeper = Keeper::new(industry.clone());
        let feed = keeper.keep(now.clone(), "acme").await;
        Kept {
            industry,
            now,
            feed,
        }
    }

    /// What the stream does next. Nothing within a minute is a failure.
    async fn next(&mut self) -> Link {
        tokio::time::timeout(Duration::from_secs(60), self.feed.link.recv())
            .await
            .expect("nothing was said")
            .expect("the adapter is gone")
    }

    /// The stream opens next, asked as `who`; its hints.
    async fn opens(&mut self, who: &str) -> mpsc::Receiver<Hint> {
        match self.next().await {
            Link::Opened { hints, asked } => {
                assert_eq!(asked, who);
                hints
            }
            other => panic!("not an open: {}", name(&other)),
        }
    }

    /// The ask made as `who` is refused next.
    async fn refuses(&mut self, who: &str) {
        match self.next().await {
            Link::Refused { asked } => assert_eq!(asked, who),
            other => panic!("not a refusal: {}", name(&other)),
        }
    }

    /// Says `word`. A wait for room of a minute is a failure.
    async fn say(&self, word: Said) {
        tokio::time::timeout(Duration::from_secs(60), self.feed.said.send(word))
            .await
            .expect("no room for a word")
            .expect("the adapter is gone");
    }

    fn asks(&self) -> usize {
        self.industry.hints_asks().len()
    }

    /// Nothing is said, and nothing asked, for longer than the longest
    /// wait between asks.
    async fn quiet(&mut self) {
        let asks = self.asks();
        let quiet = Duration::from_secs(45);
        if let Ok(said) = tokio::time::timeout(quiet, self.feed.link.recv()).await {
            panic!("said {}", said.as_ref().map_or("nothing more", name));
        }
        assert_eq!(self.asks(), asks);
    }

    /// The open last heard goes on: unread it waits, read it becomes
    /// steady, and nothing more is asked.
    async fn stays_open(&mut self) {
        self.quiet().await;
        self.say(Said::Read).await;
        let read = Instant::now();
        let said = self.next().await;
        assert!(matches!(said, Link::Back), "{}", name(&said));
        assert!(read.elapsed() >= Duration::from_secs(10));
        self.quiet().await;
    }
}

fn name(link: &Link) -> &'static str {
    match link {
        Link::Opened { .. } => "Opened",
        Link::Refused { .. } => "Refused",
        Link::Nobody => "Nobody",
        Link::Out => "Out",
        Link::Back => "Back",
        Link::Ended(_) => "Ended",
    }
}

/// The session changes after an open became steady and before its end is
/// said, so nothing waits before the next ask, which is made as the new
/// session. A short open's wait changes nothing: it is the session as the
/// wait ends that counts.
#[test]
fn each_ask_is_made_as_the_asker_says_then() {
    limited(|| async {
        let mut k = Kept::new(HintsAs::Open).await;
        let first = k.opens(A).await;
        k.stays_open().await;
        k.now.is(Some(B));
        drop(first);
        let gone = Instant::now();
        k.say(Said::Gone).await;
        let _second = k.opens(B).await;
        assert_eq!(gone.elapsed(), Duration::ZERO);
        k.say(Said::Read).await;
        k.say(Said::Gone).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(k.asks(), 2, "in the wait");
        k.now.is(Some(A));
        let _third = k.opens(A).await;
    });
}

/// With nobody to ask as, nothing is asked until the word to, and a word
/// about an open is not that one.
#[test]
fn nobody_to_ask_as_asks_nothing_until_told_to() {
    limited(|| async {
        let mut k = Kept::new(HintsAs::Open).await;
        let _first = k.opens(A).await;
        k.say(Said::Read).await;
        k.now.is(None);
        k.say(Said::Gone).await;
        let said = k.next().await;
        assert!(matches!(said, Link::Nobody), "{}", name(&said));
        assert_eq!(k.asks(), 1);
        k.say(Said::Gone).await;
        k.say(Said::Read).await;
        k.now.is(Some(B));
        k.quiet().await;
        k.say(Said::Again).await;
        let _second = k.opens(B).await;
    });
}

/// An `Again` left after the word that ended an open skips no wait, and
/// ends no later open, whether the open it was left by was short or
/// steady.
#[test]
fn a_stale_again_ends_no_later_open_and_skips_no_wait() {
    limited(|| async {
        let mut k = Kept::new(HintsAs::Open).await;
        let _first = k.opens(A).await;
        k.say(Said::Read).await;
        k.say(Said::Gone).await;
        k.say(Said::Again).await;
        let gone = Instant::now();
        let _second = k.opens(A).await;
        assert_eq!(gone.elapsed().as_secs(), 1);
        k.stays_open().await;
        k.say(Said::Gone).await;
        k.say(Said::Again).await;
        let _third = k.opens(A).await;
        k.stays_open().await;
        assert_eq!(k.asks(), 3);
    });
}

/// Nor does it answer a later refusal, or a later `Nobody`: each waits for
/// a word of its own.
#[test]
fn a_stale_again_answers_nothing_later() {
    limited(|| async {
        let mut k = Kept::new(HintsAs::Open).await;
        let _first = k.opens(A).await;
        k.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        k.say(Said::Again).await;
        k.say(Said::Again).await;
        k.refuses(A).await;
        k.quiet().await;
        k.now.is(None);
        k.say(Said::Again).await;
        k.say(Said::Again).await;
        let said = k.next().await;
        assert!(matches!(said, Link::Nobody), "{}", name(&said));
        k.now.is(Some(B));
        k.quiet().await;
        k.say(Said::Again).await;
        k.say(Said::Again).await;
        let _second = k.opens(B).await;
        k.stays_open().await;
        assert_eq!(k.asks(), 3);
    });
}

/// A `Gone` left after the word that ended an open, or answered a refusal,
/// ends no later open, and answers no later refusal.
#[test]
fn a_stale_gone_ends_no_later_open_and_answers_nothing_later() {
    limited(|| async {
        let mut k = Kept::new(HintsAs::Open).await;
        let _first = k.opens(A).await;
        k.say(Said::Read).await;
        k.say(Said::Again).await;
        k.say(Said::Gone).await;
        let _second = k.opens(A).await;
        k.stays_open().await;
        k.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        k.say(Said::Again).await;
        k.say(Said::Gone).await;
        k.refuses(A).await;
        k.quiet().await;
        k.now.is(Some(B));
        k.say(Said::Again).await;
        k.say(Said::Gone).await;
        let _third = k.opens(B).await;
        k.stays_open().await;
        assert_eq!(k.asks(), 4);
    });
}

/// An open whose session is over is asked again at once, read or not, and
/// is no drop: a run of them is not told as out of reach, and the wait
/// after the next short open is still the first.
#[test]
fn an_open_ended_by_again_is_no_drop_and_waits_for_nothing() {
    limited(|| async {
        let mut k = Kept::new(HintsAs::Open).await;
        for n in 0..8 {
            let _open = k.opens(A).await;
            if n % 2 == 0 {
                k.say(Said::Read).await;
            }
            // Eight of these are 16 s, four times the time that a run of
            // drops may go on for.
            tokio::time::sleep(Duration::from_secs(2)).await;
            let over = Instant::now();
            k.say(Said::Again).await;
            while k.asks() < n + 2 {
                tokio::time::sleep(Duration::from_millis(1)).await;
                assert!(over.elapsed() < Duration::from_millis(100));
            }
        }
        let _short = k.opens(A).await;
        k.say(Said::Read).await;
        let gone = Instant::now();
        k.say(Said::Gone).await;
        let _next = k.opens(A).await;
        assert_eq!(gone.elapsed().as_secs(), 1);
    });
}

/// A steady open ends a run of drops, though its session's end is what
/// ends it: the next short open starts a run of its own, and is not told.
#[test]
fn a_steady_open_ended_by_again_still_ends_a_run_of_drops() {
    limited(|| async {
        let mut k = Kept::new(HintsAs::Open).await;
        let _short = k.opens(A).await;
        k.say(Said::Read).await;
        k.say(Said::Gone).await;
        let _steady = k.opens(A).await;
        k.stays_open().await;
        k.say(Said::Again).await;
        let _short = k.opens(A).await;
        k.say(Said::Read).await;
        k.say(Said::Gone).await;
        let _next = k.opens(A).await;
    });
}

/// The case closest to the two sides waiting on each other: the stream's
/// channel is full and the adapter waits for room in it, with a refusal to
/// say, while the shell has read nothing and filled the channel of words.
/// The shell reads on, the refusal comes, and its answer has room. None of
/// the words that filled the channel is taken as that answer.
#[test]
fn both_channels_full_at_once_still_go_on() {
    limited(|| async {
        let mut k = Kept::new(HintsAs::Down(Down::Unreachable)).await;
        let room = k.feed.link.max_capacity();
        let end = Instant::now() + Duration::from_secs(600);
        while k.feed.link.len() < room {
            assert!(Instant::now() < end, "{} said", k.feed.link.len());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        k.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        // Past the longest wait: the refusal has been heard, and waits.
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert_eq!(k.asks(), room + 1);
        assert_eq!(k.feed.link.len(), room);
        let mut words = 0;
        let full = loop {
            match k.feed.said.try_send(Said::Again) {
                Ok(()) => words += 1,
                Err(e) => break e,
            }
        };
        assert!(matches!(full, TrySendError::Full(_)), "{full:?}");
        assert_eq!(words, k.feed.said.max_capacity());
        assert_eq!((k.feed.link.len(), k.feed.said.capacity()), (room, 0));
        for _ in 0..room {
            let said = k.next().await;
            assert!(matches!(said, Link::Out), "{}", name(&said));
        }
        k.refuses(A).await;
        k.quiet().await;
        k.now.is(Some(B));
        k.say(Said::Again).await;
        let _open = k.opens(B).await;
        k.stays_open().await;
        assert_eq!(k.asks(), room + 2);
    });
}

/// Letting the feed go ends it all, also while the adapter waits for room
/// to say a refusal.
#[test]
fn a_feed_let_go_while_the_adapter_waits_for_room_asks_nothing_more() {
    limited(|| async {
        let k = Kept::new(HintsAs::Down(Down::Unreachable)).await;
        let room = k.feed.link.max_capacity();
        let end = Instant::now() + Duration::from_secs(600);
        while k.feed.link.len() < room {
            assert!(Instant::now() < end, "{} said", k.feed.link.len());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        k.industry.hints_answer_as(A, HintsAs::Down(Down::SignIn));
        tokio::time::sleep(Duration::from_secs(60)).await;
        let Kept {
            industry,
            now,
            feed,
        } = k;
        drop(feed);
        tokio::time::sleep(Duration::from_secs(120)).await;
        assert_eq!(industry.hints_asks().len(), room + 1);
        // The adapter's hold on the asker ends with it.
        assert_eq!(Arc::strong_count(&now), 1);
    });
}
