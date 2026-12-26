//! Obeya's API for its pages (spec section 5): JSON in and out, the person
//! by their cookie, every write from the page itself, every factory read
//! only for a person industry says may read it. Another person's chat,
//! line or file is "not here", never "forbidden".
//!
//! The handlers are split by subject (R5, #392): the chats in `chats`, a
//! draft's filing and the files in `files`, the tickets in `tickets`, the
//! releases' replies in `releases` and the commands in `commands`. The
//! route table, the body limits, the session, signout and clearing, the
//! state, search, the live stream and the helpers every part reads stay
//! here. The modules are private and only the route table calls them.

mod chats;
mod commands;
mod files;
mod releases;
mod tickets;

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper::{Method, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use self::chats::{chat_view, choose, draft, keep, new_chat, pin, press_line, remove, say};
use self::commands::{add_command, remove_command, share_command};
use self::files::{file, read, upload};
use self::releases::{releases_reply, written};
use self::tickets::{comment, debug_output, report, session_log, ticket_chat, view};
use super::at_work::Here;
use super::chat;
use super::requests::{
    AnchorsBody, ApplyBody, Body, ClearAsk, MoveBody, ReleaseBody, SessionAsk, TicketAct, Versioned,
};
use super::sign_in::By;
use super::{App, Out, Who, Within, error, json_reply, ok, sign_in, store_failed};
use crate::live::{ChannelBody, KEEP_OPEN, News};
use obeya_core::answers::{Board, ReleasesAnswer};
use obeya_core::asks::{ApplyAsk, MoveAsk, Place, ReleaseKind, ReportAsk};
use obeya_core::bridge::{date_said, day_said};
use obeya_core::decide;
use obeya_core::decide::releases::{Slot, Write};
use obeya_core::decide::standing::Shut;
use obeya_core::outcomes::{Down, Fail, Why};
use obeya_port::industry::On;
use obeya_port::store::{Anchors, Chat, ChatKind, Command, Kept, Line, Owner, Speaker, Summary};

const KEEP_ALIVE: Duration = Duration::from_secs(15);
const STREAM_LIFE: Duration = Duration::from_secs(600);
const SEARCH_MAX: usize = 50;
/// A search of the person's chats that cannot be read, as the page shows it.
const SEARCH_UNREAD: &str = "Search cannot be read just now.";

type R = Response<Out>;

fn bad(why: &str) -> R {
    error(StatusCode::BAD_REQUEST, why)
}

fn not_here() -> R {
    error(StatusCode::NOT_FOUND, super::NOT_HERE)
}

fn stale(version: u32) -> R {
    let mut said = super::Said::why(super::STALE);
    said.stale = Some(true);
    said.version = Some(version);
    json_reply(StatusCode::CONFLICT, &said)
}

/// What a request whose body does not read as its route's says, where the
/// route has no sentence of its own.
const NOT_READ: &str = "The request does not read as the page sends it.";
/// What both JSON routes say about a body that does not read as an object.
const NOT_JSON: &str = "The request must be a JSON object.";

/// The body read as the route's request `T`; one that does not read is
/// refused with `why`.
fn asked<T: DeserializeOwned>(body: &Body, why: &str) -> Result<T, R> {
    body.read().ok_or_else(|| bad(why))
}

fn version_of(body: &Body) -> Result<u32, R> {
    asked::<Versioned>(body, "The request names no version of the chat.").map(|v| v.version)
}

/// The most a request's body may be, by its route's method and shape: a
/// file's upload (`POST f/<f>/chats/<cid>/files`) with attachments on, and a
/// debug output filed as an issue (`POST f/<f>/t/<n>/report`) with the
/// setting on, carry more than any other request, which takes
/// [`BODY_MAX`], whatever its path ends with (the blind review's
/// finding B). Matched on the path, the method in the guard, so the
/// route table below does not read these as arms.
fn body_max(app: &App, method: &Method, s: &[&str]) -> usize {
    let posted = *method == Method::POST;
    match s {
        ["f", _, "chats", _, "files"] if posted && app.config.obeya.attachments => UPLOAD_MAX,
        ["f", _, "t", _, "report"] if posted && app.experimental() => REPORT_MAX,
        _ => BODY_MAX,
    }
}

/// What any request but the two above takes.
pub(super) const BODY_MAX: usize = 64 << 10;
/// An attachment of [`decide::limits::FILE_BYTES`], as base64 (a third
/// more), with room for the JSON around it: 14 MiB.
const UPLOAD_MAX: usize = decide::limits::FILE_BYTES + (4 << 20);
/// A debug output of [`ReportAsk::OUTPUT_MAX`], escaped as JSON (at most
/// six times as long, a control character written as `\u0000`), with the
/// person's words (D17): about 5.7 MiB, under the 16 MiB industry's relay
/// passes on of a call.
const REPORT_MAX: usize = 6 * ReportAsk::OUTPUT_MAX + BODY_MAX;
// What the room is shown of a debug output, one answer at the most, can
// always be filed.
const _: () = assert!(ReportAsk::OUTPUT_MAX == decide::limits::ANSWER_BYTES);

pub(super) async fn route<B>(
    app: &Arc<App>,
    method: &Method,
    rest: &[String],
    q: Option<&str>,
    headers: &HeaderMap,
    body: B,
) -> R
where
    B: hyper::body::Body + Send + 'static,
    B::Data: Send,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let s: Vec<&str> = rest.iter().map(String::as_str).collect();
    let writes = matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let door = app.door_session(headers).is_some();
    // A call relayed through industry's door is the room's view of one
    // factory: it reaches that factory's routes alone, never the person's
    // own (who they are, signing out, clearing every factory, signing
    // in). Obeya holds this itself, whatever the host checks.
    if door && !matches!(s.as_slice(), ["f", f, ..] if !f.is_empty()) {
        return super::not_found();
    }
    // A write relayed through industry's door is the person's own press
    // in the room: industry's shell took it only from its own page.
    if writes && !app.is_from_page(headers) && !door {
        return error(StatusCode::FORBIDDEN, super::NOT_FROM_PAGE);
    }
    // The person and standing answer before one byte of the body is
    // buffered (audit F3): Obeya holds no body of an anonymous or
    // unauthorised request. The body is read before the route is matched,
    // so a path that answers 404 below has had its body read, to
    // [`BODY_MAX`]: only the upload and the report routes take more
    // (`body_max`), and a GET's is not read. The sign-in asks first
    // because it is the route with no person yet; its body is the small
    // code and verifier.
    if let (&Method::POST, ["session"]) = (method, s.as_slice()) {
        let raw = match app.body(body, BODY_MAX, Within::Body).await {
            Ok(raw) => raw,
            Err(r) => return r,
        };
        let Some(body) = Body::of(&raw) else {
            return bad(NOT_JSON);
        };
        return session(app, &body).await;
    }
    let (who, st, mut here) = match comes_in(app, headers, &s).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    // A file's upload to the person's own chat, with attachments on, may
    // take longer than any other body (F3), in one of the places for slow
    // uploads. Whatever does not match is read as every body is, and
    // `upload` still makes its own checks after the read.
    // Matched on the path, the method in the guard, so the route table
    // below does not read it as an arm.
    let within = match s.as_slice() {
        ["f", f, "chats", cid, "files"]
            if *method == Method::POST
                && app.config.obeya.attachments
                && own(app, &who, f, cid).is_ok() =>
        {
            app.upload_limit()
        }
        _ => Within::Body,
    };
    let reading = tokio::time::Instant::now();
    // No route reads a GET's body, so it is not read at all.
    let raw = if *method == Method::GET {
        Bytes::new()
    } else {
        let read = tokio::select! {
            biased;
            () = here.over() => return sign_in(),
            read = app.body(body, body_max(app, method, &s), within) => read,
        };
        match read {
            Ok(raw) => raw,
            Err(r) => return r,
        }
    };
    // A read that took longer than any other body may has checks that are
    // as old as it: the person may have signed out, or lost the factory,
    // while it came. So they are asked again before anything of it is
    // kept. A quicker read goes on as it always has.
    let (who, st, mut here) = if reading.elapsed() > super::BODY_LIMIT {
        drop(here);
        match comes_in(app, headers, &s).await {
            Ok(p) => p,
            Err(r) => return r,
        }
    } else {
        (who, st, here)
    };
    let Some(body) = Body::of(&raw) else {
        return bad(NOT_JSON);
    };
    tokio::select! {
        biased;
        () = here.over() => sign_in(),
        r = answered(app, &who, st, method, (&s, q), &body) => r,
    }
}

