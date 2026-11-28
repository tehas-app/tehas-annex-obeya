//! The person's stream of hints from industry, kept up: the retries, the
//! waits and the time limits of industry's stream (R6) are a policy here,
//! not in the shell. The policy is the one that stream has always kept
//! (OB-68, OB-98): a refused ask is waited on twice as long as the last,
//! to a longest wait; an ask industry takes and never answers is out of
//! reach once the hang has passed; an open counts as back only once it
//! has stayed for the steady time, and a run of opens that each drop
//! before that is out of reach once it has gone on for the hang, as
//! `decide::reach` says. The shell consumes what the stream says, reads
//! each open's hints itself, and speaks of each open as it reads it.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;

use obeya_core::decide::reach::Drops;
use obeya_core::outcomes::Down;
use obeya_port::Fut;
use obeya_port::industry::{Feed, Industry, Link, On, Said, Stream};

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
/// How far ahead of the other side either may run before it waits.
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
    fn keep<'a>(&'a self, on: On<'a>) -> Fut<'a, Feed> {
        Box::pin(async move {
            let (link_tx, link) = mpsc::channel(AHEAD);
            let (said_tx, said) = mpsc::channel(AHEAD);
            tokio::spawn(keep_up(
                Arc::clone(&self.inner),
                on.session.to_owned(),
                on.factory.to_owned(),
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
    mut session: String,
    factory: String,
    link: mpsc::Sender<Link>,
    mut said: mpsc::Receiver<Said>,
) {
    let mut backoff = FIRST_WAIT;
    let mut drops = Drops::default();
    let start = tokio::time::Instant::now();
    loop {
        // The shell's words queued since the last ask: the person's move
        // changes who the next ask is as, as the loop that asked from the
        // shell did. A shell that has let the feed go is heard here, too,
        // before the ask rather than after it.
        while let Ok(w) = said.try_recv()
            && let Said::Again(s) = w
        {
            session = s;
        }
        if link.is_closed() {
            return;
        }
        // An ask that hangs, as when industry takes the connection and never
        // answers, is told as out of reach once `HANG` has passed. The ask
        // borrows who it asks as only while it is in flight.
        let answered = {
            let on = On {
                session: &session,
                factory: &factory,
            };
            let ask = inner.hints(on);
            tokio::pin!(ask);
            tokio::select! {
                a = &mut ask => a,
                () = tokio::time::sleep(HANG) => {
                    if link.send(Link::Out).await.is_err() {
                        return;
                    }
                    ask.await
                }
            }
        };
        match answered {
            // These two end the stream for good; the shell ends the
            // session or forgets the standing, and nothing is asked again.
            Err(d @ (Down::SignIn | Down::NotReader)) => {
                let _ = link.send(Link::Ended(d)).await;
                return;
            }
            Err(Down::Unreachable | Down::Unheard) => {
                if link.send(Link::Out).await.is_err() {
                    return;
                }
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(LONGEST);
            }
            Ok(rx) => {
                if link.send(Link::Opened(rx)).await.is_err() {
                    return;
                }
                // The steady time and the run of short ones start when the
                // shell says it has read the open, so a slow read before it
                // cannot make a short one steady to one and not the other.
                let opened = loop {
                    match said.recv().await {
                        Some(Said::Read) => break start.elapsed(),
                        Some(Said::Again(s)) => session = s,
                        Some(Said::Gone) | None => return,
                    }
                };
                let steady = tokio::time::sleep(STEADY);
                tokio::pin!(steady);
                let mut settled = false;
                loop {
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
                            Some(Said::Gone) => break,
                            Some(Said::Again(s)) => session = s,
                            Some(Said::Read) => {}
                            None => return,
                        },
                    }
                }
                drops = drops.after(opened, start.elapsed(), STEADY);
                if !settled {
                    rest(&link, &drops, backoff, start).await;
                    backoff = (backoff * 2).min(LONGEST);
                }
            }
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
