//! Industry, as Obeya asks it: one method per ask, each answering Obeya's
//! types or a few named outcomes. Only `industry::http` knows industry's
//! routes, headers, bodies and limits, and only `industry::read` its
//! statuses and its sentences.

use tokio::sync::mpsc;

use crate::Fut;
use crate::answers::{
    Access, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow, Hint, Me,
    Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken, TextAdded,
    Ticket, Tickets, View,
};
use crate::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press, ReleaseKind, ReportAsk,
};

pub mod http;
pub mod read;

pub use http::HttpIndustry;
pub use read::{KEY_REFUSED, NOT_READER};

pub use crate::outcomes::{Down, Fail, Refusal, Why};

/// The header that carries Obeya's key, both ways: on every call Obeya
/// makes to industry, and on industry's calls to Obeya's bridge.
pub const KEY_HEADER: &str = "x-industry-obeya";

/// Who asks, and about which factory: the person's frame session at
/// industry and the factory's name. Every factory call carries both.
#[derive(Clone, Copy, Debug)]
pub struct On<'a> {
    pub session: &'a str,
    pub factory: &'a str,
}

/// Industry, in what Obeya asks of it.
pub trait Industry: Send + Sync {
    // ---- the person

    /// Trades the landing's one-time code for a frame session.
    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>>;
    /// Who the frame session belongs to.
    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>>;
    /// Ends the frame session at industry.
    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>>;
    /// What the person may do on the factory, or that Obeya is not on for
    /// it, or that the tracker hides it from them.
    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>>;

    // ---- the factory's records, as the person

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>>;
    /// The releases board, its unread answer, or a factory that plans none.
    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>>;
    /// Ticket `n` as industry answered it (see `Ticket`).
    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>>;
    /// A piece of the console of the work on `n`, from `offset` or the latest.
    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>>;
    /// Ticket `n`'s flow for the debug output (D17).
    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>>;
    /// Whether the person may file a debug output, and where (D17).
    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>>;
    /// The plugin skills for Obeya's chat. A slow answer is
    /// `Down::Unreachable`.
    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>>;
    /// Industry's stream of hints for the factory.
    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>>;

    // ---- the releases, as the person

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>>;
    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>>;
    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>>;
    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>>;
    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>>;

    // ---- a ticket, as the person

    /// A press on ticket `n`; the ticket's view after it.
    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>>;
    /// A close of ticket `n` (D15): industry's sentence, if it said one,
    /// and the view after it.
    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a Close) -> Fut<'a, Result<Closed, Fail>>;
    /// A point added to ticket `n`'s text.
    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>>;
    /// Ticket `n`'s title and text changed.
    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>>;
    /// A comment on ticket `n`, or the millwright's ask it would answer.
    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>>;
    /// A draft filed as tickets.
    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>>;
    /// A debug output filed as an issue in industry's repository (D17).
    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>>;
}
