//! The `Ending` decorator over industry's port: every answer forwards from
//! the inner industry, and a lost sign-in or reader ends what holds it.

use std::sync::Arc;

use tokio::sync::mpsc;

use crate::session::Sessions;
use obeya_core::answers::{
    self, Access, AccountSaid, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed,
    Flow, Hint, Me, Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken,
    TextAdded, Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press, ReleaseKind, ReportAsk,
};
use obeya_core::outcomes::{Down, Fail};
use obeya_port::Fut;
use obeya_port::industry::{Industry, On};

/// Industry, as every part of Obeya calls it: whatever asks, a 401 for a
/// person's session ends every Obeya session that holds it, there and then,
/// so a tracker that no longer takes the person's sign-in signs them out of
/// every page and every task in the background at once.
pub(super) struct Ending {
    pub(super) inner: Arc<dyn Industry>,
    pub(super) sessions: Arc<Sessions>,
}

impl Ending {
    /// A lost sign-in ends every session that holds it; a factory the
    /// person may no longer read forgets their standing on it. Only a
    /// factory's route says the second, so `factory` is none elsewhere.
    fn heard(&self, session: &str, factory: Option<&str>, d: Down) {
        match (d, factory) {
            (Down::SignIn, _) => self.sessions.end_industry(session),
            (Down::NotReader, Some(f)) => self.sessions.forget_standing(session, f),
            _ => {}
        }
    }

    /// The answer of a factory's method, watched.
    fn watch<T>(&self, on: On<'_>, r: Result<T, Fail>) -> Result<T, Fail> {
        if let Err(Fail::Down(d)) = &r {
            self.heard(on.session, Some(on.factory), *d);
        }
        r
    }

    /// The answer of a person's method, watched for the sign-in alone.
    fn watch_person<T>(&self, session: &str, r: Result<T, Fail>) -> Result<T, Fail> {
        if let Err(Fail::Down(d)) = &r {
            self.heard(session, None, *d);
        }
        r
    }
}

// Every method forwards to the inner industry, watched.
impl Industry for Ending {
    // ---- the person

    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        // No session yet, so nothing to end.
        self.inner.take(code, verifier)
    }

    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move { self.watch_person(session, self.inner.me(session).await) })
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        Box::pin(async move { self.watch_person(session, self.inner.sign_out(session).await) })
    }

    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        // Not a factory's route: a 403 there is an answer, not a lost reader.
        Box::pin(async move { self.watch_person(on.session, self.inner.access(on).await) })
    }

    fn access_named<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<(Access, AccountSaid), Fail>> {
        // As `access`.
        Box::pin(async move { self.watch_person(on.session, self.inner.access_named(on).await) })
    }

    // ---- the factory's records

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.tickets(on).await) })
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.releases(on).await) })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<answers::Ticket, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.ticket(on, n).await) })
    }

    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.console(on, n, offset).await) })
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.flow(on, n).await) })
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.may_report(on).await) })
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.skills(on).await) })
    }

    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            let r = self.inner.hints(on).await;
            if let Err(d) = &r {
                self.heard(on.session, Some(on.factory), *d);
            }
            r
        })
    }

    // ---- the releases

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.plan(on).await) })
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.apply(on, ask).await) })
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.move_unit(on, ask).await) })
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.prepare(on, kind).await) })
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.release(on, kind).await) })
    }

    // ---- a ticket

    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.press(on, n, press).await) })
    }

    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a Close) -> Fut<'a, Result<Closed, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.close(on, n, close).await) })
    }

    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.add_point(on, n, point).await) })
    }

    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.change(on, n, ask).await) })
    }

    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.comment(on, n, ask).await) })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.file(on, ask).await) })
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move { self.watch(on, self.inner.report(on, ask).await) })
    }
}