/// [`person`], at work on their file from here on: what the request does ends
/// when the file goes to somebody's account, and does not begin after that.
async fn comes_in(
    app: &Arc<App>,
    headers: &HeaderMap,
    s: &[&str],
) -> Result<(Who, Option<crate::session::Standing>, Here), R> {
    let (who, st) = person(app, headers, s).await?;
    let here = app.at_work.enter(&who.owner);
    if app.fixture().is_none() && !app.sessions.is_of(&who.id, &who.owner, app.now()) {
        return Err(sign_in());
    }
    Ok((who, st, here))
}

/// The answer to `who` on the route of a path's parts and its query.
async fn answered(
    app: &Arc<App>,
    who: &Who,
    st: Option<crate::session::Standing>,
    method: &Method,
    (s, q): (&[&str], Option<&str>),
    body: &Body,
) -> R {
    match (method, s) {
        (&Method::GET, ["me"]) => ok(&json!({"login": who.owner.login()})),
        (&Method::POST, ["signout"]) => signout(app, who).await,
        (&Method::POST, ["history", "clear"]) => clear(app, who, None, body).await,
        (_, ["f", f, rest @ ..]) => {
            let f = (*f).to_owned();
            match st {
                Some(st) => factory(app, who, &f, st, method, rest, q, body).await,
                // The shape this arm matches is the shape that asked for
                // standing: no factory name, no answer.
                None => super::not_found(),
            }
        }
        _ => super::not_found(),
    }
}

/// Who a request is from, and their standing on the factory its path
/// names, or the answer to give instead: asked before the body is read,
/// and again after a read that took longer than any other body may.
async fn person(
    app: &Arc<App>,
    headers: &HeaderMap,
    s: &[&str],
) -> Result<(Who, Option<crate::session::Standing>), R> {
    let who = app.who(headers).await?;
    // The person's standing on the factory, asked by its name from the
    // path, as the f route below has always asked it for its own person.
    let st = if matches!(s.first().copied(), Some("f")) && s.len() >= 2 {
        match app.standing(&who, s[1]).await {
            Ok(st) => Some(st),
            Err(sh) => return Err(super::shut(sh)),
        }
    } else {
        None
    };
    Ok((who, st))
}

