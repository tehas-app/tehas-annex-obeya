//! Industry's answers read: from the status and the bytes of one answer to
//! the outcome its method names. Pure, and the one place industry's
//! statuses and its sentences are read. The adapter, the fixture and the
//! tests' fake all read through these, so each answers as industry would.

use serde::de::DeserializeOwned;

use obeya_core::answers::{
    Access, Answered, Applied, AskWaits, Board, Changed, Closed, Comment, Commented, Console,
    FACTORY_EVENTS, Filed, Flow, Hint, Me, Placed, Planned, RefillHint, ReleasePressed,
    ReleasesAnswer, ReportCan, Reported, SignedOut, Skills, Standing, Taken, TextAdded, Ticket,
    TicketHint, Tickets, Verbatim, View,
};
use obeya_core::outcomes::{Down, Fail, Refusal, Why};

/// Industry's answer when Obeya's key is missing or wrong.
pub const KEY_REFUSED: &str = "Obeya's key is missing or wrong";
/// Industry's answer on a factory's route when the person's account cannot
/// read the factory's repository.
pub const NOT_READER: &str = "Your account cannot read this factory's repository.";
/// Industry's 404 on a factory's releases when it plans none.
pub const NO_RELEASES: &str = "This factory plans no releases.";

/// Who made the call: nobody (the one call made with no session), a
/// person, or a person on one of a factory's routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Caller {
    Nobody,
    Person,
    Factory,
}

/// The status table, for every route: industry's document on a yes, the
/// outcome on anything else. A yes that is not JSON is `Fail::Unreadable`;
/// a no that is not JSON is still the no, saying nothing. A no keeps its
/// kind and its sentence alone, so nothing reads it as a yes (A10).
fn table(caller: Caller, status: u16, bytes: &[u8]) -> Result<Verbatim, Fail> {
    let doc = Verbatim::parse(bytes);
    let said = doc
        .as_ref()
        .ok()
        .and_then(Verbatim::said)
        .map(str::to_owned);
    if status == 401 && caller != Caller::Nobody {
        // Obeya's own key refused is no reason to sign the person out:
        // signing in again would not mend it.
        return Err(Fail::Down(if said.as_deref() == Some(KEY_REFUSED) {
            Down::Unreachable
        } else {
            Down::SignIn
        }));
    }
    if status == 403 && caller == Caller::Factory && said.as_deref() == Some(NOT_READER) {
        return Err(Fail::Down(Down::NotReader));
    }
    if status == 200 || status == 201 {
        return doc;
    }
    let why = match status {
        400 => Why::Invalid,
        401 => Why::Denied,
        403 => Why::Forbidden,
        404 => Why::Missing,
        409 => Why::Conflict,
        413 => Why::TooLarge,
        504 => Why::Late,
        s if s >= 500 => Why::Failed,
        _ => Why::Other,
    };
    Err(Fail::Refused(Refusal { why, said }))
}

/// A yes read as `T`, or unreadable: never guessed.
fn typed<T: DeserializeOwned>(doc: &Verbatim) -> Result<T, Fail> {
    doc.read().ok_or(Fail::Unreadable)
}

fn answered<T: DeserializeOwned>(
    caller: Caller,
    status: u16,
    bytes: &[u8],
) -> Result<Answered<T>, Fail> {
    let doc = table(caller, status, bytes)?;
    Ok(Answered {
        read: typed(&doc)?,
        doc,
    })
}

fn person<T: DeserializeOwned>(status: u16, bytes: &[u8]) -> Result<T, Fail> {
    typed(&table(Caller::Person, status, bytes)?)
}

fn factory<T: DeserializeOwned>(status: u16, bytes: &[u8]) -> Result<T, Fail> {
    typed(&table(Caller::Factory, status, bytes)?)
}

// ------------------------------------------------- the person

pub fn take(status: u16, bytes: &[u8]) -> Result<Taken, Fail> {
    typed(&table(Caller::Nobody, status, bytes)?)
}

