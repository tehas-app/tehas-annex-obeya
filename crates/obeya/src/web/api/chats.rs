//! The person's chats: a new chat and the chat's view, a message, a
//! choice, a line's press, the draft, its keeping, a pin, and a chat's
//! removal with its logbook entry.

use std::sync::Arc;

use hyper::StatusCode;
use serde::Deserialize;
use serde_json::json;

use super::super::chat;
use super::super::requests::{Body, PressAsk};
use super::super::{App, Who, error, json_reply, ok, store_failed};
use super::{
    Gone, NOT_READ, R, asked, chat_gone, chat_json, draft_line, make_chat, none_to_remove,
    not_here, once_gone, own, stale, version_of,
};
use crate::config::Limits;
use obeya_core::answers::Comment;
use obeya_core::asks::CommentAsk;
use obeya_core::decide;
use obeya_port::industry::On;
use obeya_port::store::{Chat, ChatKind, Claim, Line, LineData, Speaker, Stale, Use};

pub(super) fn new_chat(app: &Arc<App>, who: &Who, f: &str) -> R {
    // The blank chat already there is the new one; chats that cannot be
    // read make none beside them.
    let Ok(chats) = app.stores.chats(&who.owner, f) else {
        return store_failed();
    };
    let mut blank = None;
    for c in chats {
        if c.kind != ChatKind::Wizard || c.title.is_some() {
            continue;
        }
        match app.stores.lines(&who.owner, &c.cid) {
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
        None => match make_chat(app, &who.owner, f, ChatKind::Wizard, None, None) {
            Ok(c) => c,
            Err(_) => return store_failed(),
        },
    };
    app.send_chat(&who.owner, f, &c.cid);
    let Some(chat) = app.summary(&who.owner, &c) else {
        return store_failed();
    };
    json_reply(StatusCode::CREATED, &json!({"chat": chat}))
}

pub(super) fn chat_view(app: &Arc<App>, who: &Who, f: &str, cid: &str) -> R {
    match own(app, who, f, cid) {
        Ok(c) => chat_json(app, &who.owner, &c),
        Err(r) => r,
    }
}

/// A message: its words and the ids of the files sent with it.
#[derive(Deserialize)]
struct SayBody {
    text: String,
    files: Vec<String>,
}

pub(super) async fn say(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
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
        .uses_since(&who.owner, Use::Message, now - decide::limits::WINDOW_MS)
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
        let mut said = super::super::Said::why(r.text());
        said.limit = Some(limit_word(r).to_owned());
        return json_reply(status, &said);
    }
    // The files are read before the version moves, so a failure leaves
    // the chat as it was for a try again.
    let Ok(files) = app.stores.files(&who.owner, cid, &ids) else {
        return store_failed();
    };
    if files.len() != ids.len() {
        return not_here();
    }
    match app.stores.bump(&who.owner, cid, version) {
        Ok(Ok(_)) => {}
        Ok(Err(Stale::Changed(v))) => return stale(v),
        Ok(Err(Stale::Gone)) => return not_here(),
        Err(_) => return store_failed(),
    }
    // A message that cannot be counted is not sent, as a call to the model
    // that cannot be counted ends the turn: the limit fails closed.
    if app.stores.used(&who.owner, Use::Message, 1, now).is_err() {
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
            .set_title(&who.owner, cid, &decide::naming::title_from(&text));
        app.unkept(cid, "its title", title);
    } else if c.kind == ChatKind::Wizard && c.title.is_none() && text == chat::START {
        app.unkept(
            cid,
            "its title",
            app.stores.set_title(&who.owner, cid, "New ticket"),
        );
    }
    let line = match app.append(&who.owner, f, cid, Speaker::Person, &text, data) {
        Ok(l) => l,
        Err(_) => return store_failed(),
    };
    if text.is_empty() {
        let app2 = Arc::clone(app);
        let (owner, f2, cid2) = (who.owner.clone(), f.to_owned(), cid.to_owned());
        app.work(&who.owner, f, cid, async move {
            tokio::time::sleep(app2.delay()).await;
            let n = files.len();
            let what = if n == 1 {
                "the file".to_owned()
            } else {
                format!("{n} files")
            };
            let said = app2.append(
                &owner,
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
            who.owner.clone(),
            f.to_owned(),
            cid.to_owned(),
            line.seq,
            text,
        );
        app.work(&who.owner, f, cid, fut);
    }
    let version = app
        .stores
        .chat(&who.owner, f, cid)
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

/// A choice made in a line.
#[derive(Deserialize)]
struct ChooseBody {
    seq: u64,
    choice: String,
}

pub(super) async fn choose(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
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
    if let Err(r) = chat::choosable(app, &who.owner, cid, seq, choice) {
        return r;
    }
    // Not the whole chat's version: a press depends only on its choice
    // being open, and the page may not yet have heard of a change that
    // came with the choice (decide::choices::choice_press).
    let line = match app
        .stores
        .claim_choice(&who.owner, cid, version, seq, choice)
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
                .chat(&who.owner, f, cid)
                .ok()
                .flatten()
                .map_or(version, |c| c.version);
            json_reply(StatusCode::ACCEPTED, &chat::Chosen { version, go })
        }
        Err(r) => r,
    }
}

/// The press in a line.
#[derive(Deserialize)]
struct PressLineBody {
    seq: u64,
}

pub(super) async fn press_line(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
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
    let line = match app.stores.line(&who.owner, cid, seq) {
        Ok(Some(l)) => l,
        Ok(None) => return not_here(),
        Err(_) => return store_failed(),
    };
    let Some(press) = line.data.press else {
        return error(StatusCode::CONFLICT, "There is no press in that line.");
    };
    let n = press.n;
    match app.stores.bump(&who.owner, cid, version) {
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
                .chat(&who.owner, f, cid)
                .ok()
                .flatten()
                .map_or(version, |c| c.version);
            ok(&json!({"version": version, "said": said}))
        }
        Err(r) => r,
    }
}

