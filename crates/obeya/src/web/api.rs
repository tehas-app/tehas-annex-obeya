//! Obeya's API for its pages (spec section 5): JSON in and out, the person
//! by their cookie, every write from the page itself, every factory read
//! only for a person industry says may read it. Another person's chat,
//! line or file is "not here", never "forbidden".

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper::{Method, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::chat;
use super::requests::{
    AddCommandBody, AnchorsBody, ApplyBody, Body, ChooseBody, ClearAsk, CommentBody, DraftBody,
    MoveBody, PinBody, PressAsk, PressLineBody, ReleaseBody, RemoveBody, ReportBody, SayBody,
    SessionAsk, ShareBody, TicketAct, UploadBody, Versioned,
};
use super::{App, Out, Who, Within, error, json_reply, ok, sign_in, store_failed};
use crate::config::Limits;
use crate::live::{ChannelBody, KEEP_OPEN, News};
use crate::turn::{self, Mode};
use obeya_core::answers::{Answered, Board, Comment, ReleasesAnswer, SlotWord, Ticket};
use obeya_core::asks::{
    ApplyAsk, CommentAsk, FileAsk, MoveAsk, Place, ReleaseKind, ReportAsk, SubAsk,
};
use obeya_core::decide;
use obeya_core::decide::releases::{Slot, Write};
use obeya_core::outcomes::{Down, Fail, Why};
use obeya_port::industry::On;
use obeya_port::store::{
    Anchors, Chat, ChatKind, Claim, Command, Draft, File, Filed, Holding, Line, LineData, Record,
    Speaker, Stale, Summary, Use,
};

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
/// What the file routes say about a name that is not plain.
const FILE_PLAIN: &str = "A file needs a plain name.";
/// What the report route says when the output was not given, or is blank.
const NO_OUTPUT: &str = "The debug output is missing.";
/// What the filing route says when industry will not file, and gave no
/// words of its own.
const NOT_FILED: &str = "The issue could not be filed.";
/// What the two command routes say when no command of the person's bears
/// that name.
const NO_COMMAND: &str = "There is no command of yours by that name.";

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
/// finding B). Matched on the path, the method in the guard, so the page's
/// test of the router (assets/test/routes.test.mjs) does not read these as
/// arms.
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
/// twice as long), with the person's words (D17).
const REPORT_MAX: usize = 2 * ReportAsk::OUTPUT_MAX + BODY_MAX;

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
    if writes && !app.is_from_page(headers) {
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
    let (who, st) = match person(app, headers, &s).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    // A file's upload to the person's own chat, with attachments on, may
    // take longer than any other body (F3), in one of the places for slow
    // uploads. Whatever does not match is read as every body is, and
    // `upload` still makes its own checks after the read.
    // Matched on the path, the method in the guard, so the page's test of
    // the router (assets/test/routes.test.mjs) does not read it as an arm.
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
        match app.body(body, body_max(app, method, &s), within).await {
            Ok(raw) => raw,
            Err(r) => return r,
        }
    };
    // A read that took longer than any other body may has checks that are
    // as old as it: the person may have signed out, or lost the factory,
    // while it came. So they are asked again before anything of it is
    // kept. A quicker read goes on as it always has.
    let (who, st) = if reading.elapsed() > super::BODY_LIMIT {
        match person(app, headers, &s).await {
            Ok(p) => p,
            Err(r) => return r,
        }
    } else {
        (who, st)
    };
    let Some(body) = Body::of(&raw) else {
        return bad(NOT_JSON);
    };
    match (method, s.as_slice()) {
        (&Method::GET, ["me"]) => ok(&json!({"login": who.login})),
        (&Method::POST, ["signout"]) => signout(app, &who).await,
        (&Method::POST, ["history", "clear"]) => clear(app, &who, &body).await,
        (_, ["f", f, rest @ ..]) => {
            let f = (*f).to_owned();
            match st {
                Some(st) => factory(app, &who, &f, st, method, rest, q, &body).await,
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
    let who = app.who(headers)?;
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
    let login = match app.industry.me(frame).await {
        Ok(m) if !m.login.is_empty() => m.login,
        Err(Fail::Down(Down::Unreachable | Down::Unheard | Down::NotReader)) => {
            return error(StatusCode::BAD_GATEWAY, super::DOWN);
        }
        Ok(_) | Err(_) => return sign_in(),
    };
    let login = login.to_lowercase();
    let Ok(id) = app.sessions.start(app.random(), &login, frame, app.now()) else {
        return store_failed();
    };
    with_cookie(ok(&json!({"login": login})), &app.cookie(&id, None))
}

async fn signout(app: &Arc<App>, who: &Who) -> R {
    if app.fixture().is_none() {
        let _ = app.industry.sign_out(&who.industry).await;
        app.sessions.end(&who.id);
    }
    with_cookie(ok(&json!({"signed_out": true})), &app.cookie("", Some(0)))
}

async fn clear(app: &Arc<App>, who: &Who, body: &Body) -> R {
    let confirmed = body
        .read::<ClearAsk>()
        .is_some_and(|a| a.confirm == "clear");
    if !confirmed {
        return bad("Clearing needs its confirmation.");
    }
    let Some(place) = app.file_place().await else {
        return store_failed();
    };
    let who = who.clone();
    app.file_task(place, move |app| cleared(app, &who)).await
}

/// A confirmed clearing, whole: it does not stop when its caller goes away.
fn cleared(app: &App, who: &Who) -> R {
    // The chats the pages are told are gone; chats that cannot be read
    // stop the clearing before anything is removed.
    let mut gone: Vec<(String, String)> = Vec::new();
    for f in app.config.factories.keys() {
        let chats = app.stores.chats(&who.login, f);
        match chats {
            Ok(chats) => gone.extend(chats.into_iter().map(|c| (c.factory, c.cid))),
            Err(_) => return store_failed(),
        }
    }
    // Memory first: a refusal leaves everything as it was, and a store
    // that fails after it leaves nothing that search still finds.
    if app.memory.clear(&who.login).is_err() {
        return store_failed();
    }
    // A failure keeps every row, but some or all of the files' bytes may
    // already be gone, and a retry finishes; a step after its commit that
    // fails is said in the log, and the history is gone all the same.
    let out = match app.stores.clear(&who.login) {
        Ok(r) => {
            if let Some(e) = r.after {
                app.warn(format_args!(
                    "tehas-obeya: a history was cleared; after it, {e}"
                ));
            }
            r.done
        }
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, super::HISTORY_FORGOTTEN),
    };
    forget_again(app, "a history", app.memory.clear(&who.login));
    for (f, cid) in &gone {
        chat_gone(app, who, f, cid);
    }
    for f in app.config.factories.keys() {
        app.send_needs(&who.login, f);
    }
    ok(
        &json!({"removed": {"chats": out.chats, "drafts": out.drafts, "pins": out.pins, "recent": out.recent}}),
    )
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
        (&Method::POST, ["chats", cid, "read"]) => read(app, who, f, cid),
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
                Some(n) => debug_output(app, who, f, n).await,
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
                .set_anchors(&who.login, f, &Anchors { tasks, milestones })
            {
                Ok(()) => ok(&json!({"tasks": tasks, "milestones": milestones})),
                Err(_) => store_failed(),
            }
        }
        // The tour was offered: it opens on its own only once.
        (&Method::POST, ["toured"]) => match app.stores.set_toured(&who.login, Some(app.now())) {
            Ok(()) => ok(&json!({"toured": true})),
            Err(_) => store_failed(),
        },
        (&Method::POST, ["commands"]) => add_command(app, who, f, body),
        (&Method::PATCH, ["commands", name]) => share_command(app, who, f, name, body),
        (&Method::DELETE, ["commands", name]) => remove_command(app, who, f, name),
        (&Method::GET, ["live"]) => live(app, who, f),
        _ => super::not_found(),
    }
}