pub fn me(status: u16, bytes: &[u8]) -> Result<Me, Fail> {
    person(status, bytes)
}

pub fn sign_out(status: u16, bytes: &[u8]) -> Result<SignedOut, Fail> {
    person(status, bytes)
}

/// Not on for the factory (404) and hidden by the tracker (any 403) are
/// answers of this route, not refusals. It is no factory's route, so it
/// never answers `Down::NotReader`.
pub fn access(status: u16, bytes: &[u8]) -> Result<Access, Fail> {
    match table(Caller::Person, status, bytes) {
        Ok(doc) => typed::<Standing>(&doc).map(Access::Granted),
        Err(Fail::Refused(r)) if r.why == Why::Missing => Ok(Access::NotServed),
        Err(Fail::Refused(r)) if r.why == Why::Forbidden => Ok(Access::Hidden),
        Err(f) => Err(f),
    }
}

// ------------------------------------------------- the factory's records

pub fn tickets(status: u16, bytes: &[u8]) -> Result<Tickets, Fail> {
    factory(status, bytes)
}

/// A factory that plans no releases says so with a 404 on purpose, and its
/// sentence is the only mark of that 404.
pub fn releases(status: u16, bytes: &[u8]) -> Result<Board, Fail> {
    match answered::<ReleasesAnswer>(Caller::Factory, status, bytes) {
        Ok(a) => Ok(Board::Read(a)),
        Err(Fail::Refused(Refusal {
            why: Why::Missing,
            said: Some(said),
            ..
        })) if said == NO_RELEASES => Ok(Board::NotPlanned { said }),
        Err(f) => Err(f),
    }
}

/// The document of any yes, and its view when it reads as one.
pub fn ticket(status: u16, bytes: &[u8]) -> Result<Ticket, Fail> {
    let doc = table(Caller::Factory, status, bytes)?;
    Ok(Ticket {
        view: doc.read::<View>(),
        doc,
    })
}

pub fn console(status: u16, bytes: &[u8]) -> Result<Console, Fail> {
    factory(status, bytes)
}

pub fn flow(status: u16, bytes: &[u8]) -> Result<Flow, Fail> {
    factory(status, bytes)
}

pub fn may_report(status: u16, bytes: &[u8]) -> Result<ReportCan, Fail> {
    factory(status, bytes)
}

pub fn skills(status: u16, bytes: &[u8]) -> Result<Skills, Fail> {
    factory(status, bytes)
}

// ------------------------------------------------- the releases

pub fn plan(status: u16, bytes: &[u8]) -> Result<Answered<Planned>, Fail> {
    answered(Caller::Factory, status, bytes)
}

pub fn apply(status: u16, bytes: &[u8]) -> Result<Answered<Applied>, Fail> {
    answered(Caller::Factory, status, bytes)
}

pub fn move_unit(status: u16, bytes: &[u8]) -> Result<Answered<Placed>, Fail> {
    answered(Caller::Factory, status, bytes)
}

/// The answer to either release press, prepare or release.
pub fn release_pressed(status: u16, bytes: &[u8]) -> Result<Answered<ReleasePressed>, Fail> {
    answered(Caller::Factory, status, bytes)
}

// ------------------------------------------------- a ticket

pub fn press(status: u16, bytes: &[u8]) -> Result<Answered<View>, Fail> {
    answered(Caller::Factory, status, bytes)
}

/// The view after a close, and industry's sentence beside its fields as
/// `said`, which is text, or the answer is unreadable.
pub fn close(status: u16, bytes: &[u8]) -> Result<Closed, Fail> {
    let doc = table(Caller::Factory, status, bytes)?;
    let (said, doc) = doc.closed().ok_or(Fail::Unreadable)?;
    Ok(Closed {
        said,
        view: Answered {
            read: typed(&doc)?,
            doc,
        },
    })
}

pub fn add_point(status: u16, bytes: &[u8]) -> Result<TextAdded, Fail> {
    factory(status, bytes)
}