fn with_cookie(mut r: R, cookie: &str) -> R {
    if let Ok(v) = HeaderValue::from_str(cookie) {
        r.headers_mut().insert(header::SET_COOKIE, v);
    }
    r
}

fn unreserved(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}

async fn session(app: &Arc<App>, body: &Body) -> R {
    if let Some(w) = app.fixture() {
        return ok(&json!({"login": w.login()}));
    }
    let SessionAsk { code, verifier } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let (code, verifier) = (code.as_str(), verifier.as_str());
    if code.is_empty() || code.len() > 256 || !unreserved(code) {
        return sign_in();
    }
    if !(43..=128).contains(&verifier.len()) || !unreserved(verifier) {
        return sign_in();
    }
    let frame = match app.industry.take(code, verifier).await {
        Ok(t) if !t.session.is_empty() => t.session,
        Err(Fail::Refused(r)) if r.why == Why::Denied => return sign_in(),
        Ok(_) | Err(_) => return error(StatusCode::BAD_GATEWAY, super::DOWN),
    };
    let frame = frame.as_str();
    let me = match app.industry.me(frame).await {
        Ok(m) if !m.login.is_empty() => m,
        Err(Fail::Down(Down::Unreachable | Down::Unheard | Down::NotReader)) => {
            return error(StatusCode::BAD_GATEWAY, super::DOWN);
        }
        Ok(_) | Err(_) => return sign_in(),
    };
    let (owner, id) = match app.signs_in(&me, frame, By::Cookie).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    with_cookie(ok(&json!({"login": owner.login()})), &app.cookie(&id, None))
}

async fn signout(app: &Arc<App>, who: &Who) -> R {
    if app.fixture().is_none() {
        let _ = app.industry.sign_out(&who.industry).await;
        app.sessions.end(&who.id);
    }
    with_cookie(ok(&json!({"signed_out": true})), &app.cookie("", Some(0)))
}

/// Clears the person's history in every factory that they may read now, or,
/// with `factory`, in that one alone, whose route has asked for it: the
/// embedded room view reaches only its factory's routes, as `route` refuses
/// every other path of a call through the door.
async fn clear(app: &Arc<App>, who: &Who, factory: Option<&str>, body: &Body) -> R {
    let confirmed = body
        .read::<ClearAsk>()
        .is_some_and(|a| a.confirm == "clear");
    if !confirmed {
        return bad("Clearing needs its confirmation.");
    }
    // The place first, so the removal does not wait for one after the yes.
    let Some(place) = app.file_place().await else {
        return store_failed();
    };
    let of = match factory {
        Some(f) => vec![f.to_owned()],
        None => match readable(app, who).await {
            Ok(of) => of,
            Err(r) => return r,
        },
    };
    // The whole one alone can leave something, and says whether it did.
    let whole = factory.is_none();
    let who = who.clone();
    // A clearing under way is not cut: a take-over waits for it.
    let here = app.at_work.enter(&who.owner);
    app.file_task(place, move |app| {
        let _here = here;
        cleared(app, &who, &of, whole)
    })
    .await
}

/// The factories with something of the person's history that industry says
/// they may read, asked now with their own session and not taken from an
/// answer kept from before, as what goes cannot be brought back. One that
/// Obeya no longer serves can't be asked for, so it stays. When none may
/// go and industry did not answer for one, the clearing says so.
async fn readable(app: &Arc<App>, who: &Who) -> Result<Vec<String>, R> {
    let all = app
        .stores
        .factories(&who.owner)
        .map_err(|_| store_failed())?;
    let mut asks = tokio::task::JoinSet::new();
    for f in all {
        if app.config.factories.contains_key(&f) {
            let (app, who) = (Arc::clone(app), who.clone());
            asks.spawn(async move {
                app.session_may_read_now(&who.industry, &f)
                    .await
                    .map(|()| f)
            });
        }
    }
    let heard = asks.join_all().await;
    let over = app.fixture().is_none() && !app.sessions.alive(&who.id, app.now());
    if over || heard.contains(&Err(Shut::SignIn)) {
        return Err(sign_in());
    }
    let down = heard.contains(&Err(Shut::Down));
    let mut of: Vec<String> = heard.into_iter().flatten().collect();
    of.sort();
    if of.is_empty() && down {
        return Err(error(StatusCode::BAD_GATEWAY, super::DOWN));
    }
    Ok(of)
}

