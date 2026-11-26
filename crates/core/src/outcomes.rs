//! The outcomes of an ask to industry that is not a yes: why a call has no
//! answer, and industry's no. Beside the answers, so the answers and
//! industry's reader share them without either naming the other.

use serde::de::DeserializeOwned;

use crate::answers::Verbatim;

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

/// The kinds of no Obeya tells apart. Only industry's reader maps statuses
/// to them, by `STATUSES`.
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

/// Industry's statuses, one for each kind of no, both ways: industry's
/// reader reads a status into a `Why` by it, and a refusal the fixture and
/// the fakes play writes its status from it. A status it does not name is
/// `Failed` at 500 or above, and `Other` below, which writes 418.
const STATUSES: [(Why, u16); 8] = [
    (Why::Invalid, 400),
    (Why::Denied, 401),
    (Why::Forbidden, 403),
    (Why::Missing, 404),
    (Why::Conflict, 409),
    (Why::TooLarge, 413),
    (Why::Failed, 503),
    (Why::Late, 504),
];

impl Why {
    fn of_status(status: u16) -> Why {
        match STATUSES.iter().find(|(_, s)| *s == status) {
            Some((why, _)) => *why,
            None if status >= 500 => Why::Failed,
            None => Why::Other,
        }
    }

    fn status(self) -> u16 {
        STATUSES
            .iter()
            .find(|(w, _)| *w == self)
            .map_or(418, |(_, s)| *s)
    }
}

impl Refusal {
    /// A refusal as the fixture and the fakes play it. The status for
    /// `Display` follows `why`.
    pub fn new(why: Why, said: Option<&str>) -> Refusal {
        let body = Verbatim::of_no(said);
        Refusal {
            why,
            said: said.map(str::to_owned),
            status: why.status(),
            body,
        }
    }

    /// A refusal as industry gave it: its status and its body as they
    /// came, the kind of no read from the status. Only industry's reader
    /// builds one this way, for a status that is no yes, and for a 401
    /// only on the one call made with no session.
    pub fn answered(said: Option<String>, status: u16, body: Verbatim) -> Refusal {
        Refusal {
            why: Why::of_status(status),
            said,
            status,
            body,
        }
    }

    /// Industry's sentence in Obeya's words, or `otherwise`.
    pub fn sentence_or(&self, otherwise: &str) -> String {
        self.said
            .as_deref()
            .map_or_else(|| otherwise.to_owned(), crate::plain::sentence)
    }

    /// The refusal's body read as `T`: for the status line, which reads a
    /// board from any answer whatever its status (owner's call 6), and for
    /// the millwright's ask in a comment's 409.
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