pub fn change(status: u16, bytes: &[u8]) -> Result<Changed, Fail> {
    factory(status, bytes)
}

/// A 409 that names the millwright's open ask is that ask, read here from
/// its bytes, since a refusal keeps none; any other 409 is a refusal.
pub fn comment(status: u16, bytes: &[u8]) -> Result<Comment, Fail> {
    match factory::<Commented>(status, bytes) {
        Ok(c) => Ok(Comment::Posted(c)),
        Err(Fail::Refused(r)) if r.why == Why::Conflict => {
            match Verbatim::parse(bytes)
                .ok()
                .and_then(|d| d.read::<AskWaits>())
            {
                Some(w) => Ok(Comment::AskWaits(w)),
                None => Err(Fail::Refused(r)),
            }
        }
        Err(f) => Err(f),
    }
}

pub fn file(status: u16, bytes: &[u8]) -> Result<Filed, Fail> {
    factory(status, bytes)
}

pub fn report(status: u16, bytes: &[u8]) -> Result<Reported, Fail> {
    factory(status, bytes)
}

// ------------------------------------------------- the stream

/// Whether industry's answer to the stream is the stream.
pub(crate) fn stream_opened(status: u16) -> bool {
    status == 200
}

/// Whether a refused stream's body says why, so it is read.
pub(crate) fn stream_says_why(status: u16) -> bool {
    status == 401 || status == 403
}

/// Why industry refused the stream, from its status and, for a 401 or a
/// 403, its body: a lost sign-in, a factory the person may not read, or
/// out of reach.
pub(crate) fn stream_refused(status: u16, bytes: &[u8]) -> Down {
    match table(Caller::Factory, status, bytes) {
        Err(Fail::Down(d)) => d,
        _ => Down::Unreachable,
    }
}

/// One event of industry's stream, its framing taken off, as a hint. A
/// comment (`: keep`) is none.
pub fn hint(bytes: &[u8]) -> Option<Hint> {
    event(bytes).map(|(kind, data)| hint_of(&kind, data.as_bytes()))
}

/// One server-sent event's kind and data. A comment (`: keep`) is none.
fn event(bytes: &[u8]) -> Option<(String, String)> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut kind = String::from("message");
    let mut data = String::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("event:") {
            kind = v.trim().to_owned();
        } else if let Some(v) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(v.strip_prefix(' ').unwrap_or(v));
        }
    }
    if data.is_empty() && kind == "message" {
        return None;
    }
    Some((kind, data))
}

/// A hint of kind `kind` whose data is `data`. Data that does not read
/// names nothing; a kind Obeya does not act on is `Other`.
pub fn hint_of(kind: &str, data: &[u8]) -> Hint {
    let raw = data;
    let data = Verbatim::parse(data).ok();
    match kind {
        "tickets" => Hint::Tickets,
        "queue" => Hint::Queue,
        "releases" => Hint::Releases,
        "ticket" => Hint::Ticket(
            data.as_ref()
                .and_then(Verbatim::read::<TicketHint>)
                .map(|t| t.issue),
        ),
        "refill" => Hint::Refill(data.as_ref().and_then(Verbatim::read::<RefillHint>)),
        "signed_out" => Hint::SignedOut,
        k => match (FACTORY_EVENTS.iter().find(|n| **n == k), envelope(raw)) {
            (Some(name), Some(envelope)) => Hint::Factory { name, envelope },
            _ => Hint::Other,
        },
    }
}

/// A factory event's envelope as it came, when it is one line of JSON and
/// an object. Anything else is none: it is not rewritten to fit a line of
/// the page's stream, and the page's `raise` checks the rest.
fn envelope(data: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(data).ok()?;
    if text.contains(['\n', '\r']) {
        return None;
    }
    serde_json::from_str::<std::collections::BTreeMap<String, serde::de::IgnoredAny>>(text).ok()?;
    Some(text.to_owned())
}
