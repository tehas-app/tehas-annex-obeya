//! The releases answered as the page reads them, and the factory's pages
//! told when a write changed them.

use hyper::StatusCode;

use super::super::{App, Who, error, json_reply, ok};
use super::{R, bad};
use crate::live::News;
use obeya_core::answers::Answered;
use obeya_core::decide;
use obeya_core::decide::releases::Write;
use obeya_core::outcomes::{Fail, Why};

/// A write to the releases answered as the page reads it, and the
/// factory's pages told when industry's outcome changed the releases.
pub(super) fn written<T>(
    app: &App,
    who: &Who,
    f: &str,
    write: Write,
    r: Result<Answered<T>, Fail>,
) -> R {
    if decide::releases::changed(write, &r) {
        app.hub.to_factory(f, News::ReleasesChanged);
    }
    releases_reply(app, who, r)
}

/// A release answer as the page reads it: industry's document in Obeya's
/// words, or what industry refused, in its words where it gave them.
pub(super) fn releases_reply<T>(app: &App, who: &Who, r: Result<Answered<T>, Fail>) -> R {
    match r {
        Ok(mut a) => {
            a.doc.plain_answer();
            ok(&a.doc)
        }
        Err(Fail::Refused(r)) => match r.why {
            Why::Conflict => {
                let mut said = super::super::Said::why(
                    r.sentence_or("The releases changed. Read them again."),
                );
                said.stale = Some(true);
                json_reply(StatusCode::CONFLICT, &said)
            }
            Why::Missing => error(StatusCode::NOT_FOUND, super::super::NO_OBEYA),
            Why::Invalid => bad(&r.sentence_or("That is not allowed.")),
            Why::Forbidden => error(
                StatusCode::FORBIDDEN,
                &r.sentence_or("That is not allowed."),
            ),
            _ => error(StatusCode::BAD_GATEWAY, super::super::DOWN),
        },
        Err(Fail::Unreadable) => error(StatusCode::BAD_GATEWAY, super::super::DOWN),
        Err(Fail::Down(d)) => app.down(who, d),
    }
}
