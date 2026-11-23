//! Industry, as Obeya asks it: one method per ask, each answering Obeya's
//! types or a few named outcomes. Only `industry::http` knows industry's
//! routes, headers, bodies and limits, and only `industry::read` its
//! statuses and its sentences.

use serde::de::DeserializeOwned;
use serde_json::json;
use tokio::sync::mpsc;

use crate::Fut;
use crate::answers::{
    Access, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow, Hint, Me,
    Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken, TextAdded,
    Ticket, Tickets, Verbatim, View,
};
use crate::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press, ReleaseKind, ReportAsk,
};

pub mod http;
pub mod read;

pub use http::HttpIndustry;
pub use read::{KEY_REFUSED, NOT_READER};

/// Why a call has no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    /// Industry said the session is over.
    SignIn,
    /// Industry could not be reached, or refused Obeya's own key.
    Unreachable,
    /// The ask went out and no whole answer came: the connection was lost,
    /// or industry did not answer in time. What was asked may have been
    /// done. Everywhere but an answer to a
    /// question (D26) it reads as `Unreachable`.
    Unheard,
    /// The person may not read the factory: industry refused a factory's
    /// route with 403 because the tracker hides its repository from them.
    NotReader,
}

/// Why an ask came to nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    Down(Down),
    /// Industry answered, and said no.
    Refused(Refusal),
    /// Industry said yes in a shape Obeya cannot read: never guessed.
    Unreadable,
}

impl From<Down> for Fail {
    fn from(d: Down) -> Fail {
        Fail::Down(d)
    }
}

impl From<Refusal> for Fail {
    fn from(r: Refusal) -> Fail {
        Fail::Refused(r)
    }
}

/// Industry's no: what kind of no, and its own sentence, if it gave one.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub why: Why,
    pub said: Option<String>,
    /// For `Display` alone.
    status: u16,
    /// The body as it came, for `reads_as` and for the millwright's ask in
    /// a comment's 409.
    body: Verbatim,
}

/// The kinds of no Obeya tells apart. Only `industry::read` maps statuses
/// to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// 400: the ask is not one industry takes.
    Invalid,
    /// 401 on `take`, the one call made with no session: the code was not
    /// taken.
    Denied,
    /// 403, other than a factory the person may not read.
    Forbidden,
    /// 404: no such ticket or route, or Obeya not on for the factory.
    Missing,
    /// 409: it changed, or it waits on something first.
    Conflict,
    /// 413.
    TooLarge,
    /// 500 or above but 504, so the standing a person had stays.
    Failed,
    /// 504: industry did not hear back from the factory in time. What was
    /// asked may have been done, and the ticket shows it on its next look.
    /// The standing a person had stays, as for `Failed`.
    Late,
    /// Any other status that is not 200 or 201.
    Other,
}

impl Refusal {
    /// A refusal as the fixture and the fakes play it. The status for
    /// `Display` follows `why`.
    pub fn new(why: Why, said: Option<&str>) -> Refusal {
        let status = match why {
            Why::Invalid => 400,
            Why::Denied => 401,
            Why::Forbidden => 403,
            Why::Missing => 404,
            Why::Conflict => 409,
            Why::TooLarge => 413,
            Why::Failed => 503,
            Why::Late => 504,
            Why::Other => 418,
        };
        let body = match said {
            Some(s) => json!({ "error": s }),
            None => json!({}),
        };
        Refusal {
            why,
            said: said.map(str::to_owned),
            status,
            body: Verbatim::parse(body.to_string().as_bytes()),
        }
    }

    /// Industry's sentence in Obeya's words, or `otherwise`.
    pub fn sentence_or(&self, otherwise: &str) -> String {
        self.said
            .as_deref()
            .map_or_else(|| otherwise.to_owned(), crate::plain::sentence)
    }

    /// The refusal's body read as `T`. Its one caller is the status line,
    /// which reads a board from any answer whatever its status (owner's
    /// call 6); it goes with that call.
    pub fn reads_as<T: DeserializeOwned>(&self) -> Option<T> {
        self.body.read()
    }
}

/// "answered {status}", as a turn logs a refusal of the plugin skills.
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "answered {}", self.status)
    }
}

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
    /// The plugin skills for Obeya's chat; none from an industry without
    /// the route. A slow answer is `Down::Unreachable`.
    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Option<Skills>, Fail>>;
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
