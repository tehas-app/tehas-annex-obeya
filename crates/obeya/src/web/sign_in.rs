//! A sign-in, once industry has said who it is: which file the person meets
//! ([`claim`]), what is asked before it, and how a file that went by a login
//! goes to an account.

use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyper::{Response, StatusCode};

use super::at_work::Ending;
use super::{App, DOWN, Out, READ_ASK, error, sign_in, store_failed};
use crate::claim::{Claim, Named, Proof, RULE, Still, claim};
use obeya_core::answers::{Access, AccountSaid, Me};
use obeya_core::decide::standing::{self, Heard, Shut};
use obeya_core::outcomes::Fail;
use obeya_port::industry::On;
use obeya_port::store::{Account, Against, Fail as StoreFail, ForAll, Known, Owner, Store};

/// How long one sign-in waits, in all, for the files it needs and for the
/// work on them to end; what industry is asked counts apart. Past it nobody
/// is signed in, nothing is taken over, and the next sign-in begins afresh.
const HAND_OVER_WAIT: Duration = Duration::from_secs(10);

/// What the session that starts is held by.
#[derive(Clone, Copy)]
pub(super) enum By {
    Cookie,
    /// Industry's door, for the room's view.
    Door,
}

/// The files of a take-over: the one that goes by the login, and the
/// account's own, which is given up for it.
fn both<'a>(earlier: &'a Owner, known: &'a Known) -> Vec<&'a Owner> {
    std::iter::once(earlier).chain(&known.own).collect()
}

/// What a person hears when it cannot be told now whose file it is. The same
/// words for every reason, so they do not say that there is another file.
fn later() -> Response<Out> {
    error(StatusCode::BAD_GATEWAY, DOWN)
}

/// The logins whose sign-in holds a thread that waits for a file: one thread
/// for each login. A file that is reached by an old login and a new one in
/// the same moment can hold two. What else a person's calls hold is not
/// counted here.
#[derive(Clone, Default)]
pub(super) struct Waiters(Arc<Mutex<BTreeSet<String>>>);

/// The one that waits for a login, for as long as its thread runs.
struct Waiter(Waiters, String);

impl Waiters {
    fn set(&self) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// None while another one waits.
    fn enter(&self, login: &str) -> Option<Waiter> {
        let login = login.to_lowercase();
        let is_first = self.set().insert(login.clone());
        is_first.then(|| Waiter(self.clone(), login))
    }
}

impl Drop for Waiter {
    fn drop(&mut self) {
        self.0.set().remove(&self.1);
    }
}

/// Somebody who signs in, as far as was found out.
struct Coming<'a> {
    login: &'a str,
    named: Named,
    /// Industry's session, and what holds Obeya's.
    frame: &'a str,
    by: By,
    proof: Proof,
    /// The file that `proof` is about.
    of: Option<Owner>,
    /// What is left of `HAND_OVER_WAIT`.
    left: Duration,
}

impl Coming<'_> {
    fn claim(&self, known: &Known, against: Against) -> Claim {
        match claim(RULE, &self.named, known, against, self.proof) {
            // Another file by now than the one that was asked about. Both
            // are the file of one login, so no way to it is known: it stands
            // here as a proof is never to be used for a file it is not of.
            Claim::TakeOver(f) if self.of.as_ref().is_some_and(|of| *of != f) => Claim::Later,
            claim => claim,
        }
    }
}

impl App {
    /// Signs `me`, the person of industry's session `frame`, in: the file
    /// they meet, and the id of their new session.
    pub(super) async fn signs_in(
        &self,
        me: &Me,
        frame: &str,
        by: By,
    ) -> Result<(Owner, String), Response<Out>> {
        let mut coming = Coming {
            login: &me.login,
            named: Named::of(&me.said),
            frame,
            by,
            proof: Proof::NotAsked,
            of: None,
            left: HAND_OVER_WAIT,
        };
        if coming.named == Named::Nobody && !self.named_nobody.swap(true, Ordering::SeqCst) {
            self.warn(format_args!(
                "tehas-obeya: no account is named with a sign-in, so each file opens by its name"
            ));
        }
        let (known, against) = self.ready(&mut coming).await?;
        if let Claim::Ask(earlier) = coming.claim(&known, against)
            && let Some(account) = coming.named.account().cloned()
        {
            let owner = earlier.clone();
            let about = move |s: &dyn Store, until| s.about(&owner, until);
            let of = self.waits(&mut coming, about).await?;
            coming.proof = self.proof(frame, &account, of).await;
            coming.of = Some(earlier);
        }
        // What waits, waits here, for the two files concerned alone: every
        // other sign-in goes on meanwhile.
        let (known, against) = self.ready(&mut coming).await?;
        let ending = match coming.claim(&known, against) {
            Claim::TakeOver(earlier) => {
                let files = both(&earlier, &known);
                Some(self.ends_work(&files, coming.left).await?)
            }
            _ => None,
        };
        self.opens(&coming, &known, ending.as_ref())
    }