/// A write to the releases answered as the page reads it, and the
/// factory's pages told when industry's outcome changed the releases.
fn written<T>(app: &App, who: &Who, f: &str, write: Write, r: Result<Answered<T>, Fail>) -> R {
    if decide::releases::changed(write, &r) {
        app.hub.to_factory(f, News::ReleasesChanged);
    }
    releases_reply(app, who, r)
}

/// A release answer as the page reads it: industry's document in Obeya's
/// words, or what industry refused, in its words where it gave them.
fn releases_reply<T>(app: &App, who: &Who, r: Result<Answered<T>, Fail>) -> R {
    match r {
        Ok(mut a) => {
            a.doc.plain_answer();
            ok(&a.doc)
        }
        Err(Fail::Refused(r)) => match r.why {
            Why::Conflict => {
                let mut said =
                    super::Said::why(r.sentence_or("The releases changed. Read them again."));
                said.stale = Some(true);
                json_reply(StatusCode::CONFLICT, &said)
            }
            Why::Missing => error(StatusCode::NOT_FOUND, super::NO_OBEYA),
            Why::Invalid => bad(&r.sentence_or("That is not allowed.")),
            Why::Forbidden => error(
                StatusCode::FORBIDDEN,
                &r.sentence_or("That is not allowed."),
            ),
            _ => error(StatusCode::BAD_GATEWAY, super::DOWN),
        },
        Err(Fail::Unreadable) => error(StatusCode::BAD_GATEWAY, super::DOWN),
        Err(Fail::Down(d)) => app.down(who, d),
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
fn commands(app: &App, login: &str, f: &str) -> Option<Vec<Command>> {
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
    let own = app.stores.commands(login, f).ok()?;
    out.extend(own);
    match app.stores.shared_commands(f) {
        Ok(shared) => out.extend(
            shared
                .into_iter()
                .filter(|c| c.by.as_deref() != Some(login)),
        ),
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
    let Ok(chats) = app.stores.chats(&who.login, f) else {
        return store_failed();
    };
    let Some(chats) = chats
        .iter()
        .take(decide::limits::CHATS_LISTED)
        .map(|c| app.summary(&who.login, c))
        .collect::<Option<Vec<Summary>>>()
    else {
        return store_failed();
    };
    let (Ok(anchors), Ok(recent), Ok(pins)) = (
        app.stores.anchors(&who.login, f),
        app.stores.recent(&who.login, f),
        app.stores.pins(&who.login, f),
    ) else {
        return store_failed();
    };
    let recent: Vec<Value> = recent
        .into_iter()
        .map(|(n, at)| json!({"n": n, "at": at}))
        .collect();
    let (Some(needs), Some(commands)) = (app.needs(&who.login, f), commands(app, &who.login, f))
    else {
        return store_failed();
    };
    ok(&json!({
        "login": who.login, "factory": f, "attachments": app.config.obeya.attachments, "canFile": st.can_file,
        "experimental": app.experimental(),
        "readable": readable,
        "chats": chats, "pins": pins,
        "anchors": {"tasks": anchors.tasks, "milestones": anchors.milestones}, "recent": recent,
        // A mark that cannot be read offers no tour: it is never pressed on
        // a person twice.
        "toured": app.stores.toured(&who.login).unwrap_or(true),
        "needs": needs, "commands": commands,
    }))
}

fn fresh_cid(app: &App, login: &str) -> Result<String, String> {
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
        if !app.stores.has_cid(login, &cid)? {
            return Ok(cid);
        }
    }
    Err("no free chat id".to_owned())
}

/// A new chat of `kind`, with a helper whose name none of the person's
/// chats here uses yet, while any is free.
fn make_chat(
    app: &App,
    login: &str,
    f: &str,
    kind: ChatKind,
    ticket: Option<u64>,
    title: Option<String>,
) -> Result<Chat, String> {
    let cid = fresh_cid(app, login)?;
    app.stores
        .make_chat(login, f, &cid, kind, ticket, title, app.now())?
        .ok_or_else(|| "a fresh chat id was taken".to_owned())
}

fn new_chat(app: &Arc<App>, who: &Who, f: &str) -> R {
    // The blank chat already there is the new one; chats that cannot be
    // read make none beside them.
    let Ok(chats) = app.stores.chats(&who.login, f) else {
        return store_failed();
    };
    let mut blank = None;
    for c in chats {
        if c.kind != ChatKind::Wizard || c.title.is_some() {
            continue;
        }
        match app.stores.lines(&who.login, &c.cid) {
            Ok(l) if l.is_empty() => {
                blank = Some(c);
                break;
            }
            Ok(_) => {}
            Err(_) => return store_failed(),
        }
    }
    // A chat made whose summary then cannot be read is kept, and answers
    // the failure; the next read of the chats shows it.
    let c = match blank {
        Some(c) => c,
        None => match make_chat(app, &who.login, f, ChatKind::Wizard, None, None) {
            Ok(c) => c,
            Err(_) => return store_failed(),
        },
    };
    app.send_chat(&who.login, f, &c.cid);
    let Some(chat) = app.summary(&who.login, &c) else {
        return store_failed();
    };
    json_reply(StatusCode::CREATED, &json!({"chat": chat}))
}

/// A chat with its lines; lines that cannot be read fail the answer, never
/// an empty chat.
fn chat_json(app: &App, login: &str, c: &Chat) -> R {
    let (Ok(lines), Some(chat)) = (app.stores.lines(login, &c.cid), app.summary(login, c)) else {
        return store_failed();
    };
    ok(&json!({"chat": chat, "lines": lines, "busy": app.busy(login, &c.cid)}))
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
    app.stores.own(&who.login).map_err(|_| store_failed())?;
    match app.stores.chat(&who.login, f, cid) {
        Ok(Some(c)) => Ok(c),
        Ok(None) => Err(not_here()),
        Err(_) => Err(store_failed()),
    }
}

fn chat_view(app: &Arc<App>, who: &Who, f: &str, cid: &str) -> R {
    match own(app, who, f, cid) {
        Ok(c) => chat_json(app, &who.login, &c),
        Err(r) => r,
    }
}

async fn ticket_chat(app: &Arc<App>, who: &Who, f: &str, n: u64) -> R {
    // Fail closed: an unopenable store is refused before the opening is
    // kept, as the opening gate did. The keeping itself is a note the
    // person need not see, but a store that answers nothing must not
    // reach the chat read below with the opening lost.
    let Ok(..) = app.stores.own(&who.login) else {
        return store_failed();
    };
    if let Err(e) = app.stores.opened(&who.login, f, n, app.now()) {
        app.warn(format_args!(
            "tehas-obeya: #{n}: its opening was not kept: {e}"
        ));
    }
    match app.stores.chat_about(&who.login, f, n) {
        Ok(Some(c)) => return chat_json(app, &who.login, &c),
        Ok(None) => {}
        // A chat that cannot be read is not made again beside it.
        Err(_) => return store_failed(),
    }
    let known = match app.ticket(f, n) {
        Some(t) => Some(t),
        None => match app.refresh(f, &who.industry).await {
            Ok(c) => c.list.into_iter().find(|t| t.n == n),
            Err(d) => return app.down(who, d),
        },
    };
    let Some(t) = known else {
        return error(StatusCode::NOT_FOUND, decide::text::NO_SUCH_OPEN_TICKET);
    };
    let kind = if t.is_epic {
        ChatKind::Epic
    } else {
        ChatKind::Ticket
    };
    let c = match make_chat(app, &who.login, f, kind, Some(n), Some(t.title.clone())) {
        Ok(c) => c,
        Err(_) => return store_failed(),
    };
    for m in std::iter::once(n).chain(t.parts.iter().copied()) {
        app.unkept(
            &c.cid,
            &format!("the watch on #{m}"),
            app.stores.watch(&who.login, f, m, &c.cid),
        );
    }
    let app2 = Arc::clone(app);
    let (login, f2, cid) = (who.login.clone(), f.to_owned(), c.cid.clone());
    let delay = app.delay();
    app.work(&who.login, f, &c.cid, async move {
        tokio::time::sleep(delay).await;
        turn::run(app2, login, f2, cid, Mode::Intro).await
    });
    let c = app
        .stores
        .chat(&who.login, f, &c.cid)
        .ok()
        .flatten()
        .unwrap_or(c);
    chat_json(app, &who.login, &c)
}

/// The console of the work on ticket `n`, a piece at a time, as industry
/// reads it from the factory as the person: from `offset`, or the latest
/// piece when none is asked. What does not read is the factory not being
/// reachable, never a guess.
async fn session_log(app: &Arc<App>, who: &Who, f: &str, n: u64, q: Option<&str>) -> R {
    let offset = super::query(q, "offset").and_then(|o| o.parse::<u64>().ok());
    let on = On {
        session: &who.industry,
        factory: f,
    };
    match app.industry.console(on, n, offset).await {
        Ok(c) => match decide::console::session_piece(&c) {
            Some(p) => ok(&p),
            None => error(StatusCode::BAD_GATEWAY, super::DOWN),
        },
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            error(StatusCode::NOT_FOUND, decide::text::NO_SUCH_OPEN_TICKET)
        }
        Err(Fail::Down(d)) => app.down(who, d),
        Err(Fail::Unreadable | Fail::Refused(_)) => error(StatusCode::BAD_GATEWAY, super::DOWN),
    }
}

async fn view(app: &Arc<App>, who: &Who, f: &str, n: u64) -> R {
    let on = On {
        session: &who.industry,
        factory: f,
    };
    match app.industry.ticket(on, n).await.and_then(Ticket::read) {
        Ok(a) => {
            chat::tell_millwright(app, &who.login, f, n, &a.read.millwright.acts);
            ok(&chat::with_stage(app, f, n, &a.read.state, a.doc))
        }
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            error(StatusCode::NOT_FOUND, decide::text::NO_SUCH_OPEN_TICKET)
        }
        Err(Fail::Down(d)) => app.down(who, d),
        Err(Fail::Unreadable | Fail::Refused(_)) => error(StatusCode::BAD_GATEWAY, super::DOWN),
    }
}