/// A confirmed clearing of the factories in `of`, whole: it does not stop
/// when its caller goes away.
fn cleared(app: &App, who: &Who, of: &[String], whole: bool) -> R {
    let of: Vec<&str> = of.iter().map(String::as_str).collect();
    // The chats the pages are told are gone; chats that cannot be read
    // stop the clearing before anything is removed.
    let mut listed: Vec<(&str, Vec<String>)> = Vec::new();
    for f in &of {
        match app.stores.chats(&who.owner, f) {
            Ok(chats) => listed.push((f, chats.into_iter().map(|c| c.cid).collect())),
            Err(_) => return store_failed(),
        }
    }
    // Memory first: a refusal leaves everything as it was, and a store
    // that fails after it leaves nothing that search still finds. With no
    // factory to clear, the store still takes the bytes no row names.
    if app.memory.clear(&who.owner, Some(&of)).is_err() {
        return store_failed();
    }
    // A failure keeps every row, but some or all of the files' bytes may
    // already be gone, and a retry finishes; a step after its commit that
    // fails is said in the log, and the history is gone all the same.
    let is_whole;
    let out = match app.stores.clear(&who.owner, Some(&of)) {
        Ok(r) => {
            is_whole = r.after.is_none();
            if let Some(e) = r.after {
                app.warn(format_args!(
                    "tehas-obeya: a history was cleared; after it, {e}"
                ));
            }
            r.done
        }
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, super::HISTORY_FORGOTTEN),
    };
    for (f, chats) in listed {
        for cid in chats {
            chat_gone(app, who, f, &cid);
        }
        app.send_needs(&who.owner, f);
    }
    let mut said = json!({"removed": {"chats": out.chats, "drafts": out.drafts, "pins": out.pins, "recent": out.recent}});
    if whole {
        // Read from what is there now, so what came into another factory
        // meanwhile is said too. A list that cannot be read is no promise
        // that nothing is left.
        let left = app.stores.factories(&who.owner);
        said["left"] = json!(left.map_or(true, |l| l.iter().any(|f| !of.contains(&f.as_str()))));
    }
    let answer = ok(&said);
    if is_whole {
        return answer;
    }
    let words = match of.as_slice() {
        _ if whole && said["left"] == json!(false) => "Your chats are removed.".to_owned(),
        [] => "You have no chats to clear here.".to_owned(),
        [one] => format!("Your chats in {one} are removed."),
        [most @ .., last] => format!("Your chats in {} and {last} are removed.", most.join(", ")),
    };
    // Where nothing was there to clear, "them" would mean nothing.
    let it = match said["left"] == json!(true) && of.is_empty() {
        true => OF_YOURS,
        false => "them",
    };
    let gone = Gone {
        done: said,
        words: &words,
        it,
    };
    once_gone(app, who, answer, gone)
}

