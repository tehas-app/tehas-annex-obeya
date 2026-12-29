//! A ticket as the person reads it: its chat, the console of its work,
//! its view, a comment, and its debug output with the filing of it.

use std::sync::Arc;

use hyper::StatusCode;
use serde::Deserialize;
use serde_json::json;

use super::super::chat;
use super::super::requests::{Body, Sent};
use super::super::{App, Who, error, json_reply, ok, store_failed};
use super::{NOT_READ, R, asked, bad, chat_json, make_chat};
use crate::live::News;
use crate::turn::{self, Mode};
use obeya_core::answers::{Comment, Ticket};
use obeya_core::asks::{CommentAsk, ReportAsk};
use obeya_core::decide;
use obeya_core::outcomes::{Fail, Why};
use obeya_port::industry::On;
use obeya_port::store::{Chat, ChatKind, Line, LineData, Record, Speaker};

/// What the report route says when the output was not given, or is blank.
const NO_OUTPUT: &str = "The debug output is missing.";
/// What the filing route says when industry will not file, and gave no
/// words of its own.
const NOT_FILED: &str = "The issue could not be filed.";

pub(super) async fn ticket_chat(app: &Arc<App>, who: &Who, f: &str, n: u64) -> R {
    // Fail closed: an unopenable store is refused before the opening is
    // kept, as the opening gate did. The keeping itself is a note the
    // person need not see, but a store that answers nothing must not
    // reach the chat read below with the opening lost.
    let Ok(..) = app.stores.own(&who.owner) else {
        return store_failed();
    };
    if let Err(e) = app.stores.opened(&who.owner, f, n, app.now()) {
        app.warn(format_args!(
            "tehas-obeya: #{n}: its opening was not kept: {e}"
        ));
    }
    match app.stores.chat_about(&who.owner, f, n) {
        Ok(Some(c)) => return chat_json(app, &who.owner, &c),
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
    let c = match make_chat(app, &who.owner, f, kind, Some(n), Some(t.title.clone())) {
        Ok(c) => c,
        Err(_) => return store_failed(),
    };
    for m in std::iter::once(n).chain(t.parts.iter().copied()) {
        app.unkept(
            &c.cid,
            &format!("the watch on #{m}"),
            app.stores.watch(&who.owner, f, m, &c.cid),
        );
    }
    let app2 = Arc::clone(app);
    let (owner, f2, cid) = (who.owner.clone(), f.to_owned(), c.cid.clone());
    let delay = app.delay();
    app.work(&who.owner, f, &c.cid, async move {
        tokio::time::sleep(delay).await;
        turn::run(app2, owner, f2, cid, Mode::Intro).await
    });
    let c = app
        .stores
        .chat(&who.owner, f, &c.cid)
        .ok()
        .flatten()
        .unwrap_or(c);
    chat_json(app, &who.owner, &c)
}

/// The console of the work on ticket `n`, a piece at a time, as industry
/// reads it from the factory as the person: from `offset`, or the latest
/// piece when none is asked. What does not read is the factory not being
/// reachable, never a guess.
pub(super) async fn session_log(app: &Arc<App>, who: &Who, f: &str, n: u64, q: Option<&str>) -> R {
    let offset = super::super::query(q, "offset").and_then(|o| o.parse::<u64>().ok());
    let on = On {
        session: &who.industry,
        factory: f,
    };
    match app.industry.console(on, n, offset).await {
        Ok(c) => match decide::console::session_piece(&c) {
            Some(p) => ok(&p),
            None => error(StatusCode::BAD_GATEWAY, super::super::DOWN),
        },
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            error(StatusCode::NOT_FOUND, decide::text::NO_SUCH_OPEN_TICKET)
        }
        Err(Fail::Down(d)) => app.down(who, d),
        Err(Fail::Unreadable | Fail::Refused(_)) => {
            error(StatusCode::BAD_GATEWAY, super::super::DOWN)
        }
    }
}

pub(super) async fn view(app: &Arc<App>, who: &Who, f: &str, n: u64) -> R {
    let on = On {
        session: &who.industry,
        factory: f,
    };
    match app.industry.ticket(on, n).await.and_then(Ticket::read) {
        Ok(a) => {
            chat::tell_millwright(app, &who.owner, f, n, &a.read.millwright.acts);
            ok(&chat::with_stage(app, f, n, &a.read.state, a.doc))
        }
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            error(StatusCode::NOT_FOUND, decide::text::NO_SUCH_OPEN_TICKET)
        }
        Err(Fail::Down(d)) => app.down(who, d),
        Err(Fail::Unreadable | Fail::Refused(_)) => {
            error(StatusCode::BAD_GATEWAY, super::super::DOWN)
        }
    }
}

