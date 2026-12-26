//! Industry's stream of hints for one factory and person, while the person
//! has a page open: each hint acted on, and why the stream ended.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::{Instant, MissedTickBehavior};

use super::super::App;
use super::news::{millwright_round, refill};
use crate::live::News;
use obeya_core::answers::Hint;
use obeya_core::outcomes::Down;
use obeya_port::industry::{Asker, Feed, Link, Said};
use obeya_port::store::Owner;

/// One hint from industry, acted on. False when the session is over.
async fn hint(app: &Arc<App>, factory: &str, owner: &Owner, session: &str, h: Hint) -> bool {
    match h {
        Hint::Tickets | Hint::Queue => {
            if let Err(Down::SignIn) = app.refresh(factory, session).await {
                return false;
            }
        }
        Hint::Releases => app.hub.to_factory(factory, News::ReleasesChanged),
        // A hint only names what its data read as, in the adapter: a
        // ticket event whose data did not read never became this hint.
        Hint::Ticket(n) => {
            app.hub.to_factory(factory, News::TicketChanged { n });
            if let Err(Down::SignIn) = app.refresh(factory, session).await {
                return false;
            }
            // Beside the stream: it asks industry of each person it tells.
            let app2 = Arc::clone(app);
            let (factory, session) = (factory.to_owned(), session.to_owned());
            app.spawn(async move {
                millwright_round(&app2, &factory, &session, n).await;
            });
        }
        Hint::Refill(r) => refill(app, factory, &r),
        Hint::SignedOut => return false,
        // To the person's own pages, as each person's stream from industry
        // carries it once: to the factory's it would come once a person.
        Hint::Factory { name, envelope } => {
            app.hub
                .to_person(owner, factory, News::Factory { name, envelope });
        }
        // A kind Obeya does not act on is passed over.
        Hint::Other => {}
    }
    true
}

/// How long the upstream waits between its checks that the person still
/// has a page open: on its own time while a stream is open, and after each
/// thing the adapter says while none is.
const KEEPALIVE: Duration = Duration::from_secs(15);

/// Why `upstream` ended.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Ended {
    /// No page of the person listens.
    Idle,
    /// No session was left to ask as. `App::upstream` looks again, and
    /// tells the pages only if there is still none.
    SignedOut,
    /// For good: the person may no longer read the factory.
    NotReader,
}

/// Industry's stream for one factory and person, while the person has a
/// page open: each hint read again and passed on. The stream itself is
/// kept up by the industry adapter (`obeya_port::industry::Stream`, R6):
/// it is asked again after the adapter's waits while industry cannot be
/// reached, and the person's pages are told of the stream going out of
/// reach before the first wait, once an ask has gone unanswered for the
/// adapter's hang, or once connections that each dropped before the
/// steady time have gone on for it, and of its coming back once one has
/// stayed open for the steady time: back is told only then, never as
/// this ends. It says only why it ended, to `App::upstream`, and tells no
/// page to sign in.
pub(in super::super) async fn upstream(app: &Arc<App>, factory: &str, owner: &Owner) -> Ended {
    let asker = Arc::new(Asking {
        app: Arc::clone(app),
        owner: owner.clone(),
    });
    let mut feed = app.stream.keep(asker, factory).await;
    loop {
        let event = loop {
            tokio::select! {
                e = feed.link.recv() => break e,
                () = tokio::time::sleep(KEEPALIVE) => {
                    if app.hub.listening(owner) == 0 {
                        return Ended::Idle;
                    }
                }
            }
        };
        // `Nobody`, `Refused` and an open each get one word that ends
        // them, sent below and nowhere else, or the upstream ends.
        let word = match event {
            // The adapter asks no more without one of the reasons below,
            // which cannot happen while this is held.
            None => return Ended::Idle,
            Some(Link::Out) => {
                app.reach(factory, owner, false);
                continue;
            }
            Some(Link::Back) => {
                app.reach(factory, owner, true);
                continue;
            }
            Some(Link::NotReader) => return not_reader(app, owner, factory),
            Some(Link::Nobody) => nobody(app, owner),
            Some(Link::Refused { asked }) => refused(app, owner, &asked),
            Some(Link::Opened { hints, asked }) => {
                read_open(app, factory, owner, &mut feed, hints, &asked).await
            }
        };
        match word {
            Ok(word) => {
                let _ = feed.said.send(word).await;
            }
            Err(ended) => return ended,
        }
    }
}