#[allow(clippy::too_many_arguments)]
async fn factory(
    app: &Arc<App>,
    who: &Who,
    f: &str,
    st: crate::session::Standing,
    method: &Method,
    rest: &[&str],
    q: Option<&str>,
    body: &Body,
) -> R {
    match (method, rest) {
        (&Method::GET, ["state"]) => state(app, who, f, &st).await,
        (&Method::POST, ["history", "clear"]) => clear(app, who, Some(f), body).await,
        (&Method::GET, ["tickets"]) => match app.refresh(f, &who.industry).await {
            Ok(c) => ok(&json!({
                "tickets": c.list, "generatedAt": c.generated,
                "left_out": c.left_out, "places_unread": c.places_unread,
            })),
            Err(d) => app.down(who, d),
        },
        (&Method::GET, ["releases"]) => match app.industry.releases(on(who, f)).await {
            Ok(Board::Read(mut a)) => {
                a.doc.plain_presses();
                a.doc.plain_left_out();
                releases_reply(app, who, Ok(a))
            }
            // A factory that plans no releases, its milestones kept by hand or
            // none at all: the page reads it as an empty plan, not as a
            // factory it cannot reach.
            Ok(Board::NotPlanned { said }) => {
                let mut body = super::Said::why(said);
                body.planned = Some(false);
                json_reply(StatusCode::NOT_FOUND, &body)
            }
            Err(e) => releases_reply::<ReleasesAnswer>(app, who, Err(e)),
        },
        (&Method::POST, ["releases", "plan"]) => {
            releases_reply(app, who, app.industry.plan(on(who, f)).await)
        }
        (&Method::POST, ["releases", "apply"]) => {
            let ask = match asked::<ApplyBody>(body, NOT_READ) {
                Ok(a) => ApplyAsk { basis: a.basis },
                Err(r) => return r,
            };
            written(
                app,
                who,
                f,
                Write::Apply,
                app.industry.apply(on(who, f), &ask).await,
            )
        }
        // The two presses of a release (D10), as the person: neither merges
        // on its own.
        (&Method::POST, ["releases", step @ ("prepare" | "release")]) => {
            let kind = body.read::<ReleaseBody>();
            let Some(kind) = kind.and_then(|b| ReleaseKind::of(&b.kind)) else {
                return bad("A release press names a minor or a patch.");
            };
            let (write, pressed) = if *step == "prepare" {
                (Write::Prepare, app.industry.prepare(on(who, f), kind).await)
            } else {
                (Write::Release, app.industry.release(on(who, f), kind).await)
            };
            written(app, who, f, write, pressed)
        }
        (&Method::POST, ["releases", "move"]) => {
            let sent = body.read::<MoveBody>();
            let Some((m, to)) = sent.and_then(|m| Slot::of(&m.to).map(|to| (m, to))) else {
                return bad("A move names a ticket or an epic and a release.");
            };
            // Frozen work is the person's to move too (D5): industry keeps
            // its work going wherever it is put.
            let ask = MoveAsk {
                pin: m.pin,
                to: Place::Slot(to),
                // No place given is the end of the release, as industry
                // takes it.
                at: m.at,
                // The board the drag was made on, so a move that lands after
                // someone else's is refused rather than made elsewhere.
                basis: m.basis,
            };
            let moved = app.industry.move_unit(on(who, f), &ask).await;
            written(app, who, f, Write::Move, moved)
        }
        (&Method::POST, ["chats"]) => new_chat(app, who, f),
        (&Method::GET, ["chats", cid]) => chat_view(app, who, f, cid),
        (&Method::DELETE, ["chats", cid]) => remove(app, who, f, cid, body).await,
        (&Method::POST, ["chats", cid, "say"]) => say(app, who, f, cid, body).await,
        (&Method::POST, ["chats", cid, "choose"]) => choose(app, who, f, cid, body).await,
        (&Method::POST, ["chats", cid, "press"]) => press_line(app, who, f, cid, body).await,
        (&Method::PATCH, ["chats", cid, "draft"]) => draft(app, who, f, cid, body),
        (&Method::POST, ["chats", cid, "draft", "file"]) => file(app, who, f, cid, body, &st).await,
        (&Method::POST, ["chats", cid, "draft", "keep"]) => keep(app, who, f, cid, body),
        (&Method::POST, ["chats", cid, "pin"]) => pin(app, who, f, cid, body),
        (&Method::POST, ["chats", cid, "read"]) => read(app, who, f, cid).await,
        (&Method::POST, ["chats", cid, "files"]) => upload(app, who, f, cid, body).await,
        (&Method::GET, ["t", n]) => match decide::refs::ticket_number(n) {
            Some(n) => ticket_chat(app, who, f, n).await,
            None => super::not_found(),
        },
        (&Method::GET, ["t", n, "view"]) => match decide::refs::ticket_number(n) {
            Some(n) => view(app, who, f, n).await,
            None => super::not_found(),
        },
        (&Method::GET, ["t", n, "session"]) => match decide::refs::ticket_number(n) {
            Some(n) => session_log(app, who, f, n, q).await,
            None => super::not_found(),
        },
        (&Method::POST, ["t", n, "act"]) => match decide::refs::ticket_number(n) {
            Some(n) => {
                let done = match asked::<TicketAct>(body, chat::NOT_A_PRESS) {
                    // Closing has its own checks, and only the page's dialog
                    // sends it.
                    Ok(TicketAct::Close(c)) => chat::close(app, who, f, n, &c).await,
                    Ok(TicketAct::Press(p)) => chat::press(app, who, f, n, &p, None).await,
                    Err(r) => return r,
                };
                match done {
                    Ok(done) => ok(&done),
                    Err(r) => r,
                }
            }
            None => super::not_found(),
        },
        // The debug output and its filing (D17): with the setting off they
        // are not here at all.
        (&Method::GET, ["t", n, "debug"]) if app.experimental() => {
            match decide::refs::ticket_number(n) {
                Some(n) => debug_output(app, who, f, n, q).await,
                None => super::not_found(),
            }
        }
        (&Method::POST, ["t", n, "report"]) if app.experimental() => {
            match decide::refs::ticket_number(n) {
                Some(_) => report(app, who, f, body).await,
                None => super::not_found(),
            }
        }
        (&Method::POST, ["t", n, "comment"]) => match decide::refs::ticket_number(n) {
            Some(n) => comment(app, who, f, n, body).await,
            None => super::not_found(),
        },
        (&Method::GET, ["search"]) => search(app, who, f, q),
        (&Method::PUT, ["anchors"]) => {
            let AnchorsBody { tasks, milestones } = match asked(body, NOT_READ) {
                Ok(a) => a,
                Err(r) => return r,
            };
            match app
                .stores
                .set_anchors(&who.owner, f, &Anchors { tasks, milestones })
            {
                Ok(()) => ok(&json!({"tasks": tasks, "milestones": milestones})),
                Err(_) => store_failed(),
            }
        }
        // The tour was offered: it opens on its own only once.
        (&Method::POST, ["toured"]) => match app.stores.set_toured(&who.owner, Some(app.now())) {
            Ok(()) => ok(&json!({"toured": true})),
            Err(_) => store_failed(),
        },
        (&Method::POST, ["commands"]) => add_command(app, who, f, body).await,
        (&Method::PATCH, ["commands", name]) => share_command(app, who, f, name, body).await,
        (&Method::DELETE, ["commands", name]) => remove_command(app, who, f, name).await,
        (&Method::GET, ["live"]) => live(app, who, f),
        _ => super::not_found(),
    }
}

/// The person's frame session at industry, on factory `f`.
fn on<'a>(who: &'a Who, f: &'a str) -> On<'a> {
    On {
        session: &who.industry,
        factory: f,
    }
}

/// The commands the person may call in `f`: none, and the server logs why,
/// when their own or the shared ones cannot be read, never only part of
/// them.
fn commands(app: &App, owner: &Owner, f: &str) -> Option<Vec<Command>> {
    let mut out: Vec<Command> = decide::commands::BUILTIN
        .iter()
        .map(|(n, t)| Command {
            name: (*n).to_owned(),
            text: (*t).to_owned(),
            by: None,
            cid: None,
            shared: false,
            builtin: true,
        })
        .collect();
    let own = app.stores.commands(owner, f).ok()?;
    out.extend(own);
    match app.stores.others_commands(owner, f) {
        Ok(others) => out.extend(others),
        Err(e) => {
            eprintln!("tehas-obeya: commands: {e}");
            return None;
        }
    }
    Some(out)
}

