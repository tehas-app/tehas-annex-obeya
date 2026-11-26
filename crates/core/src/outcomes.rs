//! The outcomes of an ask to industry that is not a yes: why a call has no
//! answer, and industry's no. Beside the answers, so the answers and
//! industry's reader share them without either naming the other.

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
/// Nothing else of the answer is kept: a refusal is never read as a yes's
/// document (the owner's answer A10, hard rule 4).
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub why: Why,
    pub said: Option<String>,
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

/// Industry's statuses, one for each kind of no: industry's reader reads a
/// status into a `Why` by it. A status it does not name is `Failed` at 500
/// or above, and `Other` below.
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
}

impl Refusal {
    pub fn new(why: Why, said: Option<&str>) -> Refusal {
        Refusal {
            why,
            said: said.map(str::to_owned),
        }
    }

    /// A refusal as industry gave it: the kind of no read from its status,
    /// and its sentence. Nothing else of the answer is kept (A10). Only
    /// industry's reader builds one this way, for a status that is no yes,
    /// and for a 401 only on the one call made with no session.
    pub fn answered(said: Option<String>, status: u16) -> Refusal {
        Refusal {
            why: Why::of_status(status),
            said,
        }
    }

    /// Industry's sentence in Obeya's words, or `otherwise`.
    pub fn sentence_or(&self, otherwise: &str) -> String {
        self.said
            .as_deref()
            .map_or_else(|| otherwise.to_owned(), crate::plain::sentence)
    }
}

/// "was refused ({why})", as a turn logs a refusal of the plugin skills.
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "was refused ({:?})", self.why)
    }
}
