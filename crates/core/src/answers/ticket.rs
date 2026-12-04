use crate::outcomes::Fail;
use serde::Deserialize;

use super::*;

/// A finished ticket: how long its work took, planning plus production,
/// in seconds, when its view says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    pub took: Option<i64>,
}

/// An answer read as `T`, with industry's document as it came.
#[derive(Clone, Debug, PartialEq)]
pub struct Answered<T> {
    pub read: T,
    pub doc: Verbatim,
}

/// `GET ticket/<n>`: the view when it reads as `View`, and the document
/// whole either way. Four readers use an answer that does not read as a
/// view today (owner's call 1); `read` is the strict form every other
/// caller takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub view: Option<View>,
    pub doc: Verbatim,
}

impl Ticket {
    /// The view, or `Fail::Unreadable` when the answer does not read as one.
    pub fn read(self) -> Result<Answered<View>, Fail> {
        match self.view {
            Some(read) => Ok(Answered {
                read,
                doc: self.doc,
            }),
            None => Err(Fail::Unreadable),
        }
    }
}

/// `GET releases`.
#[derive(Clone, Debug, PartialEq)]
pub enum Board {
    /// The board, or industry's sentence that it is not read yet.
    Read(Answered<ReleasesAnswer>),
    /// A factory that plans no releases: its milestones kept by hand, or
    /// none. The page reads it as an empty plan. `said` is industry's
    /// sentence, passed on as it came.
    NotPlanned { said: String },
}

/// `GET /annex/obeya/who?factory=<f>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    Granted(Standing),
    /// Obeya is not on for the factory.
    NotServed,
    /// The tracker hides the factory from the person.
    Hidden,
}

/// N2 `GET /annex/obeya/serves`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Serves {
    pub factories: Vec<String>,
}

/// A close's answer (D15).
#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    pub said: String,
    /// The view, with `said` taken out of the document.
    pub view: Answered<View>,
}

/// A comment's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comment {
    Posted(Commented),
    /// The millwright waits on an answer this comment would be taken as.
    AskWaits(AskWaits),
    /// The press carried a key whose claim industry still holds: nothing
    /// was posted, and the press may come again once the claim ends.
    OnWay,
}