async fn state(app: &Arc<App>, who: &Who, f: &str, st: &crate::session::Standing) -> R {
    // Needs come from the tickets; without them the chats still show, and
    // the page is told the factory cannot be read now.
    let readable = app
        .tickets_fresh(f, &who.industry, decide::limits::TICKETS_FRESH_FOR_STATE_MS)
        .await
        .is_ok();
    // What cannot be read fails the state, never an empty list. The chats
    // are read first, so a person whose store cannot be opened is refused
    // here, as the leading opening refused them (hard rule 4): every part
    // of the state opens the same file through the port.
    let Ok(chats) = app.stores.chats(&who.owner, f) else {
        return store_failed();
    };
    let Some(chats) = chats
        .iter()
        .take(decide::limits::CHATS_LISTED)
        .map(|c| app.summary(&who.owner, c))
        .collect::<Option<Vec<Summary>>>()
    else {
        return store_failed();
    };
    // To everybody alike who has no chat then, so it does not tell that there
    // are any.
    let notice = match app.stores.no_longer_opens(&who.owner) {
        Ok(since) => since.map(|since| {
            format!(
                "Chats from before {} no longer open by themselves. If you miss some, ask \
                     whoever runs Obeya.",
                date_said(since)
            )
        }),
        Err(_) => return store_failed(),
    };
    let (Ok(anchors), Ok(recent), Ok(pins)) = (
        app.stores.anchors(&who.owner, f),
        app.stores.recent(&who.owner, f),
        app.stores.pins(&who.owner, f),
    ) else {
        return store_failed();
    };
    let recent: Vec<Value> = recent
        .into_iter()
        .map(|(n, at)| json!({"n": n, "at": at}))
        .collect();
    let (Some(needs), Some(commands)) = (app.needs(&who.owner, f), commands(app, &who.owner, f))
    else {
        return store_failed();
    };
    let mut said = json!({
        "login": who.owner.login(), "factory": f, "attachments": app.config.obeya.attachments, "canFile": st.can_file,
        "experimental": app.experimental(),
        "readable": readable,
        "chats": chats, "pins": pins,
        "anchors": {"tasks": anchors.tasks, "milestones": anchors.milestones}, "recent": recent,
        // A mark that cannot be read offers no tour: it is never pressed on
        // a person twice.
        "toured": app.stores.toured(&who.owner).unwrap_or(true),
        "needs": needs, "commands": commands,
    });
    if let Some(notice) = notice {
        said["notice"] = json!(notice);
    }
    ok(&said)
}

fn fresh_cid(app: &App, owner: &Owner) -> Result<String, String> {
    for _ in 0..16 {
        let bytes = crate::random::bytes::<36>(app.random())?;
        let mut it = bytes.into_iter();
        let cid = decide::refs::chat_id(|| {
            let b: [u8; 4] = [
                it.next().unwrap_or(0),
                it.next().unwrap_or(0),
                it.next().unwrap_or(0),
                it.next().unwrap_or(0),
            ];
            u32::from_le_bytes(b)
        });
        if !app.stores.has_cid(owner, &cid)? {
            return Ok(cid);
        }
    }
    Err("no free chat id".to_owned())
}

/// A new chat of `kind`, with a helper whose name none of the person's
/// chats here uses yet, while any is free.
fn make_chat(
    app: &App,
    owner: &Owner,
    f: &str,
    kind: ChatKind,
    ticket: Option<u64>,
    title: Option<String>,
) -> Result<Chat, String> {
    let cid = fresh_cid(app, owner)?;
    app.stores
        .make_chat(owner, f, &cid, kind, ticket, title, app.now())?
        .ok_or_else(|| "a fresh chat id was taken".to_owned())
}

/// A chat with its lines; lines that cannot be read fail the answer, never
/// an empty chat.
fn chat_json(app: &App, owner: &Owner, c: &Chat) -> R {
    let (Ok(lines), Some(chat)) = (app.stores.lines(owner, &c.cid), app.summary(owner, c)) else {
        return store_failed();
    };
    ok(&json!({"chat": chat, "lines": lines, "busy": app.busy(owner, &c.cid)}))
}

/// What the answer on something that a person took away says of it.
struct Gone<'a> {
    /// The answer that it is done.
    done: Value,
    /// What is done, as a sentence.
    words: &'a str,
    /// "it", "them" or [`OF_YOURS`].
    it: &'a str,
}

/// What the copy may still hold, where the press found nothing to name.
const OF_YOURS: &str = "something of yours";

impl Gone<'_> {
    /// It is done, and the copy may still hold it.
    fn but_for_the_copy(mut self, kept: Kept) -> R {
        self.done["notice"] = json!(format!("{} {}", self.words, in_the_copy(self.it, kept)));
        ok(&self.done)
    }
}

/// What a person hears of the copy that may still hold `it`: until which day.
/// A day that is past is not said, as the copy is there all the same.
fn in_the_copy(it: &str, kept: Kept) -> String {
    let until = kept.until.map(|at| format!(" until {}", day_said(at)));
    format!(
        "A safety copy may still hold {it}{}.",
        until.unwrap_or_default()
    )
}

