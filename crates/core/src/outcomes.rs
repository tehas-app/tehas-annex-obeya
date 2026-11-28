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
    /// route because the tracker hides its repository from them.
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

/// The kinds of no Obeya tells apart. Only industry's reader maps its
/// statuses to them: the core keeps no status number (R2, R4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The ask itself is wrong: not one industry takes.
    Invalid,
    /// The sign-in code was not taken. Obeya meets it only on `take`, the
    /// one call made with no session.
    Denied,
    /// Industry said no to the person, other than a factory the person
    /// may not read.
    Forbidden,
    /// No such ticket or route, or Obeya not on for the factory.
    Missing,
    /// It changed, or it waits on something first.
    Conflict,
    /// What was sent is too large.
    TooLarge,
    /// Industry itself failed, so the standing a person had stays.
    Failed,
    /// The ask outlasted its limit: industry did not hear back from the
    /// factory in time. What was asked may have been done, and the ticket
    /// shows it on its next look. The standing a person had stays, as for
    /// `Failed`.
    Late,
    /// An answer that is neither a yes nor one of the kinds of no named
    /// above.
    Other,
}

impl Refusal {
    /// A refusal by its kind and industry's own sentence, if it gave one.
    /// The status it came from is read at the seam, in the adapter's
    /// reader, which maps it to a `Why` (OB-77g).
    pub fn new(why: Why, said: Option<&str>) -> Refusal {
        Refusal {
            why,
            said: said.map(str::to_owned),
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