/// A draft split or kept as one, and which sub-tickets are on. A key left
/// out leaves that part of the draft as it is.
#[derive(Deserialize)]
struct DraftBody {
    split: Option<bool>,
    subs: Option<Vec<bool>>,
}

pub(super) fn draft(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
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
    match app.stores.bump(&who.owner, cid, version) {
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
    if app.stores.set_draft(&who.owner, cid, Some(&d)).is_err() {
        return store_failed();
    }
    if let Some(mut l) = draft_line(app, &who.owner, cid) {
        l.data.draft = Some(d.clone());
        app.update_line(&who.owner, f, cid, &l);
    }
    let version = app
        .stores
        .chat(&who.owner, f, cid)
        .ok()
        .flatten()
        .map_or(version, |c| c.version);
    ok(&json!({"draft": d, "version": version}))
}

pub(super) fn keep(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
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
    if app.stores.set_kept(&who.owner, cid, true).is_err() {
        return store_failed();
    }
    if app
        .append(
            &who.owner,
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
        .chat(&who.owner, f, cid)
        .ok()
        .flatten()
        .map_or(version, |c| c.version);
    ok(&json!({"version": version}))
}

/// A chat pinned or unpinned.
#[derive(Deserialize)]
struct PinBody {
    on: bool,
}

pub(super) fn pin(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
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
        let Ok(pins) = app.stores.pins(&who.owner, f) else {
            return store_failed();
        };
        if pins.len() >= decide::limits::PINS_MAX {
            return error(StatusCode::CONFLICT, &decide::limits::pins_full());
        }
        if app
            .stores
            .set_pinned(&who.owner, cid, Some(app.now()))
            .is_err()
        {
            return store_failed();
        }
    } else if !on && app.stores.set_pinned(&who.owner, cid, None).is_err() {
        return store_failed();
    }
    app.send_chat(&who.owner, f, cid);
    match app.stores.pins(&who.owner, f) {
        Ok(pins) => ok(&json!({"pins": pins})),
        Err(_) => store_failed(),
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

/// A chat removed: whether it goes to its ticket's logbook first, and
/// whether that entry answers the millwright's ask.
#[derive(Deserialize)]
struct RemoveBody {
    log: bool,
    answers_ask: bool,
}

pub(super) async fn remove(app: &Arc<App>, who: &Who, f: &str, cid: &str, body: &Body) -> R {
    let c = match own(app, who, f, cid) {
        Ok(c) => c,
        // What is no id of a chat never was one, so no copy has it.
        Err(r) if r.status() == StatusCode::NOT_FOUND && decide::refs::is_chat_id(cid) => {
            let Some(place) = app.file_place().await else {
                return store_failed();
            };
            let who = who.clone();
            return app
                .file_task(place, move |app| none_to_remove(app, &who))
                .await;
        }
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
        let Ok(lines) = app.stores.lines(&who.owner, cid) else {
            return store_failed();
        };
        let text = as_comment(who.owner.login(), &c, &lines);
        // Where the millwright asks, the logbook entry is its answer only
        // when the person has said so (A15).
        let ask = CommentAsk {
            text,
            answers_ask,
            // One key per removal, the chat's own id: every retry of it
            // sends the same key, so industry posts the entry once and
            // answers a repeat with the first press's url.
            key: Some(format!("chat-removal {cid}")),
        };
        let on = On {
            session: &who.industry,
            factory: f,
        };
        match app.industry.comment(on, n, &ask).await {
            Ok(Comment::Posted(c)) => logged = Some(c.url),
            // An earlier press of this removal is already on its way:
            // nothing is posted and nothing of the chat is touched, so the
            // removal stays pending and the person presses again. A retry
            // once that press lands gets its url from industry; once
            // industry no longer holds it as fresh, the retry posts the
            // entry once.
            Ok(Comment::OnWay) => {
                return json_reply(
                    StatusCode::CONFLICT,
                    &super::super::Said::why(
                        "The logbook entry is already on its way to the ticket. Try removing the chat again in a moment.",
                    ),
                );
            }
            Ok(Comment::AskWaits(w)) => {
                let mut said = super::super::Said::why(
                    "The millwright waits for an answer here. This logbook entry will be taken as your answer, and it is posted on the ticket where the millwright keeps it.",
                );
                said.ask = Some(super::super::SaidAsk {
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
    let here = app.at_work.enter(&who.owner);
    app.file_task(place, move |app| {
        let _here = here;
        removed(app, &who, &f, &cid, logged)
    })
    .await
}

/// A chat that is removed, and its entry in the ticket's logbook.
fn gone_chat(logged: Option<String>) -> Gone<'static> {
    Gone {
        done: json!({"removed": true, "logged": logged}),
        words: "The chat is removed.",
        it: "it",
    }
}

/// A chat's removal, whole, once its logbook entry is posted: it does not
/// stop when its caller goes away.
fn removed(app: &App, who: &Who, f: &str, cid: &str, logged: Option<String>) -> R {
    // Memory first, as in `clear`; the pages hear the chat is gone only
    // once the store has removed it.
    if app.memory.remove(&who.owner, f, cid).is_err() {
        return store_failed();
    }
    let is_whole;
    match app.stores.remove_chat(&who.owner, f, cid) {
        Ok(r) if r.done => {
            is_whole = r.after.is_none();
            if let Some(e) = r.after {
                app.warn(format_args!(
                    "tehas-obeya: chat {cid}: removed; after it, {e}"
                ));
            }
        }
        Ok(_) => return none_to_remove(app, who),
        Err(_) => {
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                super::super::CHAT_FORGOTTEN,
            );
        }
    }
    chat_gone(app, who, f, cid);
    app.send_needs(&who.owner, f);
    let gone = gone_chat(logged);
    let said = ok(&gone.done);
    if is_whole {
        said
    } else {
        once_gone(app, who, said, gone)
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use serde::de::DeserializeOwned;

    use super::*;

    /// `raw` read as its route reads it: a body, then the route's type.
    fn read<T: DeserializeOwned>(raw: &str) -> Option<T> {
        Body::of(&Bytes::copy_from_slice(raw.as_bytes())).and_then(|b| b.read())
    }

    #[test]
    fn a_message_reads_its_words_and_files() {
        let SayBody { text, files } =
            read(r#"{"text":"hello","files":["a","b"],"extra":1}"#).expect("a message");
        assert_eq!(
            (text.as_str(), files),
            ("hello", vec!["a".to_owned(), "b".to_owned()])
        );
        for off in [
            r#"{"text":"hello"}"#,
            r#"{"files":[]}"#,
            r#"{"text":5,"files":[]}"#,
            r#"{"text":"hello","files":"a"}"#,
            r#"{"text":"hello","files":[1]}"#,
        ] {
            assert!(read::<SayBody>(off).is_none(), "{off}");
        }
    }

    #[test]
    fn a_choice_reads_its_line_and_choice() {
        let ChooseBody { seq, choice } = read(r#"{"seq":3,"choice":"Yes"}"#).expect("a choice");
        assert_eq!((seq, choice.as_str()), (3, "Yes"));
        for off in [
            r#"{"seq":3}"#,
            r#"{"choice":"Yes"}"#,
            r#"{"seq":"3","choice":"Yes"}"#,
            r#"{"seq":-1,"choice":"Yes"}"#,
            r#"{"seq":3,"choice":1}"#,
        ] {
            assert!(read::<ChooseBody>(off).is_none(), "{off}");
        }
    }

    #[test]
    fn a_press_in_a_line_reads_its_line() {
        let PressLineBody { seq } = read(r#"{"seq":7}"#).expect("a press");
        assert_eq!(seq, 7);
        for off in [
            r#"{}"#,
            r#"{"seq":"7"}"#,
            r#"{"seq":1.5}"#,
            r#"{"seq":null}"#,
        ] {
            assert!(read::<PressLineBody>(off).is_none(), "{off}");
        }
    }

    #[test]
    fn a_draft_change_reads_each_part_or_leaves_it_out() {
        let DraftBody { split, subs } =
            read(r#"{"split":true,"subs":[true,false]}"#).expect("a draft change");
        assert_eq!((split, subs), (Some(true), Some(vec![true, false])));
        // A key left out, or null, leaves that part as it is.
        for raw in ["", r#"{}"#, r#"{"split":null,"subs":null}"#] {
            let DraftBody { split, subs } = read(raw).expect("a draft change");
            assert_eq!((split, subs), (None, None), "{raw}");
        }
        for off in [r#"{"split":"yes"}"#, r#"{"subs":true}"#, r#"{"subs":[1]}"#] {
            assert!(read::<DraftBody>(off).is_none(), "{off}");
        }
    }

    #[test]
    fn a_pin_reads_on_or_off() {
        let PinBody { on } = read(r#"{"on":false}"#).expect("a pin");
        assert!(!on);
        for off in [r#"{}"#, r#"{"on":"true"}"#, r#"{"on":1}"#, r#"{"on":null}"#] {
            assert!(read::<PinBody>(off).is_none(), "{off}");
        }
    }

    #[test]
    fn a_removal_reads_both_its_answers() {
        let RemoveBody { log, answers_ask } =
            read(r#"{"log":true,"answers_ask":false}"#).expect("a removal");
        assert_eq!((log, answers_ask), (true, false));
        for off in [
            r#"{"log":true}"#,
            r#"{"answers_ask":false}"#,
            r#"{"log":"true","answers_ask":false}"#,
            r#"{"log":true,"answers_ask":0}"#,
        ] {
            assert!(read::<RemoveBody>(off).is_none(), "{off}");
        }
    }
}