/// `said`, the answer on something of `who`'s that is gone, unless it may
/// still be in the copy of the store from before its last change: then it is
/// done all the same, and they are told of the copy and its last day. A press
/// made again tries the copy again.
fn once_gone(app: &App, who: &Who, said: R, gone: Gone<'_>) -> R {
    match app.stores.left_in_copy_of(&who.owner) {
        Ok(None) => said,
        Ok(Some(kept)) => gone.but_for_the_copy(kept),
        Err(_) => store_failed(),
    }
}

/// The answer to a removal of a chat that is not here: one that was removed
/// before, one that never was and one of somebody else's are told and
/// reached alike, as nothing here asks which it is. The copy of the store may
/// still have something of `who`'s own, whichever chat that was of.
fn none_to_remove(app: &App, who: &Who) -> R {
    match app.stores.left_in_copy_of(&who.owner) {
        Ok(None) => not_here(),
        Ok(Some(kept)) => {
            let of_theirs = in_the_copy(OF_YOURS, kept);
            let said = format!("{} {of_theirs}", super::NOT_HERE);
            // A removal tells of the copy in `notice`, whatever it found.
            json_reply(
                StatusCode::NOT_FOUND,
                &json!({"error": said, "notice": said}),
            )
        }
        Err(_) => store_failed(),
    }
}

/// The person's chat `cid` here: another person's is never found, and a
/// store that cannot be read says so instead of the chat not being here.
fn own(app: &App, who: &Who, f: &str, cid: &str) -> Result<Chat, R> {
    if !decide::refs::is_chat_id(cid) {
        return Err(not_here());
    }
    // Fail closed, as the comment above promises: a person whose store
    // cannot be opened is refused before anything of the chat is asked,
    // as the opening did before the parts answered their ports.
    app.stores.own(&who.owner).map_err(|_| store_failed())?;
    match app.stores.chat(&who.owner, f, cid) {
        Ok(Some(c)) => Ok(c),
        Ok(None) => Err(not_here()),
        Err(_) => Err(store_failed()),
    }
}

/// The draft line of a chat: the last one with a draft card. Lines that
/// cannot be read give none, and the server logs it: the draft itself is
/// kept, and its card shows it when the chat is read again.
fn draft_line(app: &App, owner: &Owner, cid: &str) -> Option<Line> {
    match app.stores.lines(owner, cid) {
        Ok(lines) => lines.into_iter().rev().find(|l| l.data.draft.is_some()),
        Err(e) => {
            eprintln!("tehas-obeya: chat {cid}: {e}");
            None
        }
    }
}

/// Tells the person's pages that a chat is gone; only once the store has
/// removed it (hard rule 3).
fn chat_gone(app: &App, who: &Who, f: &str, cid: &str) {
    app.hub.to_person(
        &who.owner,
        f,
        News::ChatRemoved {
            cid: cid.to_owned(),
        },
    );
}

/// A search hit as the page reads it, named by its kind: a ticket of the
/// factory's or a message of the person's own chats. Not a live event.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Hit<'a> {
    Ticket {
        n: u64,
        title: &'a str,
        stage: Option<decide::state::Stage>,
        release: Option<&'a str>,
        related: bool,
        pull: Option<u64>,
    },
    Message {
        cid: String,
        seq: u64,
        title: String,
        who: String,
        snippet: String,
        at: i64,
        related: bool,
    },
}

fn search(app: &Arc<App>, who: &Who, f: &str, q: Option<&str>) -> R {
    let words = super::query(q, "q").unwrap_or_default();
    let words = words.trim();
    if words.is_empty() || words.chars().count() > decide::limits::SEARCH_CHARS {
        return ok(&json!({"tickets": [], "messages": []}));
    }
    // The hits and the releases' flag from one read (OB-118).
    let cache = app.tickets_read_of(f);
    let tickets = &cache.list;
    let hits: Vec<Hit> = decide::search::search_tickets(words, tickets)
        .into_iter()
        .take(SEARCH_MAX)
        .filter_map(|h| {
            let t = tickets.iter().find(|t| t.n == h.n)?;
            Some(Hit::Ticket {
                n: t.n,
                title: &t.title,
                stage: t.stage,
                release: t.release.as_deref(),
                related: h.related,
                pull: h.pull,
            })
        })
        .collect();
    // A store that cannot be opened is the 500 it always was, before the
    // search is asked.
    let Ok(..) = app.stores.own(&who.owner) else {
        return store_failed();
    };
    // A search that cannot be read is named, never answered as nothing
    // found: the page says so in place of the hits.
    let Some(found) = app.search_messages(&who.owner, f, words, SEARCH_MAX) else {
        eprintln!("tehas-obeya: search: the person's chats cannot be read");
        return error(StatusCode::SERVICE_UNAVAILABLE, SEARCH_UNREAD);
    };
    let mut messages: Vec<Hit> = Vec::new();
    for h in found {
        let c = match app.stores.chat(&who.owner, f, &h.cid) {
            Ok(Some(c)) => c,
            Ok(None) => continue,
            Err(_) => return error(StatusCode::SERVICE_UNAVAILABLE, SEARCH_UNREAD),
        };
        let by = match Speaker::of(&h.who) {
            Speaker::Person => format!("@{}", who.owner.login()),
            Speaker::Helper => c.helper.clone(),
            _ => "a note".to_owned(),
        };
        messages.push(Hit::Message {
            cid: h.cid,
            seq: h.seq,
            title: c.title.unwrap_or_else(|| "A new chat".to_owned()),
            who: by,
            snippet: h.snippet,
            at: h.at,
            related: h.related,
        });
    }
    // A ticket's release that could not be read is said so beside the
    // hits, so a null one is not taken for no release (OB-57).
    let places_unread = cache.places_unread;
    ok(&json!({"tickets": hits, "messages": messages, "places_unread": places_unread}))
}