/// Who the person's stream is asked as: this person's session and no one
/// else's, while a page of theirs listens.
struct Asking {
    app: Arc<App>,
    owner: Owner,
}

impl Asker for Asking {
    fn session(&self) -> Option<String> {
        wanted(&self.app, &self.owner).ok()
    }
}

/// The session to ask as while the person has a page open, else why the
/// upstream ends. The asker, the answer when it gave nobody and the check
/// before each hint all look here. So the first two differ only when a
/// page or a session came or went between them.
fn wanted(app: &App, owner: &Owner) -> Result<String, Ended> {
    if app.hub.listening(owner) == 0 {
        return Err(Ended::Idle);
    }
    app.session_of(owner).ok_or(Ended::SignedOut)
}

/// The asker gave nobody to ask as: why the upstream ends, or the word to
/// ask again when someone has signed in since.
fn nobody(app: &App, owner: &Owner) -> Result<Said, Ended> {
    wanted(app, owner).map(|_| Said::Again)
}

/// Industry said the session `asked` is over, whichever way it did: it
/// ends alone. The upstream ends only when there is no other session to
/// ask as; else the word is to ask again. If industry has ended the whole
/// person, that ask is refused too, and comes here.
///
/// This cannot go on for ever: each word to ask again has ended a session,
/// and only a sign-in makes another. The fixture's session is always the
/// same and never ends, so one that is still `asked` is no other.
fn refused(app: &App, owner: &Owner, asked: &str) -> Result<Said, Ended> {
    app.sessions.end_industry(asked);
    match app.session_of(owner) {
        Some(now) if now != asked => Ok(Said::Again),
        _ => Err(Ended::SignedOut),
    }
}

/// One open of the stream, asked as `asked`, read until it ends: the one
/// word that ends it, or why the upstream does.
///
/// With nobody signed in any more, nothing of it is read. Each hint is
/// acted on only while the person has a page open and a live session.
/// Another session being the person's now does not show that `asked` is
/// over: with two browsers, `session_of` follows the one used last. So the
/// open stays as `asked`, even with another session live, until industry
/// refuses `asked` or the open ends.
async fn read_open(
    app: &Arc<App>,
    factory: &str,
    owner: &Owner,
    feed: &mut Feed,
    mut hints: mpsc::Receiver<Hint>,
    asked: &str,
) -> Result<Said, Ended> {
    if app.session_of(owner).is_none() {
        return Err(Ended::SignedOut);
    }
    if let Err(Down::SignIn) = app.refresh(factory, asked).await {
        return refused(app, owner, asked);
    }
    // The adapter counts this open from here: from when the read after it
    // is done, not from before it (OB-98).
    let _ = feed.said.send(Said::Read).await;
    // Its own time: nothing said in the open puts it off.
    let mut pages = tokio::time::interval_at(Instant::now() + KEEPALIVE, KEEPALIVE);
    pages.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            biased;
            // A word of the stream first, as the steady time was polled
            // first: it is told before a hint.
            e = feed.link.recv() => match e {
                Some(Link::Out) => app.reach(factory, owner, false),
                Some(Link::Back) => app.reach(factory, owner, true),
                Some(Link::NotReader) => return Err(not_reader(app, owner, factory)),
                // Nothing is asked until the word that ends this open.
                Some(Link::Opened { .. } | Link::Refused { .. } | Link::Nobody) | None => {
                    return Err(Ended::Idle);
                }
            },
            // Then the pages, before a hint that is ready.
            _ = pages.tick() => {
                if app.hub.listening(owner) == 0 {
                    return Err(Ended::Idle);
                }
            }
            h = hints.recv() => match h {
                // The open died as its reader saw it, its last hint read:
                // the adapter's policy counts the run of short ones here.
                None => return Ok(Said::Gone),
                Some(h) => {
                    wanted(app, owner)?;
                    if !hint(app, factory, owner, asked, h).await {
                        return refused(app, owner, asked);
                    }
                }
            },
        }
    }
}

/// The person may no longer read the factory: nothing more of it is
/// passed on, and their pages find out on their next read. Each page of
/// theirs asks industry again on its next connect, and is refused there,
/// rather than let in from a kept standing to start the next upstream and
/// be refused again.
fn not_reader(app: &App, owner: &Owner, factory: &str) -> Ended {
    app.sessions.forget_standing_of(owner, factory);
    Ended::NotReader
}