/// A comment on a ticket, its words read as sent, whether it answers the
/// millwright's ask, and the name the page gives this press: sent again
/// with the same name and words, it is posted once.
#[derive(Deserialize)]
struct CommentBody {
    #[serde(default)]
    text: Sent<String>,
    answers_ask: bool,
    #[serde(default)]
    press: Sent<String>,
}

pub(super) async fn comment(app: &Arc<App>, who: &Who, f: &str, n: u64, body: &Body) -> R {
    const SAY: &str = "A comment needs words, and not too many.";
    let CommentBody {
        text,
        answers_ask,
        press,
    } = match asked(body, NOT_READ) {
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
    // A press with no name presses every time, as before; one with a name
    // that does not hold is refused, never sent as a press with none.
    let key = match press {
        Sent::Missing => None,
        Sent::Is(name) => match decide::logbook::comment_key(&name, text) {
            Some(key) => Some(key),
            None => return bad(NOT_READ),
        },
        Sent::Other => return bad(NOT_READ),
    };
    let ask = CommentAsk {
        text: text.to_owned(),
        answers_ask,
        key,
    };
    let on = On {
        session: &who.industry,
        factory: f,
    };
    match app.industry.comment(on, n, &ask).await {
        Ok(Comment::Posted(c)) => {
            let about = app.stores.chat_about(&who.owner, f, n);
            if let Err(e) = &about {
                eprintln!("tehas-obeya: a chat about #{n}: {e}");
            }
            if let Ok(Some(chat)) = about {
                let said = app.append(
                    &who.owner,
                    f,
                    &chat.cid,
                    Speaker::Note,
                    &format!("@{} posted a comment on #{n}", who.owner.login()),
                    LineData::default(),
                );
                app.unkept(&chat.cid, "the note of a comment posted", said);
            }
            app.hub.to_factory(f, News::TicketChanged { n });
            ok(&json!({"url": c.url}))
        }
        Ok(Comment::AskWaits(w)) => {
            let mut said = super::super::Said::why(
                "The millwright waits for an answer here. This comment will be taken as your answer, and it is posted on the ticket where the millwright keeps it.",
            );
            said.ask = Some(super::super::SaidAsk {
                question: w.ask.question,
                options: w.ask.options,
            });
            json_reply(StatusCode::CONFLICT, &said)
        }
        // The same press is on its way still: nothing more is posted.
        Ok(Comment::OnWay) => json_reply(
            StatusCode::CONFLICT,
            &super::super::Said::why("That comment is already on its way. Try again in a moment."),
        ),
        // Refused for another reason, as work under way takes no comment.
        Err(f) => app.failed(who, f, "That is not allowed now."),
    }
}

/// A chat of the viewer's with its lines and records.
type Kept = (Chat, Vec<Line>, Vec<Record>);

/// The forms of a debug output the room may ask for, by `form=`: the
/// plain text with the chat log (the one given when none is named), the
/// text without it, the Markdown and the JSON Lines.
const DEBUG_FORMS: [&str; 4] = ["text", "flow", "markdown", "jsonl"];
/// What the debug route says of a form it does not have.
const NO_SUCH_FORM: &str = "There is no such form of the debug output.";
/// The line that ends a debug output cut to fit one answer.
const CAPPED_NOTE: &str = "\n[The rest is left out: the output is longer than one answer holds.]\n";

/// Ticket `n`'s debug output (D17): industry's flow of it merged with
/// Obeya's record of the viewer's own chats about it, in the one form the
/// query names, and whether the viewer may file it. One form an answer,
/// each cut to fit [`decide::limits::ANSWER_BYTES`] (`capped` says so),
/// so the answer always reaches the room through the relay. Another
/// person's chats are never read: only the viewer's store is opened. A
/// flow that cannot be read is said so, never filled in.
pub(super) async fn debug_output(app: &Arc<App>, who: &Who, f: &str, n: u64, q: Option<&str>) -> R {
    let form = super::super::query(q, "form").unwrap_or_else(|| "text".to_owned());
    let Some(form) = DEBUG_FORMS.into_iter().find(|w| *w == form) else {
        return bad(NO_SUCH_FORM);
    };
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
            return error(StatusCode::BAD_GATEWAY, super::super::DOWN);
        }
    };
    // What cannot be asked is no: filing then does not show.
    let report = can.ok().filter(|r| r.can);
    let Ok(chats) = app.stores.chats(&who.owner, f) else {
        return store_failed();
    };
    // A chat that cannot be read stops the output: one silently left out
    // would read, and be filed, as complete.
    let mine: Result<Vec<Kept>, String> = chats
        .into_iter()
        .filter(|c| c.ticket == Some(n) || c.filed == Some(n))
        .map(|c| {
            let lines = app.stores.lines(&who.owner, &c.cid)?;
            let records = app.stores.records(&who.owner, &c.cid)?;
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
    let own = crate::debug::own_events(who.owner.login(), &named);
    let out = crate::debug::output(f, n, &flow, own, app.now());
    let report = match report {
        Some(r) => json!({"can": true, "repo": r.repo, "private": r.private}),
        None => json!({"can": false}),
    };
    let output = match form {
        "flow" => &out.flow,
        "markdown" => &out.markdown,
        "jsonl" => &out.jsonl,
        _ => &out.text,
    };
    let answer = |output: &str, capped: bool| {
        let mut a = json!({"title": out.title, "capped": capped, "report": report});
        a[form] = json!(output);
        a
    };
    let size = |output: &str, capped: bool| {
        serde_json::to_string(&answer(output, capped)).map_or(usize::MAX, |t| t.len())
    };
    let (shown, capped) = fitted(output, form == "jsonl", decide::limits::ANSWER_BYTES, size);
    ok(&answer(&shown, capped))
}

/// `output` as one answer may hold it, and whether it was cut: whole when
/// the answer's JSON, as `size` measures it, is at most `max` bytes, else
/// the longest start of it that fits, ended at a line where one is and,
/// but for JSON Lines, by [`CAPPED_NOTE`]. Each byte cut takes at least a
/// byte off the JSON, so each try fits or cuts more, and an empty output
/// always fits an answer of a few words.
fn fitted(
    output: &str,
    lines_only: bool,
    max: usize,
    size: impl Fn(&str, bool) -> usize,
) -> (String, bool) {
    let mut over = size(output, false).saturating_sub(max);
    if over == 0 {
        return (output.to_owned(), false);
    }
    let note = if lines_only { "" } else { CAPPED_NOTE };
    let mut keep = output.len().saturating_sub(over + note.len());
    loop {
        while !output.is_char_boundary(keep) {
            keep -= 1;
        }
        // Whole lines where there are lines to keep.
        if let Some(end) = output[..keep].rfind('\n') {
            keep = end + 1;
        } else if lines_only {
            keep = 0;
        }
        let cut = format!("{}{note}", &output[..keep]);
        over = size(&cut, true).saturating_sub(max);
        if over == 0 || keep == 0 {
            return (cut, true);
        }
        keep = keep.saturating_sub(over);
    }
}

/// A debug output filed as an issue (D17), with the person's two answers.
/// Each field is read as sent, so the route says which one does not hold.
#[derive(Deserialize)]
struct ReportBody {
    #[serde(default)]
    title: Sent<String>,
    #[serde(default)]
    expected: Sent<String>,
    #[serde(default)]
    instead: Sent<String>,
    #[serde(default)]
    body: Sent<String>,
}

/// A debug output filed as an issue, as the person, through industry: the
/// person's two answers first, then the output as the page showed it,
/// masked again here. Industry asks the tracker again whether they may.
pub(super) async fn report(app: &Arc<App>, who: &Who, f: &str, body: &Body) -> R {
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
            "The debug output is longer than {} KiB.",
            ReportAsk::OUTPUT_MAX >> 10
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
        Err(Fail::Refused(r)) => error(StatusCode::BAD_GATEWAY, &r.sentence_or(super::super::DOWN)),
        Err(Fail::Unreadable) => error(StatusCode::BAD_GATEWAY, super::super::DOWN),
        Err(Fail::Down(d)) => app.down(who, d),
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
    fn a_comment_keeps_its_words_as_sent_and_reads_its_answer() {
        let CommentBody {
            text,
            answers_ask,
            press,
        } = read(r#"{"text":"Looks good","answers_ask":true}"#).expect("a comment");
        assert_eq!(
            (text.given().as_deref(), answers_ask),
            (Some("Looks good"), true)
        );
        assert!(matches!(press, Sent::Missing));
        let CommentBody { text, .. } =
            read(r#"{"text":5,"answers_ask":false}"#).expect("a comment");
        assert!(matches!(text, Sent::Other));
        let CommentBody { text, .. } = read(r#"{"answers_ask":false}"#).expect("a comment");
        assert!(matches!(text, Sent::Missing));
        for off in [r#"{"text":"x"}"#, r#"{"text":"x","answers_ask":"yes"}"#] {
            assert!(read::<CommentBody>(off).is_none(), "{off}");
        }
    }

    #[test]
    fn a_report_keeps_each_field_as_sent_for_the_route() {
        let ReportBody {
            title,
            expected,
            instead,
            body,
        } = read(r#"{"title":"t","expected":"e","instead":"i","body":"b"}"#).expect("a report");
        assert_eq!(
            [title, expected, instead, body].map(|s| s.given()),
            ["t", "e", "i", "b"].map(|s| Some(s.to_owned()))
        );
        let ReportBody {
            title,
            expected,
            instead,
            body,
        } = read(r#"{"title":1,"expected":null,"instead":[]}"#).expect("a report");
        assert!(matches!(
            (title, expected, instead, body),
            (Sent::Other, Sent::Missing, Sent::Other, Sent::Missing)
        ));
    }
}