async fn say(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    // Whether the ticket is frozen is read, not guessed from an empty cache:
    // a factory that cannot answer now answers DOWN, so the turn never sees
    // a stale or empty view of it. The words go through frozen or not, to
    // be kept for later (D16): the frozen answer itself is ignored.
    if c.kind == ChatKind::Ticket
        && let Err(d) = app
            .frozen_now(f, &who.industry, c.ticket.unwrap_or_default())
            .await
    {
        return app.down(who, d);
    }
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let SayBody { text, files: ids } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let text = text.trim().to_owned();
    let now = app.now();
    // A count that cannot be read is more than any limit, as before.
    let recent = app
        .stores
        .uses_since(&who.login, Use::Message, now - decide::limits::WINDOW_MS)
        .unwrap_or(u64::MAX);
    if let Err(r) = decide::limits::may_send(
        app.config.obeya.limits.messages_per_10_minutes,
        recent,
        text.chars().count(),
        ids.len(),
    ) {
        let status = match r {
            decide::limits::Refusal::Empty
            | decide::limits::Refusal::TooLong
            | decide::limits::Refusal::Files => StatusCode::BAD_REQUEST,
            _ => StatusCode::TOO_MANY_REQUESTS,
        };
        let mut said = super::Said::why(r.text());
        said.limit = Some(limit_word(r).to_owned());
        return json_reply(status, &said);
    }
    // The files are read before the version moves, so a failure leaves
    // the chat as it was for a try again.
    let Ok(files) = app.stores.files(&who.login, cid, &ids) else {
        return store_failed();
    };
    if files.len() != ids.len() {
        return not_here();
    }
    match app.stores.bump(&who.login, cid, version) {
        Ok(Ok(_)) => {}
        Ok(Err(Stale::Changed(v))) => return stale(v),
        Ok(Err(Stale::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    }
    // A message that cannot be counted is not sent, as a call to the model
    // that cannot be counted ends the turn: the limit fails closed.
    if app.stores.used(&who.login, Use::Message, 1, now).is_err() {
        return store_failed();
    }
    let mut data = LineData::default();
    if !files.is_empty() {
        data.files = Some(files.clone());
    }
    if c.kind == ChatKind::Wizard
        && c.title.is_none()
        && !text.starts_with('/')
        && text != chat::START
    {
        let title = app
            .stores
            .set_title(&who.login, cid, &decide::naming::title_from(&text));
        app.unkept(cid, "its title", title);
    } else if c.kind == ChatKind::Wizard && c.title.is_none() && text == chat::START {
        app.unkept(
            cid,
            "its title",
            app.stores.set_title(&who.login, cid, "New ticket"),
        );
    }
    let line = match app.append(&who.login, f, cid, Speaker::Person, &text, data) {
        Ok(l) => l,
        Err(_) => return store_failed(),
    };
    if text.is_empty() {
        let app2 = Arc::clone(app);
        let (login, f2, cid2) = (who.login.clone(), f.to_owned(), cid.to_owned());
        app.work(&who.login, f, cid, async move {
            tokio::time::sleep(app2.delay()).await;
            let n = files.len();
            let what = if n == 1 {
                "the file".to_owned()
            } else {
                format!("{n} files")
            };
            let said = app2.append(
                &login,
                &f2,
                &cid2,
                Speaker::Helper,
                &format!("Received {what}. They stay in this chat."),
                LineData::default(),
            );
            app2.unkept(&cid2, "the helper's line that the files came", said);
            false
        });
    } else {
        let fut = chat::respond(
            Arc::clone(app),
            who.login.clone(),
            f.to_owned(),
            cid.to_owned(),
            line.seq,
            text,
        );
        app.work(&who.login, f, cid, fut);
    }
    let version = app
        .stores
        .chat(&who.login, f, cid)
        .ok()
        .flatten()
        .map_or(version + 1, |c| c.version);
    json_reply(
        StatusCode::ACCEPTED,
        &json!({"line": line, "version": version}),
    )
}

/// The limit a refused message speaks of, by its key in `config.json`
/// where it has one, for the page.
fn limit_word(r: decide::limits::Refusal) -> &'static str {
    match r {
        decide::limits::Refusal::Empty => "empty",
        decide::limits::Refusal::TooLong => "message_chars",
        decide::limits::Refusal::Rate => Limits::MESSAGES,
        decide::limits::Refusal::Tokens => Limits::TOKENS,
        decide::limits::Refusal::Files => "files_per_message",
        decide::limits::Refusal::FilesKept => "files_kept",
        decide::limits::Refusal::BytesKept => "bytes_kept",
    }
}

async fn choose(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    if let Err(r) = own(app, who, f, cid) {
        return r;
    }
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let ChooseBody { seq, choice } = match asked(body, "A choice names its line and its choice.") {
        Ok(a) => a,
        Err(r) => return r,
    };
    let choice = choice.as_str();
    if let Err(r) = chat::choosable(app, &who.login, cid, seq, choice) {
        return r;
    }
    // Not the whole chat's version: a press depends only on its choice
    // being open, and the page may not yet have heard of a change that
    // came with the choice (decide::choices::choice_press).
    let line = match app
        .stores
        .claim_choice(&who.login, cid, version, seq, choice)
    {
        Ok(Ok((line, _))) => line,
        Ok(Err(Claim::Stale(v))) => return stale(v),
        Ok(Err(Claim::Closed)) => return error(StatusCode::CONFLICT, chat::CLOSED),
        Ok(Err(Claim::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    };
    match chat::choose(app, who, f, cid, line, choice).await {
        Ok(go) => {
            let version = app
                .stores
                .chat(&who.login, f, cid)
                .ok()
                .flatten()
                .map_or(version, |c| c.version);
            json_reply(StatusCode::ACCEPTED, &chat::Chosen { version, go })
        }
        Err(r) => r,
    }
}

async fn press_line(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    if let Err(r) = own(app, who, f, cid) {
        return r;
    }
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let PressLineBody { seq } = match asked(body, "A press names its line.") {
        Ok(a) => a,
        Err(r) => return r,
    };
    let line = match app.stores.line(&who.login, cid, seq) {
        Ok(Some(l)) => l,
        Ok(None) => return not_here(),
        Err(_) => return store_failed(),
    };
    let Some(press) = line.data.press else {
        return error(StatusCode::CONFLICT, "There is no press in that line.");
    };
    let n = press.n;
    match app.stores.bump(&who.login, cid, version) {
        Ok(Ok(_)) => {}
        Ok(Err(Stale::Changed(v))) => return stale(v),
        Ok(Err(Stale::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    }
    let act = PressAsk::from(&press.action);
    match chat::press(app, who, f, n, &act, Some(cid)).await {
        Ok(chat::Done { said, .. }) => {
            let version = app
                .stores
                .chat(&who.login, f, cid)
                .ok()
                .flatten()
                .map_or(version, |c| c.version);
            ok(&json!({"version": version, "said": said}))
        }
        Err(r) => r,
    }
}

/// The draft line of a chat: the last one with a draft card. Lines that
/// cannot be read give none, and the server logs it: the draft itself is
/// kept, and its card shows it when the chat is read again.
fn draft_line(app: &App, login: &str, cid: &str) -> Option<Line> {
    match app.stores.lines(login, cid) {
        Ok(lines) => lines.into_iter().rev().find(|l| l.data.draft.is_some()),
        Err(e) => {
            eprintln!("tehas-obeya: chat {cid}: {e}");
            None
        }
    }
}

fn draft(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    // Read before the version moves: a request refused leaves it as it was.
    let DraftBody { split, subs } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    // An unreadable draft is none to this press, as the chat's view alone
    // says it is unreadable (OB-73).
    let Some(mut d) = c.draft().cloned().filter(|d| d.filed.is_none()) else {
        return error(
            StatusCode::CONFLICT,
            "There is no draft to change in this chat.",
        );
    };
    match app.stores.bump(&who.login, cid, version) {
        Ok(Ok(_)) => {}
        Ok(Err(Stale::Changed(v))) => return stale(v),
        Ok(Err(Stale::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    }
    let has_subs = !d.subs.is_empty();
    if let Some(split) = split {
        d.split = split && has_subs;
    }
    for (s, on) in d.subs.iter_mut().zip(subs.unwrap_or_default()) {
        s.on = on;
    }
    if app.stores.set_draft(&who.login, cid, Some(&d)).is_err() {
        return store_failed();
    }
    if let Some(mut l) = draft_line(app, &who.login, cid) {
        l.data.draft = Some(d.clone());
        app.update_line(&who.login, f, cid, &l);
    }
    let version = app
        .stores
        .chat(&who.login, f, cid)
        .ok()
        .flatten()
        .map_or(version, |c| c.version);
    ok(&json!({"draft": d, "version": version}))
}

/// What is asked of industry to file draft `d`: the sub-tickets left on,
/// when it is split, and none otherwise. `draft` is its id at industry.
fn file_ask(d: &Draft, draft: String) -> FileAsk {
    let subs = if d.split {
        d.subs
            .iter()
            .filter(|s| s.on)
            .map(|s| SubAsk {
                title: s.title.clone(),
                body: s.body.clone(),
            })
            .collect()
    } else {
        Vec::new()
    };
    FileAsk {
        draft,
        kind: d.kind.word().to_owned(),
        title: d.title.clone(),
        body: d.body.clone(),
        epic: d.epic,
        subs,
    }
}

async fn file(
    app: &Arc<App>,
    who: &Who,
    f: &str,
    cid: &str,
    body: &Body,
    st: &crate::session::Standing,
) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if !st.can_file {
        return error(
            StatusCode::FORBIDDEN,
            "You cannot file tickets for this factory.",
        );
    }
    let Some(d) = c.draft().cloned().filter(|d| d.filed.is_none()) else {
        return error(
            StatusCode::CONFLICT,
            "There is nothing to file in this chat.",
        );
    };
    if c.version != version {
        return stale(c.version);
    }
    let Some(key) = app.filing_take(format!("{}/{cid}", who.login)) else {
        return error(StatusCode::CONFLICT, "This draft is being filed.");
    };
    // The whole filing is one detached task: a caller that goes away
    // mid-call must not leave the draft half-filed or the key held. The
    // task owns the filing and its key, and the person is answered as
    // soon as the task answers.
    let who = who.clone();
    let f = f.to_owned();
    let cid = cid.to_owned();
    let answer = app
        .filing_task(key, move |app| async move {
            let ask = file_ask(
                &d,
                format!("o{}{}", &obeya_store::key_of(&who.login)[..8], cid),
            );
            let on = On {
                session: &who.industry,
                factory: &f,
            };
            let filed = match app.industry.file(on, &ask).await {
                Ok(filed) => filed,
                Err(Fail::Refused(r)) => {
                    let status = match r.why {
                        Why::Conflict | Why::Invalid | Why::Forbidden => StatusCode::CONFLICT,
                        _ => StatusCode::BAD_GATEWAY,
                    };
                    let mut said = super::Said::why(r.sentence_or(super::DOWN));
                    said.version = Some(version);
                    return json_reply(status, &said);
                }
                Err(Fail::Unreadable) => return error(StatusCode::BAD_GATEWAY, super::DOWN),
                Err(Fail::Down(down)) => return app.down(&who, down),
            };
            let n = filed.number;
            let sub_ns: Vec<u64> = filed.subs.iter().map(|s| s.number).collect();
            let slot = filed.release.slot.as_ref().and_then(SlotWord::plan);
            let release = filed.release.title.clone();
            let filing = decide::filing::Filing {
                number: n,
                subs: &sub_ns,
                epic: filed.epic,
            };
            let mut d = d;
            d.filed = Some(Filed {
                number: n,
                subs: sub_ns.clone(),
            });
            // Industry filed it, so the person is answered as filed whatever these
            // writes do. Each one that fails is said, and none is sent again: a
            // second press files nothing twice (the draft id above).
            app.unkept(
                &cid,
                "filed, but the filed mark",
                app.stores.set_draft(&who.login, &cid, Some(&d)),
            );
            app.unkept(
                &cid,
                "filed, but the ticket's number",
                app.stores.set_filed(&who.login, &cid, n),
            );
            for t in std::iter::once(n).chain(sub_ns.iter().copied()) {
                app.unkept(
                    &cid,
                    &format!("filed, but the watch on #{t}"),
                    app.stores.watch(&who.login, &f, t, &cid),
                );
            }
            if let Some(mut l) = draft_line(&app, &who.login, &cid) {
                l.data.draft = Some(d);
                app.update_line(&who.login, &f, &cid, &l);
            }
            let said = app.append(
                &who.login,
                &f,
                &cid,
                Speaker::Note,
                &filing.note(&who.login),
                LineData::default(),
            );
            app.unkept(&cid, "filed, but the note that says so", said);
            let refresh = {
                let app2 = Arc::clone(&app);
                let (session, f2) = (who.industry.clone(), f.clone());
                async move {
                    let _ = app2.refresh(&f2, &session).await;
                }
            };
            app.spawn(refresh);
            chat::filed(&app, &who.login, &f, &cid, filing, slot, &release);
            let version = app
                .stores
                .chat(&who.login, &f, &cid)
                .ok()
                .flatten()
                .map_or(version, |c| c.version);
            ok(
                &json!({"number": n, "url": filed.url, "subs": sub_ns, "epic": filed.epic, "release": release, "version": version}),
            )
        })
        .await;
    match answer {
        Some(r) => r,
        None => error(StatusCode::BAD_GATEWAY, super::DOWN),
    }
}

fn keep(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if c.draft().is_none_or(|d| d.filed.is_some()) {
        return error(
            StatusCode::CONFLICT,
            "There is no draft to keep in this chat.",
        );
    }
    if c.version != version {
        return stale(c.version);
    }
    // The person's press: a write that fails is said, never answered as
    // held (Departures (R6)).
    if app.stores.set_kept(&who.login, cid, true).is_err() {
        return store_failed();
    }
    if app
        .append(
            &who.login,
            f,
            cid,
            Speaker::Note,
            "Kept as a draft. It is under Chats when you come back.",
            LineData::default(),
        )
        .is_err()
    {
        return store_failed();
    }
    let version = app
        .stores
        .chat(&who.login, f, cid)
        .ok()
        .flatten()
        .map_or(version, |c| c.version);
    ok(&json!({"version": version}))
}

fn pin(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let PinBody { on } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    if on && c.pinned_at.is_none() {
        // Pins that cannot be read are never none: a sixth never goes
        // through.
        let Ok(pins) = app.stores.pins(&who.login, f) else {
            return store_failed();
        };
        if pins.len() >= decide::limits::PINS_MAX {
            return error(StatusCode::CONFLICT, &decide::limits::pins_full());
        }
        if app
            .stores
            .set_pinned(&who.login, cid, Some(app.now()))
            .is_err()
        {
            return store_failed();
        }
    } else if !on && app.stores.set_pinned(&who.login, cid, None).is_err() {
        return store_failed();
    }
    app.send_chat(&who.login, f, cid);
    match app.stores.pins(&who.login, f) {
        Ok(pins) => ok(&json!({"pins": pins})),
        Err(_) => store_failed(),
    }
}

fn read(app: &Arc<App>, who: &Who, f: &str, cid: &str) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    if c.unread.is_some() {
        app.unkept(
            cid,
            "its read mark",
            app.stores.set_unread(&who.login, cid, None),
        );
        app.send_chat(&who.login, f, cid);
    }
    app.send_needs(&who.login, f);
    ok(&json!({"ok": true}))
}

fn kind_of(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    crate::kinds::upload_kind(&ext).unwrap_or("application/octet-stream")
}

async fn upload(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    if !app.config.obeya.attachments {
        return error(StatusCode::NOT_FOUND, "Attachments are off here.");
    }
    if let Err(r) = own(app, who, f, cid) {
        return r;
    }
    let UploadBody { name, data } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let Some(name) = name.given() else {
        return bad(FILE_PLAIN);
    };
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > decide::limits::FILE_NAME_CHARS
        || name.contains(['/', '\\', '\n'])
    {
        return bad(FILE_PLAIN);
    }
    use base64::Engine as _;
    let Some(Ok(bytes)) = data
        .given()
        .map(|d| base64::engine::general_purpose::STANDARD.decode(d))
    else {
        return bad("The file did not arrive whole.");
    };
    if bytes.len() > decide::limits::FILE_BYTES {
        let why = format!(
            "A file may be at most {} MB.",
            decide::limits::FILE_BYTES >> 20
        );
        return error(StatusCode::PAYLOAD_TOO_LARGE, &why);
    }
    // A total that cannot be read is more than any cap, as the message
    // rate's is in say: the cap fails closed.
    let held = app.stores.holding(&who.login).unwrap_or(Holding {
        files: u64::MAX,
        bytes: u64::MAX,
    });
    if let Err(r) = decide::limits::may_keep(
        held.files,
        held.bytes,
        u64::try_from(bytes.len()).unwrap_or(u64::MAX),
    ) {
        return error(StatusCode::PAYLOAD_TOO_LARGE, &r.text());
    }
    let Ok(id) = crate::random::bytes::<12>(app.random()).map(|b| obeya_core::digest::hex(&b))
    else {
        return store_failed();
    };
    let file = File {
        id,
        name: name.to_owned(),
        kind: kind_of(name).to_owned(),
        size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
    };
    let Some(place) = app.file_place().await else {
        return store_failed();
    };
    let (stores, login, cid) = (Arc::clone(&app.stores), who.login.clone(), cid.to_owned());
    let (row, now) = (file.clone(), app.now());
    let kept = super::file_calls::blocking(place, move || {
        stores.add_file(&login, &cid, &row.id, &row.name, &row.kind, &bytes, now)
    });
    match kept.await {
        Some(Ok(())) => json_reply(StatusCode::CREATED, &json!({"file": file})),
        _ => store_failed(),
    }
}

/// The chat as one comment, as the person posts it to the ticket.
fn as_comment(login: &str, c: &Chat, lines: &[Line]) -> String {
    let said: Vec<(String, String)> = lines
        .iter()
        .filter_map(|l| {
            let who = match l.who {
                Speaker::Person => format!("@{login}"),
                Speaker::Helper => c.helper.clone(),
                _ => return None,
            };
            // D14: on the ticket a shaped answer's links would be live.
            if l.data.shaped.is_some() {
                return Some((who, decide::skills::SHAPED_STAYS.to_owned()));
            }
            Some((who, l.text.clone()))
        })
        .collect();
    decide::logbook::logbook(login, &said)
}

async fn remove(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let RemoveBody { log, answers_ask } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let mut logged = None;
    if log {
        let Some(n) = c.ticket.filter(|_| c.kind != ChatKind::Wizard) else {
            return error(
                StatusCode::CONFLICT,
                "Only a chat about a ticket can be added to its logbook.",
            );
        };
        // Lines that cannot be read post no logbook entry, never an empty one.
        let Ok(lines) = app.stores.lines(&who.login, cid) else {
            return store_failed();
        };
        let text = as_comment(&who.login, &c, &lines);
        // Where the millwright asks, the logbook entry is its answer only
        // when the person has said so (A15).
        let ask = CommentAsk {
            text,
            answers_ask,
            // One key per removal intent, fixed by the chat's own id at
            // the first press: a retry sends the same key, and industry
            // answers the first press's url and posts nothing more (#463).
            key: Some(format!("chat-removal {cid}")),
        };
        let on = On {
            session: &who.industry,
            factory: f,
        };
        match app.industry.comment(on, n, &ask).await {
            Ok(Comment::Posted(c)) => logged = Some(c.url),
            Ok(Comment::OnWay) => {
                // Not posted, and nothing of the chat is touched yet: the
                // removal stays pending, and the person may press again
                // once industry's claim is no longer fresh.
                return error(
                    StatusCode::CONFLICT,
                    "The logbook entry is already on its way to the ticket. Try removing the chat again in a moment.",
                );
            }
            Ok(Comment::AskWaits(w)) => {
                let mut said = super::Said::why(
                    "The millwright waits for an answer here. This logbook entry will be taken as your answer, and it is posted on the ticket where the millwright keeps it.",
                );
                said.ask = Some(super::SaidAsk {
                    question: w.ask.question,
                    options: w.ask.options,
                });
                return json_reply(StatusCode::CONFLICT, &said);
            }
            Err(f) => return app.failed(who, f, "That is not allowed now."),
        }
    }
    let Some(place) = app.file_place().await else {
        return store_failed();
    };
    let (who, f, cid) = (who.clone(), f.to_owned(), cid.to_owned());
    app.file_task(place, move |app| removed(app, &who, &f, &cid, logged))
        .await
}

/// A chat's removal, whole, once its logbook entry is posted: it does not
/// stop when its caller goes away.
fn removed(app: &App, who: &Who, f: &str, cid: &str, logged: Option<String>) -> R {
    // Memory first, as in `clear`; the pages hear the chat is gone only
    // once the store has removed it.
    if app.memory.remove(&who.login, f, cid).is_err() {
        return store_failed();
    }
    match app.stores.remove_chat(&who.login, f, cid) {
        Ok(r) if r.done => {
            if let Some(e) = r.after {
                app.warn(format_args!(
                    "tehas-obeya: chat {cid}: removed; after it, {e}"
                ));
            }
        }
        Ok(_) => return not_here(),
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, super::CHAT_FORGOTTEN),
    }
    forget_again(
        app,
        &format!("chat {cid}"),
        app.memory.remove(&who.login, f, cid),
    );
    chat_gone(app, who, f, cid);
    app.send_needs(&who.login, f);
    ok(&json!({"removed": true, "logged": logged}))
}

/// Memory's second forgetting, once the store has removed (the refill
/// race of #262's review): a line kept between memory's first forgetting
/// and the store's commit, in memory as the store took it out, is
/// forgotten too. A failure is said in the log (R6); what was removed
/// stays removed, as the store has committed.
fn forget_again(app: &App, what: &str, forgot: Result<(), obeya_port::memory::Fail>) {
    if let Err(e) = forgot {
        app.warn(format_args!(
            "tehas-obeya: {what}: removed; forgetting it again, memory {e}"
        ));
    }
}

/// Tells the person's pages that a chat is gone; only once the store has
/// removed it (hard rule 3).
fn chat_gone(app: &App, who: &Who, f: &str, cid: &str) {
    app.hub.to_person(
        &who.login,
        f,
        News::ChatRemoved {
            cid: cid.to_owned(),
        },
    );
}

async fn comment(app: &Arc<App>, who: &Who, f: &str, n: u64, body: &Body) -> R {
    const SAY: &str = "A comment needs words, and not too many.";
    let CommentBody { text, answers_ask } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let Some(text) = text.given() else {
        return bad(SAY);
    };
    let text = text.trim();
    if text.is_empty() || !decide::logbook::comment_fits(text) {
        return bad(SAY);
    }
    let ask = CommentAsk {
        text: text.to_owned(),
        answers_ask,
        // A pressing comment: no key, so it presses every time, as before.
        key: None,
    };
    let on = On {
        session: &who.industry,
        factory: f,
    };
    match app.industry.comment(on, n, &ask).await {
        Ok(Comment::Posted(c)) => {
            let about = app.stores.chat_about(&who.login, f, n);
            if let Err(e) = &about {
                eprintln!("tehas-obeya: a chat about #{n}: {e}");
            }
            if let Ok(Some(chat)) = about {
                let said = app.append(
                    &who.login,
                    f,
                    &chat.cid,
                    Speaker::Note,
                    &format!("@{} posted a comment on #{n}", who.login),
                    LineData::default(),
                );
                app.unkept(&chat.cid, "the note of a comment posted", said);
            }
            app.hub.to_factory(f, News::TicketChanged { n });
            ok(&json!({"url": c.url}))
        }
        Ok(Comment::AskWaits(w)) => {
            let mut said = super::Said::why(
                "The millwright waits for an answer here. This comment will be taken as your answer, and it is posted on the ticket where the millwright keeps it.",
            );
            said.ask = Some(super::SaidAsk {
                question: w.ask.question,
                options: w.ask.options,
            });
            json_reply(StatusCode::CONFLICT, &said)
        }
        // A pressing comment carries no key, so industry never says this
        // for it; the arm keeps the match honest and says the same no.
        Ok(Comment::OnWay) => json_reply(
            StatusCode::CONFLICT,
            &super::Said::why("That comment is already on its way. Try again in a moment."),
        ),
        // Refused for another reason, as work under way takes no comment.
        Err(f) => app.failed(who, f, "That is not allowed now."),
    }
}

/// A chat of the viewer's with its lines and records.
type Kept = (Chat, Vec<Line>, Vec<Record>);

/// Ticket `n`'s debug output (D17): industry's flow of it merged with
/// Obeya's record of the viewer's own chats about it, in its forms, and
/// whether the viewer may file it. Another person's chats are never read:
/// only the viewer's store is opened. A flow that cannot be read is said
/// so, never filled in.
async fn debug_output(app: &Arc<App>, who: &Who, f: &str, n: u64) -> R {
    let on = On {
        session: &who.industry,
        factory: f,
    };
    let (flow, can) = tokio::join!(app.industry.flow(on, n), app.industry.may_report(on));
    let flow = match flow {
        Ok(flow) if flow.issue == n => flow,
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            return error(StatusCode::NOT_FOUND, "There is no such ticket here.");
        }
        Err(Fail::Down(d)) => return app.down(who, d),
        Ok(_) | Err(Fail::Unreadable | Fail::Refused(_)) => {
            return error(StatusCode::BAD_GATEWAY, super::DOWN);
        }
    };
    // What cannot be asked is no: filing then does not show.
    let report = can.ok().filter(|r| r.can);
    let Ok(chats) = app.stores.chats(&who.login, f) else {
        return store_failed();
    };
    // A chat that cannot be read stops the output: one silently left out
    // would read, and be filed, as complete.
    let mine: Result<Vec<Kept>, String> = chats
        .into_iter()
        .filter(|c| c.ticket == Some(n) || c.filed == Some(n))
        .map(|c| {
            let lines = app.stores.lines(&who.login, &c.cid)?;
            let records = app.stores.records(&who.login, &c.cid)?;
            Ok((c, lines, records))
        })
        .collect();
    let Ok(mine) = mine else {
        return store_failed();
    };
    let named: Vec<crate::debug::Chat> = mine
        .iter()
        .rev()
        .map(|(c, lines, records)| crate::debug::Chat {
            name: format!("{}#{}", c.helper, c.cid),
            helper: &c.helper,
            lines,
            records,
        })
        .collect();
    let own = crate::debug::own_events(&who.login, &named);
    let out = crate::debug::output(f, n, &flow, own, app.now());
    ok(&json!({
        "title": out.title, "text": out.text, "flow": out.flow,
        "markdown": out.markdown, "jsonl": out.jsonl,
        "report": match report {
            Some(r) => json!({"can": true, "repo": r.repo, "private": r.private}),
            None => json!({"can": false}),
        },
    }))
}

/// A debug output filed as an issue, as the person, through industry: the
/// person's two answers first, then the output as the page showed it,
/// masked again here. Industry asks the tracker again whether they may.
async fn report(app: &Arc<App>, who: &Who, f: &str, body: &Body) -> R {
    let sent = match asked::<ReportBody>(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    let chars = |s: &str| s.chars().count();
    let title_why = format!(
        "The title must be one line of 1 to {} characters.",
        ReportAsk::TITLE_MAX
    );
    let Some(title) = sent.title.given() else {
        return bad(&title_why);
    };
    let title = title.trim();
    if title.is_empty() || chars(title) > ReportAsk::TITLE_MAX || title.contains('\n') {
        return bad(&title_why);
    }
    let expected_why = format!(
        "Say what you expected, in at most {} characters.",
        ReportAsk::SAID_MAX
    );
    let Some(expected) = sent.expected.given() else {
        return bad(&expected_why);
    };
    let expected = expected.trim();
    if expected.is_empty() || chars(expected) > ReportAsk::SAID_MAX {
        return bad(&expected_why);
    }
    // The page always sends what happened instead, empty when the person
    // left it so: words that are not text are refused in its sentence.
    let instead_why = format!(
        "Say what happened instead in at most {} characters.",
        ReportAsk::SAID_MAX
    );
    let Some(instead) = sent.instead.given() else {
        return bad(&instead_why);
    };
    let instead = instead.trim();
    if chars(instead) > ReportAsk::SAID_MAX {
        return bad(&instead_why);
    }
    let Some(output) = sent.body.given() else {
        return bad(NO_OUTPUT);
    };
    let output = output.as_str();
    if output.trim().is_empty() {
        return bad(NO_OUTPUT);
    }
    if output.len() > ReportAsk::OUTPUT_MAX {
        let why = format!(
            "The debug output is longer than {} MiB.",
            ReportAsk::OUTPUT_MAX >> 20
        );
        return bad(&why);
    }
    let m = crate::mask::mask_secrets;
    let ask = ReportAsk {
        title: m(title),
        expected: m(expected),
        instead: m(instead),
        body: m(output),
    };
    let on = On {
        session: &who.industry,
        factory: f,
    };
    match app.industry.report(on, &ask).await {
        Ok(r) => {
            ok(&json!({"url": r.url, "number": r.number, "repo": r.repo, "private": r.private}))
        }
        Err(Fail::Refused(r)) if r.why == Why::Invalid => {
            error(StatusCode::BAD_REQUEST, &r.sentence_or(NOT_FILED))
        }
        Err(Fail::Refused(r)) if r.why == Why::Forbidden => {
            error(StatusCode::FORBIDDEN, &r.sentence_or(NOT_FILED))
        }
        Err(Fail::Refused(r)) => error(StatusCode::BAD_GATEWAY, &r.sentence_or(super::DOWN)),
        Err(Fail::Unreadable) => error(StatusCode::BAD_GATEWAY, super::DOWN),
        Err(Fail::Down(d)) => app.down(who, d),
    }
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
    let Ok(..) = app.stores.own(&who.login) else {
        return store_failed();
    };
    // A search that cannot be read is named, never answered as nothing
    // found: the page says so in place of the hits.
    let Some(found) = app.search_messages(&who.login, f, words, SEARCH_MAX) else {
        eprintln!("tehas-obeya: search: the person's chats cannot be read");
        return error(StatusCode::SERVICE_UNAVAILABLE, SEARCH_UNREAD);
    };
    let mut messages: Vec<Hit> = Vec::new();
    for h in found {
        let c = match app.stores.chat(&who.login, f, &h.cid) {
            Ok(Some(c)) => c,
            Ok(None) => continue,
            Err(_) => return error(StatusCode::SERVICE_UNAVAILABLE, SEARCH_UNREAD),
        };
        let by = match Speaker::of(&h.who) {
            Speaker::Person => format!("@{}", who.login),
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

fn add_command(app: &Arc<App>, who: &Who, f: &str, body: &Body) -> R {
    let say = format!(
        "A command needs what it does, in at most {} characters.",
        decide::commands::TEXT_CHARS
    );
    let AddCommandBody { name, text, shared } = match asked(body, NOT_READ) {
        Ok(a) => a,
        Err(r) => return r,
    };
    // A name that is not text is refused as a name that does not hold.
    let Some(name) = name
        .given()
        .filter(|n| decide::commands::is_command_name(n.trim()))
    else {
        return error(StatusCode::CONFLICT, decide::commands::NAME_RULE);
    };
    let name = name.trim();
    let Some(text) = text.given() else {
        return bad(&say);
    };
    let text = text.trim();
    if text.is_empty() || text.chars().count() > decide::commands::TEXT_CHARS {
        return bad(&say);
    }
    // The read of the person's own commands opens their file, so an
    // unopenable store is refused here, as the opening gate refused it.
    let Ok(own) = app.stores.commands(&who.login, f) else {
        return store_failed();
    };
    if own.iter().any(|c| c.name == name) {
        return error(
            StatusCode::CONFLICT,
            "You have a command of that name already.",
        );
    }
    let c = Command {
        name: name.to_owned(),
        text: text.to_owned(),
        by: Some(who.login.clone()),
        cid: None,
        shared,
        builtin: false,
    };
    if app
        .stores
        .save_command(&who.login, f, &c, app.now())
        .is_err()
    {
        return store_failed();
    }
    if shared
        && app
            .stores
            .share_command(f, name, &who.login, Some(text), app.now())
            .is_err()
    {
        return store_failed();
    }
    json_reply(StatusCode::CREATED, &json!({"command": c}))
}

fn share_command(app: &Arc<App>, who: &Who, f: &str, name: &str, body: &Body) -> R {
    // The read of the person's own commands opens their file, so an
    // unopenable store is refused here, as the opening gate refused it.
    let Ok(own) = app.stores.commands(&who.login, f) else {
        return store_failed();
    };
    let Some(mut c) = own.into_iter().find(|c| c.name == name) else {
        return error(StatusCode::NOT_FOUND, NO_COMMAND);
    };
    c.shared = match asked::<ShareBody>(body, NOT_READ) {
        Ok(a) => a.shared,
        Err(r) => return r,
    };
    let shared = c.shared.then_some(c.text.as_str());
    if app
        .stores
        .save_command(&who.login, f, &c, app.now())
        .is_err()
        || app
            .stores
            .share_command(f, name, &who.login, shared, app.now())
            .is_err()
    {
        return store_failed();
    }
    ok(&json!({"command": c}))
}

fn remove_command(app: &Arc<App>, who: &Who, f: &str, name: &str) -> R {
    // The opening stays ahead of the unsharing, as it was: a store that
    // cannot be opened is refused before the shared copy is taken away,
    // so no command is ever left unshared while its own row still stands.
    let Ok(..) = app.stores.own(&who.login) else {
        return store_failed();
    };
    // Unshared first: a command the person's file no longer has is never
    // left shared, and a press that fails can be pressed again.
    if app
        .stores
        .share_command(f, name, &who.login, None, app.now())
        .is_err()
    {
        return store_failed();
    }
    match app.stores.remove_command(&who.login, f, name) {
        Ok(true) => ok(&json!({"removed": true})),
        Ok(false) => error(StatusCode::NOT_FOUND, NO_COMMAND),
        Err(_) => store_failed(),
    }
}

/// The live stream: server-sent events, one `News` each, a comment to keep
/// it open, and an end after ten minutes, when the page connects again.
fn live(app: &Arc<App>, who: &Who, f: &str) -> R {
    let (tx, rx) = mpsc::channel::<Bytes>(64);
    let (mut mine, reach) = app.listen(f, &who.login);
    let mut facts = app.hub.listen_factory(f);
    if let Some(w) = app.fixture() {
        Arc::clone(w).news_start();
    }
    let app2 = Arc::clone(app);
    let (who2, f2) = (who.clone(), f.to_owned());
    tokio::spawn(async move {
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
        let gone = || app2.fixture().is_none() && !app2.sessions.alive(&who2.id, app2.now());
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
                        match app2.reach_now(&f2, &who2.login) {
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
                            let needs = app2.needs(&who2.login, &f2);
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