    /// What is here for `coming`, with the files that their sign-in may need
    /// ready, and what stands against their earlier one.
    async fn ready(&self, coming: &mut Coming<'_>) -> Result<(Known, Against), Response<Out>> {
        let (login, of) = (coming.login.to_owned(), coming.of.clone());
        let account = coming.named.account().cloned();
        let ready =
            move |s: &dyn Store, until| s.ready(&login, account.as_ref(), of.as_ref(), until);
        let known = self.waits(coming, ready).await;
        self.logs_the_stores();
        let known = known?;
        Ok((known, self.against(coming)?))
    }

    fn against(&self, coming: &Coming<'_>) -> Result<Against, Response<Out>> {
        self.stores
            .against(coming.login, coming.named.account())
            .map_err(|_| store_failed())
    }

    /// Asks the store what may wait for a person's file: at once if that is
    /// free, and else on a thread of its own, for no longer than `coming`
    /// has left. The call ends by that time too, unless it opens the file,
    /// and until it has ended the next sign-in of theirs that would have to
    /// wait is told at once to try again.
    async fn waits<T: Send + 'static>(
        &self,
        coming: &mut Coming<'_>,
        ask: impl Fn(&dyn Store, std::time::Instant) -> Result<T, StoreFail> + Send + 'static,
    ) -> Result<T, Response<Out>> {
        let mut said = ask(&*self.stores, std::time::Instant::now());
        if matches!(said, Err(StoreFail::Busy)) {
            let Some(waiter) = self.waiters.enter(coming.login) else {
                return Err(later());
            };
            let (since, left) = (tokio::time::Instant::now(), coming.left);
            let stores = Arc::clone(&self.stores);
            let until = std::time::Instant::now() + left;
            let asked = tokio::task::spawn_blocking(move || {
                let _waiter = waiter;
                ask(&*stores, until)
            });
            said = match tokio::time::timeout(left, asked).await {
                Ok(said) => said.unwrap_or(Err(StoreFail::Unreadable)),
                Err(_) => Err(StoreFail::Busy),
            };
            coming.left = left.saturating_sub(since.elapsed());
        }
        said.map_err(|e| match e {
            StoreFail::Busy => {
                self.waited();
                later()
            }
            e => {
                // For who keeps the store: whoever signs in meets it each
                // time, though the file may be nobody's they know of.
                self.warn(format_args!(
                    "tehas-obeya: a sign-in failed, as a file of the store that it needs \
                     could not be used: {e}"
                ));
                store_failed()
            }
        })
    }

    fn waited(&self) {
        self.warn(format_args!(
            "tehas-obeya: a sign-in did not wait longer for a clearing, a removal \
             or an upload to end"
        ));
    }

    /// Ends every session of `files` and the work on them, and waits until
    /// it has ended.
    async fn ends_work(&self, files: &[&Owner], left: Duration) -> Result<Ending, Response<Out>> {
        // Two sign-ins of one person in the same instant: this may end the
        // session that the other just got, and they sign in again.
        for file in files {
            self.sessions.end_of(file);
        }
        let ending = self.at_work.end(files);
        match tokio::time::timeout(left, ending.left()).await {
            Ok(()) => Ok(ending),
            Err(_) => {
                self.waited();
                Err(later())
            }
        }
    }

    /// Decides afresh what `coming` meets, and opens it. One sign-in at a
    /// time, so none waits here for a person's file: the shared file decides,
    /// and what is known of the account's own file is from `before`.
    fn opens(
        &self,
        coming: &Coming<'_>,
        before: &Known,
        ending: Option<&Ending>,
    ) -> Result<(Owner, String), Response<Out>> {
        let _one = self.opening.lock().unwrap_or_else(|e| e.into_inner());
        let _all = ForAll::held();
        let account = coming.named.account();
        let known = self
            .stores
            .known_now(coming.login, account, before)
            .map_err(|_| store_failed())?;
        let against = self.against(coming)?;
        let owner = match (coming.claim(&known, against), account) {
            (Claim::ByLogin, _) => self.stores.owner(coming.login),
            (Claim::Own | Claim::Apart, Some(a)) => self.stores.sign_in_now(coming.login, a),
            (Claim::TakeOver(earlier), Some(a)) => {
                let files = both(&earlier, &known);
                // Somebody who came meanwhile is not cut a second time. A
                // session tells of them, and so does their work: who has
                // signed out again may still be at it. No way is known by
                // which the work alone would tell, as whatever enters these
                // files is over at once while `ending` is held, and a file
                // that came meanwhile is not taken for empty.
                let is_over = ending.is_some_and(|e| self.at_work.is_over(e, &files));
                if !is_over || files.iter().any(|f| self.session_of(f).is_some()) {
                    return Err(later());
                }
                self.take_over(&earlier, &files, coming.login, a)
            }
            (Claim::SignIn, _) => return Err(sign_in()),
            _ => return Err(later()),
        }
        .map_err(|e| match e {
            StoreFail::Busy => later(),
            _ => store_failed(),
        })?;
        self.sessions.renew(&owner);
        let (person, now) = ((&owner, account), self.now());
        let id = match coming.by {
            By::Door => self.sessions.start_at_door(person, coming.frame, now),
            By::Cookie => self
                .sessions
                .start_as(self.random(), person, coming.frame, now)
                .map_err(|_| store_failed())?,
        };
        Ok((owner, id))
    }

    /// Gives `earlier` to `account`, with nobody at work on `files`.
    fn take_over(
        &self,
        earlier: &Owner,
        files: &[&Owner],
        login: &str,
        account: &Account,
    ) -> Result<Owner, StoreFail> {
        // None: the store finds, as it writes, that the file is no longer
        // there to take. The account then has its own.
        self.stores.take_over_now(earlier, login, account)?;
        // What industry's streams said was said to who was there before.
        self.reach
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(_, owner), _| !files.contains(&owner));
        self.at_work.forget(files);
        self.stores.sign_in_now(login, account).inspect_err(|e| {
            self.warn(format_args!(
                "tehas-obeya: a file was given to an account, and what is left to do \
                 waits for their next sign-in: {e}"
            ));
        })
    }

    /// Whether `earlier` is `account`'s, whose session at industry is
    /// `frame`: every factory of the settings that the file has something in,
    /// as `named` says, is asked, all at once.
    async fn proof(&self, frame: &str, account: &Account, named: Vec<String>) -> Proof {
        let of = named
            .into_iter()
            .filter(|f| self.config.factories.contains_key(f));
        let mut asks = tokio::task::JoinSet::new();
        for factory in of {
            let (industry, frame) = (Arc::clone(&self.industry), frame.to_owned());
            let account = account.clone();
            asks.spawn(async move {
                let on = On {
                    session: &frame,
                    factory: &factory,
                };
                let ask = tokio::time::timeout(READ_ASK, industry.access_named(on)).await;
                let proof = ask.map_or(Proof::Unanswered, |a| Proof::of(&account, a));
                (factory, proof)
            });
        }
        let each = asks.join_all().await;
        let proof = Proof::whole(each.iter().map(|(_, p)| *p));
        if proof == Proof::Unanswered {
            // For who keeps the settings: a factory that is not in them any
            // more is not asked.
            for (factory, _) in each.iter().filter(|(_, p)| *p == Proof::Unanswered) {
                self.warn(format_args!(
                    "tehas-obeya: a sign-in waits for an answer on {factory}, or until the \
                     settings leave it out"
                ));
            }
        }
        proof
    }

    /// What industry's answer on a person's access means for its session
    /// `frame`. A yes for another account than the one Obeya's session was
    /// started for is no yes for it.
    pub(super) fn heard(&self, frame: &str, answer: Result<(Access, AccountSaid), Fail>) -> Heard {
        let (access, said) = match answer {
            Ok((access, said)) => (Ok(access), said),
            Err(e) => (Err(e), AccountSaid::default()),
        };
        let heard = standing::heard(access);
        if !matches!(heard, Heard::Granted(_)) {
            return heard;
        }
        let named = Named::of(&said);
        let still: Vec<Still> = self
            .sessions
            .accounts_of(frame)
            .iter()
            .map(|a| Still::of(a.as_ref(), &named))
            .collect();
        if still.contains(&Still::Another) {
            Heard::Shut(Shut::SignIn)
        } else if still.contains(&Still::Unclear) {
            Heard::Shut(Shut::Down)
        } else {
            heard
        }
    }
}
