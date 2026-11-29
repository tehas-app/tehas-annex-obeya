//! The person's stream of hints from industry, kept up: the retries, the
//! waits and the time limits of industry's stream (R6) are a policy here,
//! not in the shell. The policy is the one that stream has always kept
//! (OB-68, OB-98): after an ask that finds industry out of reach or
//! unheard, the wait is twice the last, to a longest wait; an ask industry
//! takes and never answers is out of reach once the hang has passed; an
//! open counts as back only once it has stayed for the steady time, and a
//! run of opens that each drop before that is out of reach once it has
//! gone on for the hang, as `decide::reach` says. The shell consumes what
//! the stream says, reads each open's hints itself, and speaks of each open
//! as it reads it.
//!
//! No session is kept here: each ask is made as the `Asker` says at that
//! moment. An ask is refused when industry says its session is over.
//! That is no failure to reach industry, so it leaves the waits and the
//! run of short opens as they are.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;

use obeya_core::decide::reach::Drops;
use obeya_core::outcomes::Down;
use obeya_port::Fut;
use obeya_port::industry::{Asker, Feed, Industry, Link, On, Said, Stream};

/// The first wait before industry's stream is asked again.
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// The longest a wait may grow to, however long the outage.
const LONGEST: Duration = Duration::from_secs(30);
/// How long an ask of industry's stream may go unanswered before the
/// pages are told it is out of reach. Longer than the first wait, so
/// industry slow but well does not flicker the note.
const HANG: Duration = Duration::from_secs(4);
/// How long industry's stream must stay open before it counts as back:
/// the pages are told so and the waits begin again. One that opens and
/// drops before that is asked again after the waits, and a run of such
/// ones is told as out of reach once it has gone on for `HANG`
/// (`decide::reach`).
const STEADY: Duration = Duration::from_secs(10);
/// How far ahead of the other side either may run before it waits. The
/// shell never does. `put` empties its words before each thing that waits
/// for one, and the shell has at most two words for each: an open's `Read`
/// and the one that ends it. So it always has room, goes on to read what
/// the stream says, and this side's own wait for room ends.
const AHEAD: usize = 8;

/// Industry's stream, kept up over any industry: composed above the one
/// that asks, so the asks follow the policy whoever answers them.
pub struct Keeper {
    inner: Arc<dyn Industry>,
}

impl Keeper {
    /// The stream of industry as `inner` answers it, kept up.
    pub fn new(inner: Arc<dyn Industry>) -> Keeper {
        Keeper { inner }
    }
}

impl Stream for Keeper {
    fn keep<'a>(&'a self, asker: Arc<dyn Asker>, factory: &'a str) -> Fut<'a, Feed> {
        Box::pin(async move {
            let (link_tx, link) = mpsc::channel(AHEAD);
            let (said_tx, said) = mpsc::channel(AHEAD);
            tokio::spawn(keep_up(
                Arc::clone(&self.inner),
                asker,
                factory.to_owned(),
                link_tx,
                said,
            ));
            Feed {
                link,
                said: said_tx,
            }
        })
    }
}

