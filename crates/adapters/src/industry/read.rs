//! Industry's answers read: from the status and the bytes of one answer to
//! the outcome its method names. Pure, and the one place industry's
//! statuses and its sentences are read. The adapter, the fixture and the
//! tests' fake all read through these, so each answers as industry would.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;

use obeya_core::answers::{
    Access, AccountSaid, Answered, Applied, AskWaits, Board, Changed, Closed, Comment, Commented,
    Console, FACTORY_EVENTS, Filed, Flow, Hint, KIND_QUEUE, KIND_REFILL, KIND_RELEASES,
    KIND_SIGNED_OUT, KIND_TICKET, KIND_TICKETS, Me, Placed, Planned, RefillHint, ReleasePressed,
    ReleasesAnswer, ReportCan, Reported, SignedOut, Skills, Standing, Taken, TextAdded, Ticket,
    TicketHint, Tickets, Verbatim, View,
};
use obeya_core::decide::apis::ApiVersion;
use obeya_core::outcomes::{Down, Fail, Refusal, Why};

/// Industry's answer when Obeya's key is missing or wrong.
pub const KEY_REFUSED: &str = "Obeya's key is missing or wrong";
/// Industry's answer on a factory's route when the person's account cannot
/// read the factory's repository.
pub const NOT_READER: &str = "Your account cannot read this factory's repository.";
/// Industry's 404 on a factory's releases when it plans none.
pub const NO_RELEASES: &str = "This factory plans no releases.";
/// Industry's 409 on a keyed comment while a press of the same key is
/// still on its way: nothing more was posted.
const KEY_ON_WAY: &str = "The comment with that key is already on its way.";

/// Who made the call: nobody (the one call made with no session), a
/// person, or a person on one of a factory's routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Caller {
    Nobody,
    Person,
    Factory,
}

/// Industry's statuses, one for each kind of no: the reader reads a status
/// into a `Why` by it. A status it does not name is `Failed` at 500 or
/// above, and `Other` below. The statuses are industry's word, so the
/// number is read here at the seam and never crosses into the core's
/// outcomes (R2, R4, OB-77g).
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

