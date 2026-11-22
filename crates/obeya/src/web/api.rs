//! Obeya's API for its pages (spec section 5): JSON in and out, the person
//! by their cookie, every write from the page itself, every factory read
//! only for a person industry says may read it. Another person's chat,
//! line or file is "not here", never "forbidden".

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper::{Method, Response, StatusCode};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::chat;
use super::{App, Out, Who, error, json_reply, ok, sign_in};
use crate::answers::{self, AskWaits};
use crate::decide;
use crate::industry::{self, Down};
use crate::live::ChannelBody;
use crate::plain;
use crate::store::{Chat, ChatKind, Claim, Command, File, Filed, LineData, Speaker, Stale};
use crate::turn::{self, Mode};

const KEEP_ALIVE: Duration = Duration::from_secs(15);
const STREAM_LIFE: Duration = Duration::from_secs(600);
const SEARCH_MAX: usize = 50;

type R = Response<Out>;

fn bad(why: &str) -> R {
    error(StatusCode::BAD_REQUEST, why)
}

fn not_here() -> R {
    error(StatusCode::NOT_FOUND, super::NOT_HERE)
}

fn stale(version: u32) -> R {
    json_reply(
        StatusCode::CONFLICT,
        &json!({"error": super::STALE, "stale": true, "version": version}),
    )
}

fn store_failed() -> R {
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong on Obeya's side. Try again soon.",
    )
}

/// The request's body as a JSON object; an empty body is `{}`.
fn object(raw: &[u8]) -> Result<Value, R> {
    if raw.is_empty() {
        return Ok(json!({}));
    }
    match serde_json::from_slice::<Value>(raw) {
        Ok(v @ Value::Object(_)) => Ok(v),
        _ => Err(bad("The request must be a JSON object.")),
    }
}

fn version_of(body: &Value) -> Result<u32, R> {
    body["version"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| bad("The request names no version of the chat."))
}