/// The policy of one feed: ask industry's stream, hand each open to the
/// shell undivided, and follow the waits between asks until the shell
/// lets the feed go.
async fn keep_up(
    inner: Arc<dyn Industry>,
    asker: Arc<dyn Asker>,
    factory: String,
    link: mpsc::Sender<Link>,
    mut said: mpsc::Receiver<Said>,
) {
    let mut backoff = FIRST_WAIT;
    let mut drops = Drops::default();
    let start = tokio::time::Instant::now();
    loop {
        // A shell that has let the feed go is heard here, before the ask
        // rather than after it.
        if link.is_closed() {
            return;
        }
        // Looked up for each ask, after every wait, so none is made as a
        // session that was the person's only before it.
        let Some(asked) = asker.session() else {
            if !put(&link, &mut said, Link::Nobody).await || !again(&mut said).await {
                return;
            }
            continue;
        };
        // An ask that hangs, as when industry takes the connection and never
        // answers, is told as out of reach once `HANG` has passed. The ask
        // borrows who it asks as only while it is in flight.
        let answered = while_held(&link, async {
            let on = On {
                session: &asked,
                factory: &factory,
            };
            let ask = inner.hints(on);
            tokio::pin!(ask);
            tokio::select! {
                a = &mut ask => a,
                () = tokio::time::sleep(HANG) => {
                    let _ = link.send(Link::Out).await;
                    ask.await
                }
            }
        });
        let Some(answered) = answered.await else {
            return;
        };
        match answered {
            // Only this session is over: the shell ends it, and says
            // whether there is another to ask as.
            Err(Down::SignIn) => {
                if !put(&link, &mut said, Link::Refused { asked }).await || !again(&mut said).await
                {
                    return;
                }
            }
            // This is about the person, whichever session asks: the shell
            // forgets the standing, and nothing is asked again.
            Err(Down::NotReader) => {
                let _ = link.send(Link::NotReader).await;
                return;
            }
            Err(Down::Unreachable | Down::Unheard) => {
                if link.send(Link::Out).await.is_err() {
                    return;
                }
                let wait = tokio::time::sleep(backoff);
                if while_held(&link, wait).await.is_none() {
                    return;
                }
                backoff = (backoff * 2).min(LONGEST);
            }
            Ok(hints) => {
                if !put(&link, &mut said, Link::Opened { hints, asked }).await {
                    return;
                }
                // The steady time and the run of short ones start when the
                // shell says it has read the open, so a slow read before it
                // cannot make a short one steady to one and not the other.
                let opened = match said.recv().await {
                    Some(Said::Read) => start.elapsed(),
                    // The read was refused, so the open was never read.
                    Some(Said::Again) => continue,
                    Some(Said::Gone) | None => return,
                };
                let steady = tokio::time::sleep(STEADY);
                tokio::pin!(steady);
                let mut settled = false;
                let dropped = loop {
                    tokio::select! {
                        // The steady time first: once it has passed, as
                        // while a hint was read, it is told before a drop.
                        biased;
                        () = &mut steady, if !settled => {
                            settled = true;
                            backoff = FIRST_WAIT;
                            if link.send(Link::Back).await.is_err() {
                                return;
                            }
                        }
                        w = said.recv() => match w {
                            Some(Said::Gone) => break true,
                            Some(Said::Again) => break false,
                            Some(Said::Read) => {}
                            None => return,
                        },
                        // The words end with the feed only while nothing
                        // else keeps a sender of them: a guard.
                        () = link.closed() => return,
                    }
                };
                // A session's end is no drop. A steady open still ends the
                // run, however it ends itself, as it began the waits again.
                if dropped || settled {
                    drops = drops.after(opened, start.elapsed(), STEADY);
                }
                if dropped && !settled {
                    let wait = rest(&link, &drops, backoff, start);
                    if while_held(&link, wait).await.is_none() {
                        return;
                    }
                    backoff = (backoff * 2).min(LONGEST);
                }
            }
        }
    }
}

/// What `wait` comes to, or none as soon as the shell lets the feed go:
/// `wait` is then dropped, and an ask in it with it. Every wait here that
/// the feed's end does not end by itself goes through this. Room to say
/// something and the shell's words do end with the feed. `wait` is looked
/// at first, so an ask is always made once it is begun: the check before
/// it is what keeps one from being made for a feed let go.
async fn while_held<T>(link: &mpsc::Sender<Link>, wait: impl Future<Output = T>) -> Option<T> {
    tokio::select! {
        biased;
        done = wait => Some(done),
        () = link.closed() => None,
    }
}

/// Says something the shell is to answer; false once it has let the feed
/// go. Nothing waits between taking the words already there and saying it,
/// so each of those was about something earlier, and is never taken for an
/// answer to this.
async fn put(link: &mpsc::Sender<Link>, said: &mut mpsc::Receiver<Said>, event: Link) -> bool {
    let Ok(room) = link.reserve().await else {
        return false;
    };
    while said.try_recv().is_ok() {}
    room.send(event);
    true
}

/// Waits for the shell to say to ask again; false once it has let the feed
/// go.
async fn again(said: &mut mpsc::Receiver<Said>) -> bool {
    loop {
        match said.recv().await {
            Some(Said::Again) => return true,
            Some(Said::Read | Said::Gone) => {}
            None => return false,
        }
    }
}

/// The wait of `wait` before industry's stream is asked again. A run of
/// short connections that falls `due` before it ends is told as out of
/// reach then, as one already due is at once.
async fn rest(
    link: &mpsc::Sender<Link>,
    drops: &Drops,
    wait: Duration,
    start: tokio::time::Instant,
) {
    let end = tokio::time::Instant::now() + wait;
    if let Some(due) = drops.due(HANG).map(|d| start + d).filter(|d| *d < end) {
        tokio::time::sleep_until(due).await;
        let _ = link.send(Link::Out).await;
    }
    tokio::time::sleep_until(end).await;
}