/// The kind of no an industry status names.
fn why_of_status(status: u16) -> Why {
    match STATUSES.iter().find(|(_, s)| *s == status) {
        Some((why, _)) => *why,
        None if status >= 500 => Why::Failed,
        None => Why::Other,
    }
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
    // A refusal keeps its kind and its sentence alone (A10): the status is
    // read into a `Why` here, at the seam, and does not travel further.
    Err(Fail::Refused(Refusal::new(
        why_of_status(status),
        said.as_deref(),
    )))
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

/// The same answer, with the account its yes names.
pub fn access_named(status: u16, bytes: &[u8]) -> Result<(Access, AccountSaid), Fail> {
    let access = access(status, bytes)?;
    let said = match access {
        Access::Granted(_) => person(status, bytes)?,
        Access::NotServed | Access::Hidden => AccountSaid::default(),
    };
    Ok((access, said))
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

/// A 409 that says a press of the same key is on its way is that, a 409
/// that carries a title and the millwright's open ask is that ask, read here
/// from its bytes, since a refusal keeps none; any other 409 is a refusal.
pub fn comment(status: u16, bytes: &[u8]) -> Result<Comment, Fail> {
    match factory::<Commented>(status, bytes) {
        Ok(c) => Ok(Comment::Posted(c)),
        Err(Fail::Refused(r))
            if r.why == Why::Conflict && r.said.as_deref() == Some(KEY_ON_WAY) =>
        {
            Ok(Comment::OnWay)
        }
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
/// comment (`: keep`) is none, and so is an event whose framing or
/// envelope does not read: what cannot be read is never acted on
/// (A6, OB-46). A ticket event whose data does not read is still a hint
/// to re-read the list (`hint_of`).
pub fn hint(bytes: &[u8]) -> Option<Hint> {
    event(bytes).and_then(|(kind, data)| hint_of(&kind, data.as_bytes()))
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

/// A hint of kind `kind` whose data is `data`. A kind whose data Obeya
/// reads (`ticket`, `refill`) is a hint only when that data reads: Obeya
/// never acts for a ticket or a release it guessed (A6, OB-46). A ticket
/// event whose data does not read still re-reads the list, as `Tickets`:
/// the event said something changed, and a list left to stand is the
/// older lie (the beta boss's F7 of 2026-11-26) — the page is told, and
/// Obeya claims no ticket number it could not read. A factory event
/// without its envelope is no hint; a kind Obeya does not act on is
/// `Other`.
pub fn hint_of(kind: &str, data: &[u8]) -> Option<Hint> {
    // The kind words are core's, read by name: the decode matches the
    // type it reads into and writes no kind of its own (R1).
    match kind {
        k if k == KIND_TICKETS => Some(Hint::Tickets),
        k if k == KIND_QUEUE => Some(Hint::Queue),
        k if k == KIND_RELEASES => Some(Hint::Releases),
        k if k == KIND_TICKET => Some(
            Verbatim::parse(data)
                .ok()
                .and_then(|d| d.read::<TicketHint>())
                .map_or(Hint::Tickets, |t| Hint::Ticket(t.issue)),
        ),
        k if k == KIND_REFILL => Verbatim::parse(data)
            .ok()
            .and_then(|d| d.read::<RefillHint>())
            .map(Hint::Refill),
        k if k == KIND_SIGNED_OUT => Some(Hint::SignedOut),
        k => match (FACTORY_EVENTS.iter().find(|n| **n == k), envelope(data)) {
            (Some(name), Some(envelope)) => Some(Hint::Factory { name, envelope }),
            (None, _) => Some(Hint::Other),
            (Some(_), None) => None,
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

/// The APIs industry serves and the version of each, as its answers say
/// them: `obeya=2.0,view-list=2.0`, pairs of a name and a `major.minor`
/// joined by commas, in any order. A name is lowercase letters, digits and
/// dashes. Anything else is none, so what does not read is never taken as
/// a fit: an empty value, a space, a pair without its `=`, a version that
/// is not plain `major.minor`, or a name said twice.
pub fn served_apis(value: &str) -> Option<BTreeMap<String, ApiVersion>> {
    let mut apis = BTreeMap::new();
    for pair in value.split(',') {
        let (name, version) = pair.split_once('=')?;
        let named = !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !named {
            return None;
        }
        let version = version.parse::<ApiVersion>().ok()?;
        if apis.insert(name.to_owned(), version).is_some() {
            return None;
        }
    }
    Some(apis)
}

#[cfg(test)]
mod tests {
    use super::served_apis;
    use obeya_core::decide::apis::ApiVersion;

    #[test]
    fn industrys_value_reads_in_any_order() {
        let read = served_apis("obeya=2.0,view-list=2.0,a2ui=2.0,gateway=2.13").unwrap();
        let got: Vec<(&str, ApiVersion)> = read.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        assert_eq!(
            got,
            [
                ("a2ui", ApiVersion::new(2, 0)),
                ("gateway", ApiVersion::new(2, 13)),
                ("obeya", ApiVersion::new(2, 0)),
                ("view-list", ApiVersion::new(2, 0)),
            ]
        );
        assert_eq!(
            served_apis("gateway=2.0,obeya=2.0"),
            served_apis("obeya=2.0,gateway=2.0")
        );
        assert_eq!(served_apis("obeya=2.0").map(|m| m.len()), Some(1));
    }

    #[test]
    fn a_value_that_is_not_plain_reads_as_none() {
        for bad in [
            "",
            ",",
            "obeya=2.0,",
            ",obeya=2.0",
            "obeya=2.0,,gateway=2.0",
            "obeya",
            "obeya=",
            "=2.0",
            "obeya=2",
            "obeya=2.0.1",
            "obeya=02.0",
            "obeya=2.00",
            "obeya=-2.0",
            "obeya=+2.0",
            "obeya= 2.0",
            "obeya =2.0",
            " obeya=2.0",
            "obeya=2.0 ",
            "obeya=2.0, gateway=2.0",
            "obeya=2.0;gateway=2.0",
            "Obeya=2.0",
            "obe_ya=2.0",
            "obeya=2.0=1",
            "obeya=4294967296.0",
            "obeya=2.0,obeya=2.0",
            "obeya=2.0,obeya=2.1",
        ] {
            assert_eq!(served_apis(bad), None, "{bad:?}");
        }
    }
}