/// The live stream: server-sent events, one `News` each, a comment to keep
/// it open, and an end after ten minutes, when the page connects again.
fn live(app: &Arc<App>, who: &Who, f: &str) -> R {
    let (tx, rx) = mpsc::channel::<Bytes>(64);
    let (mut mine, reach) = app.listen(f, &who.owner);
    let mut facts = app.hub.listen_factory(f);
    if let Some(w) = app.fixture() {
        Arc::clone(w).news_start();
    }
    let app2 = Arc::clone(app);
    let (who2, f2) = (who.clone(), f.to_owned());
    let (last, mut here) = (tx.clone(), app.at_work.enter(&who.owner));
    let lines = async move {
        if tx
            .send(News::Opened { at: app2.now() }.frame())
            .await
            .is_err()
        {
            return;
        }
        if let Some(r) = reach
            && tx.send(r.frame()).await.is_err()
        {
            return;
        }
        // Nothing more reaches a window whose session ended, signed out in
        // another window or idle too long.
        let gone =
            || app2.fixture().is_none() && !app2.sessions.is_of(&who2.id, &who2.owner, app2.now());
        // Nor anything more of the factory once the person may no longer
        // read it: industry refused them a read of it since, so what it said
        // is forgotten or says no. The page asks again, and is told.
        let reader = || {
            app2.fixture().is_some()
                || app2
                    .sessions
                    .last_standing(&who2.id, &f2)
                    .is_some_and(|st| st.can_read)
        };
        let signed_out = || {
            News::SessionEnded {
                error: super::SIGN_IN,
            }
            .frame()
        };
        let end = tokio::time::Instant::now() + STREAM_LIFE;
        let mut keep = tokio::time::interval(KEEP_ALIVE);
        keep.tick().await;
        loop {
            let out = tokio::select! {
                () = tokio::time::sleep_until(end) => break,
                _ = keep.tick() => Bytes::from_static(KEEP_OPEN),
                e = mine.recv() => match e {
                    // The person may no longer read the factory: this
                    // stream ends now, and the page is refused on its next.
                    Ok(e) if e.factory == f2 && e.news == News::Refused => break,
                    Ok(e) if e.factory == f2 => {
                        if let News::SessionEnded { .. } = e.news {
                            let _ = tx.send(e.news.frame()).await;
                            break;
                        }
                        e.news.frame()
                    }
                    Ok(_) => continue,
                    // What was missed may be the change of industry's reach,
                    // so the page is told how it stands now.
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        match app2.reach_now(&f2, &who2.owner) {
                            Some(n) => n.frame(),
                            None => continue,
                        }
                    }
                    Err(_) => break,
                },
                v = facts.recv() => match v {
                    // Held back: the checks below end the stream.
                    Ok(_) if !reader() => Bytes::new(),
                    Ok(v) => {
                        if let News::TicketsChanged { .. } = v
                            && !gone()
                        {
                            // What is theirs goes by the login they have now.
                            let owner = app2.sessions.owner_of(&who2.id);
                            let needs = app2.needs(owner.as_ref().unwrap_or(&who2.owner), &f2);
                            if tx.send(v.frame()).await.is_err() {
                                break;
                            }
                            // Needs that cannot be read are not sent: the
                            // page keeps the last it heard.
                            match needs {
                                Some(needs) => News::NeedsChanged { needs }.frame(),
                                None => Bytes::new(),
                            }
                        } else {
                            v.frame()
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
            };
            // Asked after `out` is made and before it is sent, and not only
            // where the needs are read: the id of a session at the door may
            // be another file's by then, and `owner_of` has answered for
            // that one. `gone` says over for it, so its needs stay here.
            if gone() {
                let _ = tx.send(signed_out()).await;
                break;
            }
            if !reader() {
                break;
            }
            if tx.send(out).await.is_err() {
                break;
            }
        }
    };
    tokio::spawn(async move {
        tokio::select! {
            biased;
            // Said only where there is room: a page that reads nothing holds
            // nobody up.
            () = here.over() => {
                let over = News::SessionEnded { error: super::SIGN_IN };
                let _ = last.try_send(over.frame());
            }
            () = lines => {}
        }
    });
    let mut r = Response::new(http_body_util::BodyExt::boxed(ChannelBody(rx)));
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(crate::kinds::STREAM),
    );
    // The connection closes when its stream ends, so its live place is
    // given back and never serves other requests outside `MAX_CONNS`.
    r.headers_mut()
        .insert(header::CONNECTION, HeaderValue::from_static("close"));
    r
}