pub(super) async fn route(
    app: &Arc<App>,
    method: &Method,
    rest: &[String],
    q: Option<&str>,
    headers: &HeaderMap,
    raw: &Bytes,
) -> R {
    let s: Vec<&str> = rest.iter().map(String::as_str).collect();
    let writes = matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    if writes && !app.is_from_page(headers) {
        return error(StatusCode::FORBIDDEN, super::NOT_FROM_PAGE);
    }
    let body = match object(raw) {
        Ok(b) => b,
        Err(r) => return r,
    };
    if let (&Method::POST, ["session"]) = (method, s.as_slice()) {
        return session(app, &body).await;
    }
    let who = match app.who(headers) {
        Ok(w) => w,
        Err(r) => return r,
    };
    match (method, s.as_slice()) {
        (&Method::GET, ["me"]) => ok(&json!({"login": who.login})),
        (&Method::POST, ["signout"]) => signout(app, &who).await,
        (&Method::POST, ["history", "clear"]) => clear(app, &who, &body),
        (_, ["f", f, rest @ ..]) => {
            let f = (*f).to_owned();
            let st = match app.standing(&who, &f).await {
                Ok(st) => st,
                Err(r) => return r,
            };
            factory(app, &who, &f, st, method, rest, q, &body).await
        }
        _ => super::not_found(),
    }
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

async fn session(app: &Arc<App>, body: &Value) -> R {
    if let Some(w) = app.fixture() {
        return ok(&json!({"login": w.login()}));
    }
    let code = body["code"].as_str().unwrap_or("");
    let verifier = body["verifier"].as_str().unwrap_or("");
    if code.is_empty() || code.len() > 256 || !unreserved(code) {
        return sign_in();
    }
    if !(43..=128).contains(&verifier.len()) || !unreserved(verifier) {
        return sign_in();
    }
    let taken = match industry::take(&*app.industry, code, verifier).await {
        Ok(a) => a,
        Err(_) => return error(StatusCode::BAD_GATEWAY, super::DOWN),
    };
    if taken.status == 401 {
        return sign_in();
    }
    let Some(frame) = answers::read::<answers::Taken>(&taken.body)
        .filter(|_| taken.ok())
        .map(|t| t.session)
        .filter(|s| !s.is_empty())
    else {
        return error(StatusCode::BAD_GATEWAY, super::DOWN);
    };
    let frame = frame.as_str();
    let me = match industry::who(&*app.industry, frame, None).await {
        Ok(a) if a.ok() => a,
        Ok(_) | Err(Down::SignIn) => return sign_in(),
        Err(Down::Unreachable | Down::NotReader) => {
            return error(StatusCode::BAD_GATEWAY, super::DOWN);
        }
    };
    let Some(login) = answers::read::<answers::Me>(&me.body)
        .map(|m| m.login)
        .filter(|l| !l.is_empty())
    else {
        return sign_in();
    };
    let login = login.to_lowercase();
    let Ok(id) = app.sessions.start(&login, frame, app.now()) else {
        return store_failed();
    };
    with_cookie(ok(&json!({"login": login})), &app.cookie(&id, None))
}

async fn signout(app: &Arc<App>, who: &Who) -> R {
    if app.fixture().is_none() {
        let _ = industry::signout(&*app.industry, &who.industry).await;
        app.sessions.end(&who.id);
    }
    with_cookie(ok(&json!({"signed_out": true})), &app.cookie("", Some(0)))
}

fn clear(app: &Arc<App>, who: &Who, body: &Value) -> R {
    if body["confirm"] != json!("clear") {
        return bad("Clearing needs its confirmation.");
    }
    let gone: Vec<(String, String)> = app
        .site
        .factories
        .keys()
        .flat_map(|f| {
            app.stores
                .person(&who.login)
                .ok()
                .and_then(|p| p.chats(f).ok())
                .unwrap_or_default()
                .into_iter()
                .map(|c| (c.factory, c.cid))
        })
        .collect();
    let Ok(out) = app.stores.clear(&who.login) else {
        return store_failed();
    };
    if app.memory.clear(&who.login).is_err() {
        return store_failed();
    }
    for (f, cid) in &gone {
        app.hub
            .to_person(&who.login, f, json!({"kind": "gone", "cid": cid}));
    }
    for f in app.site.factories.keys() {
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
    body: &Value,
) -> R {
    match (method, rest) {
        (&Method::GET, ["state"]) => state(app, who, f, &st).await,
        (&Method::GET, ["tickets"]) => match app.refresh(f, &who.industry).await {
            Ok(c) => ok(&json!({"tickets": c.list, "generatedAt": c.generated})),
            Err(d) => app.down(who, d),
        },
        (&Method::GET, ["releases"]) => pass(app, who, f, Method::GET, "releases", None).await,
        (&Method::POST, ["releases", "plan"]) => {
            pass(app, who, f, Method::POST, "releases/plan", Some(json!({}))).await
        }
        (&Method::POST, ["releases", "apply"]) => {
            let r = pass(
                app,
                who,
                f,
                Method::POST,
                "releases/apply",
                Some(json!({"basis": body["basis"]})),
            )
            .await;
            if r.status() == StatusCode::OK {
                app.hub.to_factory(f, json!({"kind": "releases"}));
            }
            r
        }
        // The two presses of a release (D10), as the person: neither merges
        // on its own.
        (&Method::POST, ["releases", step @ ("prepare" | "release")]) => {
            let kind = body["kind"].as_str().unwrap_or("");
            if !matches!(kind, "minor" | "patch") {
                return bad("A release press names a minor or a patch.");
            }
            let r = pass(
                app,
                who,
                f,
                Method::POST,
                &format!("releases/{step}"),
                Some(json!({"kind": kind})),
            )
            .await;
            // A refused release may still have changed the releases: an
            // automatic bump whose release gained a ticket is closed (D13).
            if r.status() == StatusCode::OK
                || (*step == "release" && r.status() == StatusCode::CONFLICT)
            {
                app.hub.to_factory(f, json!({"kind": "releases"}));
            }
            r
        }
        (&Method::POST, ["releases", "move"]) => {
            let to = body["to"].as_str().unwrap_or("");
            if !matches!(to, "current" | "next" | "backlog") || !body["pin"].is_object() {
                return bad("A move names a ticket or an epic and a release.");
            }
            // Frozen work is the person's to move too (D5): industry keeps
            // its work going wherever it is put.
            let mut ask = json!({"pin": body["pin"], "to": to});
            // No place given is the end of the release, as industry takes it.
            if let Some(at) = body["at"].as_u64() {
                ask["at"] = json!(at);
            }
            // The board the drag was made on, so a move that lands after
            // someone else's is refused rather than made elsewhere.
            if let Some(b) = body["basis"].as_str() {
                ask["basis"] = json!(b);
            }
            let r = pass(app, who, f, Method::POST, "releases/move", Some(ask)).await;
            if r.status() == StatusCode::OK {
                app.hub.to_factory(f, json!({"kind": "releases"}));
            }
            r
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
        (&Method::POST, ["chats", cid, "files"]) => upload(app, who, f, cid, body),
        (&Method::GET, ["t", n]) => match decide::ticket_number(n) {
            Some(n) => ticket_chat(app, who, f, n).await,
            None => super::not_found(),
        },
        (&Method::GET, ["t", n, "view"]) => match decide::ticket_number(n) {
            Some(n) => view(app, who, f, n).await,
            None => super::not_found(),
        },
        (&Method::GET, ["t", n, "session"]) => match decide::ticket_number(n) {
            Some(n) => session_log(app, who, f, n, q).await,
            None => super::not_found(),
        },
        (&Method::POST, ["t", n, "act"]) => match decide::ticket_number(n) {
            // Closing has its own checks, and only the page's dialog sends it.
            Some(n) if body["kind"] == "close" => match chat::close(app, who, f, n, body).await {
                Ok((said, view)) => ok(&json!({"said": said, "view": view})),
                Err(r) => r,
            },
            Some(n) => match chat::press(app, who, f, n, body, None).await {
                Ok((said, view)) => ok(&json!({"said": said, "view": view})),
                Err(r) => r,
            },
            None => super::not_found(),
        },
        // The debug output and its filing (D17): with the setting off they
        // are not here at all.
        (&Method::GET, ["t", n, "debug"]) if app.experimental() => match decide::ticket_number(n) {
            Some(n) => debug_output(app, who, f, n).await,
            None => super::not_found(),
        },
        (&Method::POST, ["t", n, "report"]) if app.experimental() => {
            match decide::ticket_number(n) {
                Some(_) => report(app, who, f, body).await,
                None => super::not_found(),
            }
        }
        (&Method::POST, ["t", n, "comment"]) => match decide::ticket_number(n) {
            Some(n) => comment(app, who, f, n, body).await,
            None => super::not_found(),
        },
        (&Method::GET, ["search"]) => search(app, who, f, q),
        (&Method::PUT, ["anchors"]) => {
            let tasks = body["tasks"].as_bool().unwrap_or(false);
            let milestones = body["milestones"].as_bool().unwrap_or(false);
            match app
                .stores
                .person(&who.login)
                .and_then(|p| p.set_anchors(f, tasks, milestones))
            {
                Ok(()) => ok(&json!({"tasks": tasks, "milestones": milestones})),
                Err(_) => store_failed(),
            }
        }
        // The tour was offered: it opens on its own only once.
        (&Method::POST, ["toured"]) => match app
            .stores
            .person(&who.login)
            .and_then(|p| p.set_toured(Some(crate::now_ms())))
        {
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

/// Industry's sentence on the 404 of a factory that plans no releases.
const NO_RELEASES: &str = "This factory plans no releases.";

/// A call passed to industry as it is, with its status: what industry
/// refuses, it says why.
async fn pass(
    app: &Arc<App>,
    who: &Who,
    f: &str,
    method: Method,
    rest: &str,
    body: Option<Value>,
) -> R {
    let path = format!("/obeya/f/{f}/{rest}");
    let read = method == Method::GET;
    match app
        .industry
        .call(method, &path, Some(&who.industry), body)
        .await
    {
        // An answer not of its route's shape is unreadable, never passed on.
        Ok(a) if a.ok() && !readable(rest, &a.body) => error(StatusCode::BAD_GATEWAY, super::DOWN),
        Ok(mut a) if a.ok() => {
            plain::answer(&mut a.body);
            if rest == "releases" {
                presses_plain(&mut a.body);
            }
            ok(&a.body)
        }
        Ok(a) if a.status == 409 => {
            let why = a.error().map_or(
                "The releases changed. Read them again.".to_owned(),
                plain::sentence,
            );
            json_reply(StatusCode::CONFLICT, &json!({"error": why, "stale": true}))
        }
        // A factory that plans no releases, its milestones kept by hand or
        // none at all: industry says so with a 404 on purpose. The page reads
        // it as an empty plan, not as a factory it cannot reach. Industry's
        // sentence is the only mark of that 404; any other is not here.
        Ok(a)
            if a.status == 404 && read && rest == "releases" && a.error() == Some(NO_RELEASES) =>
        {
            json_reply(
                StatusCode::NOT_FOUND,
                &json!({"error": NO_RELEASES, "planned": false}),
            )
        }
        Ok(a) if a.status == 404 => error(StatusCode::NOT_FOUND, super::NO_OBEYA),
        Ok(a) if a.status == 400 || a.status == 403 => error(
            StatusCode::from_u16(a.status).unwrap_or(StatusCode::BAD_REQUEST),
            &a.error()
                .map_or("That is not allowed.".to_owned(), plain::sentence),
        ),
        Ok(_) => error(StatusCode::BAD_GATEWAY, super::DOWN),
        Err(d) => app.down(who, d),
    }
}

/// The release presses as the page may read them (D10): one that does not
/// read is null, so both are off, and each reason is in Obeya's words.
fn presses_plain(body: &mut Value) {
    answers::release_presses(body);
    for kind in ["minor", "patch"] {
        for press in ["prepare", "release", "roll"] {
            if let Some(why) = body["release"][kind][press]["why"].as_str() {
                body["release"][kind][press]["why"] = json!(plain::sentence(why));
            }
        }
    }
}

/// Whether `body` is of the shape industry's route `rest` answers.
fn readable(rest: &str, body: &Value) -> bool {
    match rest {
        "releases" => answers::read::<answers::ReleasesAnswer>(body).is_some(),
        "releases/plan" => answers::read::<answers::Planned>(body).is_some(),
        "releases/apply" => answers::read::<answers::Applied>(body).is_some(),
        "releases/move" => answers::read::<answers::Placed>(body).is_some(),
        "releases/prepare" | "releases/release" => {
            answers::read::<answers::ReleasePressed>(body).is_some()
        }
        _ => false,
    }
}

fn commands(app: &App, login: &str, f: &str) -> Vec<Value> {
    let mut out: Vec<Value> = decide::BUILTIN
        .iter()
        .map(|(n, t)| {
            Command {
                name: (*n).to_owned(),
                text: (*t).to_owned(),
                by: None,
                cid: None,
                shared: false,
                builtin: true,
            }
            .json()
        })
        .collect();
    if let Ok(p) = app.stores.person(login) {
        out.extend(p.commands(f).unwrap_or_default().iter().map(Command::json));
    }
    out.extend(
        app.stores
            .shared_commands(f)
            .iter()
            .filter(|c| c.by.as_deref() != Some(login))
            .map(Command::json),
    );
    out
}

async fn state(app: &Arc<App>, who: &Who, f: &str, st: &crate::session::Standing) -> R {
    // Needs come from the tickets; without them the chats still show, and
    // the page is told the factory cannot be read now.
    let readable = app.tickets_fresh(f, &who.industry, 15_000).await.is_ok();
    let Ok(p) = app.stores.person(&who.login) else {
        return store_failed();
    };
    let chats: Vec<Value> = p
        .chats(f)
        .unwrap_or_default()
        .iter()
        .take(decide::CHATS_LISTED)
        .map(|c| app.summary(&who.login, c))
        .collect();
    let (tasks, milestones) = p.anchors(f).unwrap_or_default();
    let recent: Vec<Value> = p
        .recent(f)
        .unwrap_or_default()
        .into_iter()
        .map(|(n, at)| json!({"n": n, "at": at}))
        .collect();
    ok(&json!({
        "login": who.login, "factory": f, "attachments": app.site.attachments, "canFile": st.can_file,
        "experimental": app.experimental(),
        "readable": readable,
        "chats": chats, "pins": p.pins(f).unwrap_or_default(),
        "anchors": {"tasks": tasks, "milestones": milestones}, "recent": recent,
        // A mark that cannot be read offers no tour: it is never pressed on
        // a person twice.
        "toured": p.toured().unwrap_or(true),
        "needs": app.needs(&who.login, f), "commands": commands(app, &who.login, f),
    }))
}

fn fresh_cid(p: &crate::store::Person) -> Result<String, String> {
    for _ in 0..16 {
        let bytes = crate::random::<36>()?;
        let mut it = bytes.into_iter();
        let cid = decide::chat_id(|| {
            let b: [u8; 4] = [
                it.next().unwrap_or(0),
                it.next().unwrap_or(0),
                it.next().unwrap_or(0),
                it.next().unwrap_or(0),
            ];
            u32::from_le_bytes(b)
        });
        if !p.has_cid(&cid)? {
            return Ok(cid);
        }
    }
    Err("no free chat id".to_owned())
}

/// A new chat of `kind`, with a helper whose name none of the person's
/// chats here uses yet, while any is free.
pub(crate) fn make_chat(
    app: &App,
    login: &str,
    f: &str,
    kind: ChatKind,
    ticket: Option<u64>,
    title: Option<String>,
) -> Result<Chat, String> {
    let p = app.stores.person(login)?;
    let cid = fresh_cid(&p)?;
    make_chat_as(app, login, f, &cid, kind, ticket, title)
}

/// A new chat with the id `cid`, which no chat of the person's has yet.
pub(crate) fn make_chat_as(
    app: &App,
    login: &str,
    f: &str,
    cid: &str,
    kind: ChatKind,
    ticket: Option<u64>,
    title: Option<String>,
) -> Result<Chat, String> {
    let p = app.stores.person(login)?;
    if !decide::is_chat_id(cid) || p.has_cid(cid)? {
        return Err("that chat id cannot be used".to_owned());
    }
    let cid = cid.to_owned();
    let chats = p.chats(f)?;
    let used: Vec<&str> = chats.iter().map(|c| c.helper.as_str()).collect();
    let c = Chat {
        helper: decide::helper_name(&cid, &used).to_owned(),
        cid,
        factory: f.to_owned(),
        title,
        kind,
        ticket,
        draft: None,
        kept: false,
        filed: None,
        pinned_at: None,
        unread: None,
        at: app.now(),
        version: 1,
    };
    p.add_chat(&c)?;
    Ok(c)
}

fn new_chat(app: &Arc<App>, who: &Who, f: &str) -> R {
    let Ok(p) = app.stores.person(&who.login) else {
        return store_failed();
    };
    // The blank chat already there is the new one.
    let blank = p.chats(f).unwrap_or_default().into_iter().find(|c| {
        c.kind == ChatKind::Wizard
            && c.title.is_none()
            && p.lines(&c.cid).is_ok_and(|l| l.is_empty())
    });
    let c = match blank {
        Some(c) => c,
        None => match make_chat(app, &who.login, f, ChatKind::Wizard, None, None) {
            Ok(c) => c,
            Err(_) => return store_failed(),
        },
    };
    app.send_chat(&who.login, f, &c.cid);
    json_reply(
        StatusCode::CREATED,
        &json!({"chat": app.summary(&who.login, &c)}),
    )
}

fn chat_json(app: &App, login: &str, c: &Chat) -> Value {
    let lines = app
        .stores
        .person(login)
        .ok()
        .and_then(|p| p.lines(&c.cid).ok())
        .unwrap_or_default();
    json!({"chat": app.summary(login, c), "lines": lines, "busy": app.busy(login, &c.cid)})
}

/// The person's chat `cid` here, or None: another person's is never found.
fn own(app: &App, who: &Who, f: &str, cid: &str) -> Option<(Arc<crate::store::Person>, Chat)> {
    if !decide::is_chat_id(cid) {
        return None;
    }
    let p = app.stores.person(&who.login).ok()?;
    let c = p.chat(f, cid).ok()??;
    Some((p, c))
}

fn chat_view(app: &Arc<App>, who: &Who, f: &str, cid: &str) -> R {
    match own(app, who, f, cid) {
        Some((_, c)) => ok(&chat_json(app, &who.login, &c)),
        None => not_here(),
    }
}

async fn ticket_chat(app: &Arc<App>, who: &Who, f: &str, n: u64) -> R {
    let Ok(p) = app.stores.person(&who.login) else {
        return store_failed();
    };
    let _ = p.opened(f, n, app.now());
    if let Ok(Some(c)) = p.chat_about(f, n) {
        return ok(&chat_json(app, &who.login, &c));
    }
    let known = match app.ticket(f, n) {
        Some(t) => Some(t),
        None => match app.refresh(f, &who.industry).await {
            Ok(c) => c.list.into_iter().find(|t| t.n == n),
            Err(d) => return app.down(who, d),
        },
    };
    let Some(t) = known else {
        return error(StatusCode::NOT_FOUND, "There is no such open ticket here.");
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
    let _ = app.stores.watch(&who.login, f, n, &c.cid);
    for part in &t.parts {
        let _ = app.stores.watch(&who.login, f, *part, &c.cid);
    }
    let app2 = Arc::clone(app);
    let (login, f2, cid) = (who.login.clone(), f.to_owned(), c.cid.clone());
    let delay = app.delay();
    app.work(&who.login, f, &c.cid, async move {
        tokio::time::sleep(delay).await;
        turn::run(app2, login, f2, cid, Mode::Intro).await
    });
    let c = p.chat(f, &c.cid).ok().flatten().unwrap_or(c);
    ok(&chat_json(app, &who.login, &c))
}

/// The console of the work on ticket `n`, a piece at a time, as industry
/// reads it from the factory as the person: from `offset`, or the latest
/// piece when none is asked. What does not read is the factory not being
/// reachable, never a guess.
async fn session_log(app: &Arc<App>, who: &Who, f: &str, n: u64, q: Option<&str>) -> R {
    let offset = super::query(q, "offset").and_then(|o| o.parse::<u64>().ok());
    let rest = match offset {
        Some(o) => format!("ticket/{n}/session?offset={o}"),
        None => format!("ticket/{n}/session"),
    };
    match industry::get(&*app.industry, &who.industry, f, &rest).await {
        Ok(a) if a.ok() => match decide::session_piece(&a.body) {
            Some(p) => ok(&p),
            None => error(StatusCode::BAD_GATEWAY, super::DOWN),
        },
        Ok(a) if a.status == 404 => {
            error(StatusCode::NOT_FOUND, "There is no such open ticket here.")
        }
        Ok(_) => error(StatusCode::BAD_GATEWAY, super::DOWN),
        Err(d) => app.down(who, d),
    }
}

async fn view(app: &Arc<App>, who: &Who, f: &str, n: u64) -> R {
    match industry::get(&*app.industry, &who.industry, f, &format!("ticket/{n}")).await {
        Ok(a) if a.ok() && answers::read::<answers::View>(&a.body).is_none() => {
            error(StatusCode::BAD_GATEWAY, super::DOWN)
        }
        Ok(a) if a.ok() => {
            chat::tell_millwright(app, &who.login, f, n, &a.body);
            ok(&chat::with_stage(app, f, n, &a.body))
        }
        Ok(a) if a.status == 404 => {
            error(StatusCode::NOT_FOUND, "There is no such open ticket here.")
        }
        Ok(_) => error(StatusCode::BAD_GATEWAY, super::DOWN),
        Err(d) => app.down(who, d),
    }
}

async fn say(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Value) -> R {
    let Some((p, c)) = own(app, who, f, cid) else {
        return not_here();
    };
    // Whether the ticket is frozen is read, not guessed from an empty cache.
    if c.kind == ChatKind::Ticket {
        let _ = app.tickets_fresh(f, &who.industry, 30_000).await;
    }
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let text = body["text"].as_str().unwrap_or("").trim().to_owned();
    let ids: Vec<String> = body["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let now = app.now();
    let recent = p.uses_since("message", now - decide::WINDOW_MS);
    if let Err(r) = decide::may_send(
        app.site.limits.messages_per_10_minutes,
        recent,
        text.chars().count(),
        ids.len(),
    ) {
        let status = match r {
            decide::Refusal::Empty | decide::Refusal::TooLong | decide::Refusal::Files => {
                StatusCode::BAD_REQUEST
            }
            _ => StatusCode::TOO_MANY_REQUESTS,
        };
        return json_reply(status, &json!({"error": r.text(), "limit": r.name()}));
    }
    match p.bump(cid, version) {
        Ok(Ok(_)) => {}
        Ok(Err(Stale::Changed(v))) => return stale(v),
        Ok(Err(Stale::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    }
    let files = p.files(cid, &ids).unwrap_or_default();
    if files.len() != ids.len() {
        return not_here();
    }
    // A message that cannot be counted is not sent, as a call to the model
    // that cannot be counted ends the turn: the limit fails closed.
    if p.used("message", 1, now).is_err() {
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
        let _ = p.set_title(cid, &decide::title_from(&text));
    } else if c.kind == ChatKind::Wizard && c.title.is_none() && text == chat::START {
        let _ = p.set_title(cid, "New ticket");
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
            let _ = app2.append(
                &login,
                &f2,
                &cid2,
                Speaker::Helper,
                &format!("Received {what}. They stay in this chat."),
                LineData::default(),
            );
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
    let version = p
        .chat(f, cid)
        .ok()
        .flatten()
        .map_or(version + 1, |c| c.version);
    json_reply(
        StatusCode::ACCEPTED,
        &json!({"line": line, "version": version}),
    )
}

async fn choose(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Value) -> R {
    let Some((p, _)) = own(app, who, f, cid) else {
        return not_here();
    };
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (Some(seq), Some(choice)) = (body["seq"].as_u64(), body["choice"].as_str()) else {
        return bad("A choice names its line and its choice.");
    };
    if let Err(r) = chat::choosable(&p, cid, seq, choice) {
        return r;
    }
    // Not the whole chat's version: a press depends only on its choice
    // being open, and the page may not yet have heard of a change that
    // came with the choice (decide::choice_press).
    let line = match p.claim_choice(cid, version, seq, choice) {
        Ok(Ok((line, _))) => line,
        Ok(Err(Claim::Stale(v))) => return stale(v),
        Ok(Err(Claim::Closed)) => return error(StatusCode::CONFLICT, chat::CLOSED),
        Ok(Err(Claim::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    };
    match chat::choose(app, who, f, cid, line, choice).await {
        Ok(go) => {
            let version = p.chat(f, cid).ok().flatten().map_or(version, |c| c.version);
            json_reply(StatusCode::ACCEPTED, &json!({"version": version, "go": go}))
        }
        Err(r) => r,
    }
}

async fn press_line(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Value) -> R {
    let Some((p, _)) = own(app, who, f, cid) else {
        return not_here();
    };
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(seq) = body["seq"].as_u64() else {
        return bad("A press names its line.");
    };
    let Ok(Some(line)) = p.line(cid, seq) else {
        return not_here();
    };
    let Some(press) = line.data.press else {
        return error(StatusCode::CONFLICT, "There is no press in that line.");
    };
    let n = press.n;
    match p.bump(cid, version) {
        Ok(Ok(_)) => {}
        Ok(Err(Stale::Changed(v))) => return stale(v),
        Ok(Err(Stale::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    }
    match chat::press(app, who, f, n, &json!(press.action), Some(cid)).await {
        Ok((said, _)) => {
            let version = p.chat(f, cid).ok().flatten().map_or(version, |c| c.version);
            ok(&json!({"version": version, "said": said}))
        }
        Err(r) => r,
    }
}

/// The draft line of a chat: the last one with a draft card.
fn draft_line(p: &crate::store::Person, cid: &str) -> Option<crate::store::Line> {
    p.lines(cid)
        .ok()?
        .into_iter()
        .rev()
        .find(|l| l.data.draft.is_some())
}

fn draft(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Value) -> R {
    let Some((p, c)) = own(app, who, f, cid) else {
        return not_here();
    };
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(mut d) = c.draft.clone().filter(|d| d.filed.is_none()) else {
        return error(
            StatusCode::CONFLICT,
            "There is no draft to change in this chat.",
        );
    };
    match p.bump(cid, version) {
        Ok(Ok(_)) => {}
        Ok(Err(Stale::Changed(v))) => return stale(v),
        Ok(Err(Stale::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    }
    let has_subs = !d.subs.is_empty();
    if let Some(split) = body["split"].as_bool() {
        d.split = split && has_subs;
    }
    if let Some(flags) = body["subs"].as_array() {
        for (s, on) in d.subs.iter_mut().zip(flags) {
            if let Some(on) = on.as_bool() {
                s.on = on;
            }
        }
    }
    if p.set_draft(cid, Some(&d)).is_err() {
        return store_failed();
    }
    if let Some(mut l) = draft_line(&p, cid) {
        l.data.draft = Some(d.clone());
        app.update_line(&who.login, f, cid, &l);
    }
    let version = p.chat(f, cid).ok().flatten().map_or(version, |c| c.version);
    ok(&json!({"draft": d, "version": version}))
}

async fn file(
    app: &Arc<App>,
    who: &Who,
    f: &str,
    cid: &str,
    body: &Value,
    st: &crate::session::Standing,
) -> R {
    let Some((p, c)) = own(app, who, f, cid) else {
        return not_here();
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
    let Some(d) = c.draft.clone().filter(|d| d.filed.is_none()) else {
        return error(
            StatusCode::CONFLICT,
            "There is nothing to file in this chat.",
        );
    };
    if c.version != version {
        return stale(c.version);
    }
    let key = format!("{}/{cid}", who.login);
    if !app.filing_start(&key) {
        return error(StatusCode::CONFLICT, "This draft is being filed.");
    }
    let subs: Vec<Value> = if d.split {
        d.subs
            .iter()
            .filter(|s| s.on)
            .map(|s| json!({"title": s.title, "body": s.body}))
            .collect()
    } else {
        Vec::new()
    };
    let request = json!({
        "draft": format!("o{}{}", &crate::store::key_of(&who.login)[..8], cid),
        "kind": d.kind, "title": d.title, "body": d.body, "epic": d.epic, "subs": subs,
    });
    let task = {
        let app = Arc::clone(app);
        let (session, f) = (who.industry.clone(), f.to_owned());
        tokio::spawn(
            async move { industry::post(&*app.industry, &session, &f, "file", request).await },
        )
    };
    let answer = task.await;
    app.filing_end(&key);
    let a = match answer {
        Ok(Ok(a)) => a,
        Ok(Err(d)) => return app.down(who, d),
        Err(_) => return error(StatusCode::BAD_GATEWAY, super::DOWN),
    };
    if !a.ok() {
        let why = a.error().map_or(super::DOWN.to_owned(), plain::sentence);
        let status = if a.status == 409 || a.status == 400 || a.status == 403 {
            StatusCode::CONFLICT
        } else {
            StatusCode::BAD_GATEWAY
        };
        return json_reply(status, &json!({"error": why, "version": c.version}));
    }
    let Some(filed) = answers::read::<answers::Filed>(&a.body) else {
        return error(StatusCode::BAD_GATEWAY, super::DOWN);
    };
    let n = filed.number;
    let sub_ns: Vec<u64> = filed.subs.iter().map(|s| s.number).collect();
    let slot = filed.release.slot.clone().unwrap_or_default();
    let release = filed.release.title.clone();
    let filing = decide::Filing {
        number: n,
        subs: &sub_ns,
        epic: filed.epic,
    };
    let mut d = d;
    d.filed = Some(Filed {
        number: n,
        subs: sub_ns.clone(),
    });
    let _ = p.set_draft(cid, Some(&d));
    let _ = p.set_filed(cid, n);
    let _ = app.stores.watch(&who.login, f, n, cid);
    for s in &sub_ns {
        let _ = app.stores.watch(&who.login, f, *s, cid);
    }
    if let Some(mut l) = draft_line(&p, cid) {
        l.data.draft = Some(d);
        app.update_line(&who.login, f, cid, &l);
    }
    let _ = app.append(
        &who.login,
        f,
        cid,
        Speaker::Note,
        &filing.note(&who.login),
        LineData::default(),
    );
    let refresh = {
        let app2 = Arc::clone(app);
        let (session, f2) = (who.industry.clone(), f.to_owned());
        async move {
            let _ = app2.refresh(&f2, &session).await;
        }
    };
    app.spawn(refresh);
    chat::filed(app, &who.login, f, cid, filing, &slot, &release);
    let version = p.chat(f, cid).ok().flatten().map_or(version, |c| c.version);
    ok(
        &json!({"number": n, "url": filed.url, "subs": sub_ns, "epic": filed.epic, "release": release, "version": version}),
    )
}

fn keep(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Value) -> R {
    let Some((p, c)) = own(app, who, f, cid) else {
        return not_here();
    };
    let version = match version_of(body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if c.draft.clone().is_none_or(|d| d.filed.is_some()) {
        return error(
            StatusCode::CONFLICT,
            "There is no draft to keep in this chat.",
        );
    }
    if c.version != version {
        return stale(c.version);
    }
    let _ = p.set_kept(cid, true);
    let _ = app.append(
        &who.login,
        f,
        cid,
        Speaker::Note,
        "Kept as a draft. It is under Chats when you come back.",
        LineData::default(),
    );
    let version = p.chat(f, cid).ok().flatten().map_or(version, |c| c.version);
    ok(&json!({"version": version}))
}

fn pin(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Value) -> R {
    let Some((p, c)) = own(app, who, f, cid) else {
        return not_here();
    };
    let on = body["on"].as_bool().unwrap_or(false);
    let pins = p.pins(f).unwrap_or_default();
    if on && c.pinned_at.is_none() {
        if pins.len() >= decide::PINS_MAX {
            return error(StatusCode::CONFLICT, super::PINS_FULL);
        }
        let _ = p.set_pinned(cid, Some(app.now()));
    } else if !on {
        let _ = p.set_pinned(cid, None);
    }
    app.send_chat(&who.login, f, cid);
    ok(&json!({"pins": p.pins(f).unwrap_or_default()}))
}

fn read(app: &Arc<App>, who: &Who, f: &str, cid: &str) -> R {
    let Some((p, c)) = own(app, who, f, cid) else {
        return not_here();
    };
    if c.unread.is_some() {
        let _ = p.set_unread(cid, None);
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
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "txt" | "md" | "log" => "text/plain",
        "csv" => "text/csv",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

fn upload(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Value) -> R {
    if !app.site.attachments {
        return error(StatusCode::NOT_FOUND, "Attachments are off here.");
    }
    let Some((p, _)) = own(app, who, f, cid) else {
        return not_here();
    };
    let name = body["name"].as_str().unwrap_or("").trim();
    if name.is_empty() || name.chars().count() > 200 || name.contains(['/', '\\', '\n']) {
        return bad("A file needs a plain name.");
    }
    use base64::Engine as _;
    let Ok(bytes) =
        base64::engine::general_purpose::STANDARD.decode(body["data"].as_str().unwrap_or(""))
    else {
        return bad("The file did not arrive whole.");
    };
    if bytes.len() > decide::FILE_BYTES {
        return error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "A file may be at most 10 MB.",
        );
    }
    let Ok(id) = crate::random::<12>().map(|b| crate::hex(&b)) else {
        return store_failed();
    };
    let kind = kind_of(name);
    if p.add_file(cid, &id, name, kind, &bytes, app.now()).is_err() {
        return store_failed();
    }
    json_reply(
        StatusCode::CREATED,
        &json!({"file": File {
            id,
            name: name.to_owned(),
            kind: kind.to_owned(),
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        }}),
    )
}

/// The chat as one comment, as the person posts it to the ticket.
fn as_comment(login: &str, c: &Chat, lines: &[crate::store::Line]) -> String {
    let said: Vec<(String, String)> = lines
        .iter()
        .filter_map(|l| {
            let who = match l.who.as_str() {
                "person" => format!("@{login}"),
                "helper" => c.helper.clone(),
                _ => return None,
            };
            // D14: on the ticket a shaped answer's links would be live.
            if l.data.shaped.is_some() {
                return Some((who, decide::SHAPED_STAYS.to_owned()));
            }
            Some((who, l.text.clone()))
        })
        .collect();
    decide::logbook(login, &said)
}

async fn remove(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Value) -> R {
    let Some((p, c)) = own(app, who, f, cid) else {
        return not_here();
    };
    let mut logged = Value::Null;
    if body["log"] == json!(true) {
        let Some(n) = c.ticket.filter(|_| c.kind != ChatKind::Wizard) else {
            return error(
                StatusCode::CONFLICT,
                "Only a chat about a ticket can be added to its logbook.",
            );
        };
        let lines = p.lines(cid).unwrap_or_default();
        let text = as_comment(&who.login, &c, &lines);
        // Where the millwright asks, the logbook entry is its answer only
        // when the person has said so (A15).
        let req = json!({"text": text, "answers_ask": body["answers_ask"] == json!(true)});
        match industry::post(
            &*app.industry,
            &who.industry,
            f,
            &format!("ticket/{n}/comment"),
            req,
        )
        .await
        {
            Ok(a) if a.ok() => match answers::read::<answers::Commented>(&a.body) {
                Some(c) => logged = json!(c.url),
                None => return error(StatusCode::BAD_GATEWAY, super::DOWN),
            },
            Ok(a) if a.status == 409 => {
                return match answers::read::<AskWaits>(&a.body) {
                    Some(w) => json_reply(
                        StatusCode::CONFLICT,
                        &json!({"error": "The millwright waits for an answer here. This logbook entry will be taken as your answer, and it is posted on the ticket where the millwright keeps it.",
                                "ask": {"question": w.ask.question, "options": w.ask.options}}),
                    ),
                    None => error(StatusCode::CONFLICT, &refused_why(&a)),
                };
            }
            Ok(a) => return comment_refused(&a),
            Err(d) => return app.down(who, d),
        }
    }
    match app.stores.remove_chat(&who.login, f, cid) {
        Ok(true) => {}
        Ok(false) => return not_here(),
        Err(_) => return store_failed(),
    }
    if app.memory.remove(&who.login, f, cid).is_err() {
        return store_failed();
    }
    app.hub
        .to_person(&who.login, f, json!({"kind": "gone", "cid": cid}));
    app.send_needs(&who.login, f);
    ok(&json!({"removed": true, "logged": logged}))
}

async fn comment(app: &Arc<App>, who: &Who, f: &str, n: u64, body: &Value) -> R {
    let text = body["text"].as_str().unwrap_or("").trim();
    if text.is_empty() || !decide::comment_fits(text) {
        return bad("A comment needs words, and not too many.");
    }
    let req = json!({"text": text, "answers_ask": body["answers_ask"] == json!(true)});
    match industry::post(
        &*app.industry,
        &who.industry,
        f,
        &format!("ticket/{n}/comment"),
        req,
    )
    .await
    {
        Ok(a) if a.ok() && answers::read::<answers::Commented>(&a.body).is_none() => {
            error(StatusCode::BAD_GATEWAY, super::DOWN)
        }
        Ok(a) if a.ok() => {
            if let Ok(Some(c)) = app
                .stores
                .person(&who.login)
                .and_then(|p| p.chat_about(f, n))
            {
                let _ = app.append(
                    &who.login,
                    f,
                    &c.cid,
                    Speaker::Note,
                    &format!("@{} posted a comment on #{n}", who.login),
                    LineData::default(),
                );
            }
            app.hub.to_factory(f, json!({"kind": "ticket", "n": n}));
            ok(&json!({"url": a.body["url"]}))
        }
        Ok(a) if a.status == 409 => match answers::read::<AskWaits>(&a.body) {
            Some(w) => json_reply(
                StatusCode::CONFLICT,
                &json!({"error": "The millwright waits for an answer here. This comment will be taken as your answer, and it is posted on the ticket where the millwright keeps it.",
                        "ask": {"question": w.ask.question, "options": w.ask.options}}),
            ),
            // Refused for another reason, as work under way takes no comment.
            None => error(StatusCode::CONFLICT, &refused_why(&a)),
        },
        Ok(a) => comment_refused(&a),
        Err(d) => app.down(who, d),
    }
}

/// The most a debug output filed may be, as industry takes it.
const OUTPUT_MAX: usize = 2 << 20;
/// What a person says in each of the two fields of a filing, at most.
const SAID_MAX: usize = 4000;

/// A chat of the viewer's with its lines and records.
type Kept = (Chat, Vec<crate::store::Line>, Vec<crate::store::Record>);

/// Ticket `n`'s debug output (D17): industry's flow of it merged with
/// Obeya's record of the viewer's own chats about it, in its forms, and
/// whether the viewer may file it. Another person's chats are never read:
/// only the viewer's store is opened. A flow that cannot be read is said
/// so, never filled in.
async fn debug_output(app: &Arc<App>, who: &Who, f: &str, n: u64) -> R {
    let path = format!("ticket/{n}/debug");
    let (flow, can) = tokio::join!(
        industry::get(&*app.industry, &who.industry, f, &path),
        industry::get(&*app.industry, &who.industry, f, "report"),
    );
    let flow = match flow {
        Ok(a) if a.ok() => match answers::read::<answers::Flow>(&a.body) {
            Some(flow) if flow.issue == n => flow,
            _ => return error(StatusCode::BAD_GATEWAY, super::DOWN),
        },
        Ok(a) if a.status == 404 => {
            return error(StatusCode::NOT_FOUND, "There is no such ticket here.");
        }
        Ok(_) => return error(StatusCode::BAD_GATEWAY, super::DOWN),
        Err(d) => return app.down(who, d),
    };
    // What cannot be asked is no: filing then does not show.
    let report = match can {
        Ok(a) if a.ok() => answers::read::<answers::ReportCan>(&a.body).filter(|r| r.can),
        _ => None,
    };
    let Ok(p) = app.stores.person(&who.login) else {
        return store_failed();
    };
    let Ok(chats) = p.chats(f) else {
        return store_failed();
    };
    // A chat that cannot be read stops the output: one silently left out
    // would read, and be filed, as complete.
    let mine: Result<Vec<Kept>, String> = chats
        .into_iter()
        .filter(|c| c.ticket == Some(n) || c.filed == Some(n))
        .map(|c| {
            let lines = p.lines(&c.cid)?;
            let records = p.records(&c.cid)?;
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
async fn report(app: &Arc<App>, who: &Who, f: &str, body: &Value) -> R {
    let text = |k: &str| body[k].as_str().map(str::trim).unwrap_or("");
    let chars = |s: &str| s.chars().count();
    let title = text("title");
    if title.is_empty() || chars(title) > 200 || title.contains('\n') {
        return bad("The title must be one line of 1 to 200 characters.");
    }
    let (expected, instead) = (text("expected"), text("instead"));
    if expected.is_empty() || chars(expected) > SAID_MAX {
        return bad("Say what you expected, in at most 4000 characters.");
    }
    if chars(instead) > SAID_MAX {
        return bad("Say what happened instead in at most 4000 characters.");
    }
    let Some(output) = body["body"].as_str().filter(|o| !o.trim().is_empty()) else {
        return bad("The debug output is missing.");
    };
    if output.len() > OUTPUT_MAX {
        return bad("The debug output is longer than 2 MiB.");
    }
    let m = crate::mask::mask_secrets;
    let ask = json!({"title": m(title), "expected": m(expected), "instead": m(instead), "body": m(output)});
    match industry::post(&*app.industry, &who.industry, f, "report", ask).await {
        Ok(a) if a.ok() => match answers::read::<answers::Reported>(&a.body) {
            Some(r) => {
                ok(&json!({"url": r.url, "number": r.number, "repo": r.repo, "private": r.private}))
            }
            None => error(StatusCode::BAD_GATEWAY, super::DOWN),
        },
        Ok(a) if matches!(a.status, 400 | 403) => error(
            StatusCode::from_u16(a.status).unwrap_or(StatusCode::BAD_REQUEST),
            &a.error()
                .map_or("The issue could not be filed.".to_owned(), plain::sentence),
        ),
        Ok(a) => error(
            StatusCode::BAD_GATEWAY,
            &a.error().map_or(super::DOWN.to_owned(), plain::sentence),
        ),
        Err(d) => app.down(who, d),
    }
}

/// Industry's refusal of a comment that is not about an ask: a ticket that
/// is gone, or a comment it does not take, said as such. Only what it did
/// not answer reads as industry being out of reach, since trying again
/// would not change the rest.
fn comment_refused(a: &industry::Answer) -> R {
    match a.status {
        404 => error(StatusCode::NOT_FOUND, "There is no such open ticket here."),
        400 | 403 | 409 | 413 => error(StatusCode::CONFLICT, &refused_why(a)),
        _ => error(StatusCode::BAD_GATEWAY, super::DOWN),
    }
}

/// Why industry refused a press, in Obeya's words.
fn refused_why(a: &industry::Answer) -> String {
    a.error()
        .map_or("That is not allowed now.".to_owned(), plain::sentence)
}

fn search(app: &Arc<App>, who: &Who, f: &str, q: Option<&str>) -> R {
    let words = super::query(q, "q").unwrap_or_default();
    let words = words.trim();
    if words.is_empty() || words.chars().count() > 200 {
        return ok(&json!({"tickets": [], "messages": []}));
    }
    let tickets = app.tickets_of(f);
    let hits: Vec<Value> = decide::search_tickets(words, &tickets)
        .into_iter()
        .take(SEARCH_MAX)
        .filter_map(|h| {
            let t = tickets.iter().find(|t| t.n == h.n)?;
            Some(
                json!({"kind": "ticket", "n": t.n, "title": t.title, "stage": t.stage,
                        "release": t.release, "related": h.related, "pull": h.pull}),
            )
        })
        .collect();
    let Ok(p) = app.stores.person(&who.login) else {
        return store_failed();
    };
    let messages: Vec<Value> = app
        .search_messages(&who.login, f, words, SEARCH_MAX)
        .into_iter()
        .filter_map(|h| {
            let c = p.chat(f, &h.cid).ok()??;
            let by = match h.who.as_str() {
                "person" => format!("@{}", who.login),
                "helper" => c.helper.clone(),
                _ => "a note".to_owned(),
            };
            Some(json!({"kind": "message", "cid": h.cid, "seq": h.seq,
                        "title": c.title.unwrap_or_else(|| "A new chat".to_owned()),
                        "who": by, "snippet": h.snippet, "at": h.at, "related": h.related}))
        })
        .collect();
    ok(&json!({"tickets": hits, "messages": messages}))
}

fn add_command(app: &Arc<App>, who: &Who, f: &str, body: &Value) -> R {
    let name = body["name"].as_str().unwrap_or("").trim();
    let text = body["text"].as_str().unwrap_or("").trim();
    let shared = body["shared"].as_bool().unwrap_or(false);
    if !decide::is_command_name(name) {
        return error(
            StatusCode::CONFLICT,
            "Use lowercase letters, digits and dashes, and a name not built in.",
        );
    }
    if text.is_empty() || text.chars().count() > 2000 {
        return bad("A command needs what it does, in at most 2000 characters.");
    }
    let Ok(p) = app.stores.person(&who.login) else {
        return store_failed();
    };
    if p.commands(f)
        .unwrap_or_default()
        .iter()
        .any(|c| c.name == name)
    {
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
    if p.save_command(f, &c, app.now()).is_err() {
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
    json_reply(StatusCode::CREATED, &json!({"command": c.json()}))
}

fn share_command(app: &Arc<App>, who: &Who, f: &str, name: &str, body: &Value) -> R {
    let Ok(p) = app.stores.person(&who.login) else {
        return store_failed();
    };
    let Some(mut c) = p
        .commands(f)
        .unwrap_or_default()
        .into_iter()
        .find(|c| c.name == name)
    else {
        return error(
            StatusCode::NOT_FOUND,
            "There is no command of yours by that name.",
        );
    };
    c.shared = body["shared"].as_bool().unwrap_or(false);
    let shared = c.shared.then_some(c.text.as_str());
    if p.save_command(f, &c, app.now()).is_err()
        || app
            .stores
            .share_command(f, name, &who.login, shared, app.now())
            .is_err()
    {
        return store_failed();
    }
    ok(&json!({"command": c.json()}))
}

fn remove_command(app: &Arc<App>, who: &Who, f: &str, name: &str) -> R {
    let Ok(p) = app.stores.person(&who.login) else {
        return store_failed();
    };
    match p.remove_command(f, name) {
        Ok(true) => {
            let _ = app
                .stores
                .share_command(f, name, &who.login, None, app.now());
            ok(&json!({"removed": true}))
        }
        Ok(false) => error(
            StatusCode::NOT_FOUND,
            "There is no command of yours by that name.",
        ),
        Err(_) => store_failed(),
    }
}

/// The live stream: NDJSON, one event a line, a blank line to keep it
/// open, and an end after ten minutes, when the page connects again.
fn live(app: &Arc<App>, who: &Who, f: &str) -> R {
    let (tx, rx) = mpsc::channel::<Bytes>(64);
    let mut mine = app.hub.listen_person(&who.login);
    let mut facts = app.hub.listen_factory(f);
    app.upstream(f, &who.login);
    if let Some(w) = app.fixture() {
        w.news_start(app);
    }
    let app2 = Arc::clone(app);
    let (who2, f2) = (who.clone(), f.to_owned());
    tokio::spawn(async move {
        let line = |v: Value| Bytes::from(format!("{v}\n"));
        if tx
            .send(line(json!({"kind": "hello", "at": app2.now()})))
            .await
            .is_err()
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
        let signed_out = || line(json!({"kind": "signed_out", "error": super::SIGN_IN}));
        let end = tokio::time::Instant::now() + STREAM_LIFE;
        let mut keep = tokio::time::interval(KEEP_ALIVE);
        keep.tick().await;
        loop {
            let out = tokio::select! {
                () = tokio::time::sleep_until(end) => break,
                _ = keep.tick() => Bytes::from_static(b"\n"),
                e = mine.recv() => match e {
                    Ok(e) if e.factory == f2 => {
                        let stop = e.value["kind"] == json!("signed_out");
                        if stop {
                            let _ = tx.send(line(e.value)).await;
                            break;
                        }
                        line(e.value)
                    }
                    Ok(_) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
                v = facts.recv() => match v {
                    // Held back: the checks below end the stream.
                    Ok(_) if !reader() => Bytes::new(),
                    Ok(v) => {
                        if v["kind"] == json!("tickets") && !gone() {
                            let needs = app2.needs(&who2.login, &f2);
                            if tx.send(line(v)).await.is_err() {
                                break;
                            }
                            line(json!({"kind": "needs", "needs": needs}))
                        } else {
                            line(v)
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
        HeaderValue::from_static("application/x-ndjson"),
    );
    r
}
