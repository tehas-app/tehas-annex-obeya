//! The presses a person makes from a chat or a ticket's page: a press, an
//! answer, a close, a choice in a line, a point added to a ticket's text
//! or a change made to it, and their refusals.

use std::sync::Arc;

use hyper::{Response, StatusCode};
use serde::Serialize;
use serde_json::json;

use super::super::requests::{CloseAsk, PressAsk};
use super::super::{App, DOWN, NO_READ, Out, Who, error, store_failed};
use super::note;
use crate::live::News;
use crate::turn::{self, Mode};
use obeya_core::answers::{Fields, Preview, Ticket, Verbatim};
use obeya_core::asks::{AnswerAsk, AsCame, ChangeAsk, MoveAsk, Place, Press, PressKind};
use obeya_core::decide;
use obeya_core::decide::releases::Slot;
use obeya_core::outcomes::{Down, Fail, Why};
use obeya_port::industry::On;
use obeya_port::store::{
    Action, EditState, Line, LineData, Owner, Pressed, RecordData, Refused, Sent, Speaker,
};

/// The page's view of a ticket: industry's document passed through whole,
/// in Obeya's words, with Obeya's stage, frozen and `tryIt` added. It is on
/// R4's pass-through list (`docs/architecture.md`).
#[derive(Serialize)]
#[serde(transparent)]
pub(in super::super) struct PageView {
    doc: Fields,
}

/// What a press or a close answers the page: the sentence said, and the
/// ticket's view after it.
#[derive(Serialize)]
pub(in super::super) struct Done {
    pub(in super::super) said: String,
    pub(in super::super) view: PageView,
}

/// What a choice answers the page: the chat's version, and where the page
/// goes next, if anywhere.
#[derive(Serialize)]
pub(in super::super) struct Chosen {
    pub(in super::super) version: u32,
    pub(in super::super) go: Option<Go>,
}

/// Where the page goes after a choice: the board's milestones, planned
/// automatically; a ticket; or another chat.
#[derive(Serialize)]
#[serde(untagged)]
pub(in super::super) enum Go {
    Plan {
        view: &'static str,
        plan: &'static str,
    },
    Ticket {
        ticket: u64,
    },
    Chat {
        cid: String,
    },
}

/// What a press that does not read as one is refused with.
pub(in super::super) const NOT_A_PRESS: &str = "That is not a press.";

/// The page's view of a ticket from industry: its answer with Obeya's
/// stage and frozen added, and where to try it in place of the preview:
/// whenever its preview is up, at any stage (D40). `state` is the very
/// one the caller read from this answer: an answer that does not read as
/// a view never reaches here, so the server writes no kind, stage or
/// frozen of its own guessing (rule 4, the beta boss's F4 of 2026-11-26).
pub(in super::super) fn with_stage(
    app: &App,
    factory: &str,
    n: u64,
    state: &obeya_core::answers::ViewState,
    view: Verbatim,
) -> PageView {
    let mut plain = view;
    plain.plain_view();
    let mut doc = plain.into_fields();
    // A document that is not an object is passed through as it came.
    if doc.is_object_it() {
        let preview = doc.read_as::<Preview>("preview");
        let link = decide::tickets::try_it(preview.as_ref());
        doc.drop_keys(&["preview"]);
        doc.set("tryIt", &link);
        // The page names a plugin's phase by Obeya's kind, as on the list.
        let kind = state.obeya_kind();
        doc.set_in("state", "kind", &kind);
        doc.set("stage", &decide::state::stage(&kind));
        let listed = app.ticket(factory, n);
        let frozen =
            decide::state::frozen_now(&kind, listed.as_ref().map(|t| (t.frozen, t.kind.as_str())));
        doc.set("frozen", &frozen);
    }
    PageView { doc }
}

/// A refusal `press_sent` hands back: the answer to the person, and the
/// one sentence its body says, kept typed so the record never reparses
/// what was already written.
struct Refusal {
    response: Response<Out>,
    refused: Refused,
}

/// A refusal that only says why: the body it writes, and the same
/// sentence for the record.
fn refusal(status: StatusCode, why: &str) -> Refusal {
    Refusal {
        response: error(status, why),
        refused: Refused::of_sentence(why),
    }
}

/// What `App::down` answers, with the sentence its body says for the
/// record.
fn down_refusal(app: &App, who: &Who, d: Down) -> Refusal {
    let why = match d {
        Down::SignIn => obeya_core::plain::SIGN_IN,
        Down::Unreachable | Down::Unheard => DOWN,
        Down::NotReader => NO_READ,
    };
    Refusal {
        response: app.down(who, d),
        refused: Refused::of_sentence(why),
    }
}

/// A person's press on ticket `n`, made now through industry's own press
/// route, in a task of its own so a closed page cannot cut it short. The
/// sentence said, and the ticket's view after it.
pub(in super::super) async fn press(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    n: u64,
    act: &PressAsk,
    here: Option<&str>,
) -> Result<Done, Response<Out>> {
    let r = press_recorded(app, who, factory, n, act, here).await;
    r.map_err(|r| r.response)
}

/// [`press`], with the refusal's sentence beside its answer.
async fn press_recorded(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    n: u64,
    act: &PressAsk,
    here: Option<&str>,
) -> Result<Done, Refusal> {
    let r = press_sent(app, who, factory, n, act, here).await;
    if !app.experimental() {
        return r;
    }
    // The press as sent and what came of it, for the debug output (D17).
    let (answer, refused) = match &r {
        Ok(_) => ("accepted".to_owned(), None),
        Err(r) => (
            format!("refused ({})", r.response.status().as_u16()),
            Some(r.refused.clone()),
        ),
    };
    let about = ticket_chat(app, &who.owner, factory, n);
    if let Some(cid) = here.map(str::to_owned).or(about) {
        let sent = RecordData::Sent(Sent {
            n,
            press: act.whole.clone(),
            answer,
            refused,
        });
        let kept = app.stores.record(&who.owner, &cid, app.now(), &sent);
        app.unkept(&cid, "the record of a press sent", kept);
    }
    r
}

async fn press_sent(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    n: u64,
    act: &PressAsk,
    here: Option<&str>,
) -> Result<Done, Refusal> {
    let Some(press_kind) = act.kind else {
        if act.gone {
            return Err(refusal(StatusCode::CONFLICT, decide::presses::REFINE_GONE));
        }
        return Err(refusal(StatusCode::BAD_REQUEST, NOT_A_PRESS));
    };
    // A reply carries the person's words, and only them, and the adapter
    // writes its body; an answer goes by its word, read below (D26); any
    // other press goes as it came (owner's call 2).
    let choice = match press_kind {
        PressKind::Answer => act.choice.clone(),
        _ => None,
    };
    let press = match press_kind {
        PressKind::Reply => {
            let Some(text) = act.text.as_deref().and_then(decide::blueprint::reply_of) else {
                let why = format!(
                    "A reply to the planner is 1 to {} characters.",
                    decide::blueprint::REPLY_MAX
                );
                return Err(refusal(StatusCode::BAD_REQUEST, &why));
            };
            Some(Press::Reply { text })
        }
        PressKind::Answer => None,
        _ => Some(Press::AsCame {
            kind: press_kind,
            act: act.whole.clone(),
        }),
    };
    // Whether the ticket is frozen is read, not guessed from an old list:
    // a factory that cannot answer now answers DOWN, so the hold never
    // runs on a stale or empty cache. Only the presses a frozen ticket
    // refuses need the read.
    let frozen_press = decide::presses::frozen_refuses(press_kind);
    if frozen_press
        && let Err(d) = app
            .tickets_fresh(factory, &who.industry, decide::limits::TICKETS_FRESH_MS)
            .await
    {
        return Err(down_refusal(app, who, d));
    }
    if frozen_press {
        match app.ticket(factory, n) {
            Some(t) if t.frozen => {
                let why = format!(
                    "#{n} is frozen while {}. {}",
                    decide::state::frozen_while(&t.kind),
                    decide::frozen::NEVER_PULLED
                );
                return Err(refusal(StatusCode::CONFLICT, &why));
            }
            // A ticket the fresh list lacks, or one the factory could not
            // read, has no knowable frozen state: the hold fails closed
            // rather than pass on an unknown (#440).
            Some(t) if t.unread => return Err(frozen_state_unread(n)),
            None => return Err(frozen_state_missing(n)),
            Some(_) => {}
        }
    }
    let press = match press {
        Some(p) => p,
        None => answer_press(app, who, factory, n, choice.as_deref()).await?,
    };
    let answering = matches!(press, Press::Answer(_));
    let task = {
        let app = Arc::clone(app);
        let (session, factory) = (who.industry.clone(), factory.to_owned());
        tokio::spawn(async move {
            let on = On {
                session: &session,
                factory: &factory,
            };
            app.industry.press(on, n, &press).await
        })
    };
    // The answer to a press is the ticket's view after it; one that cannot
    // be read is no answer.
    let answer = task
        .await
        .map_err(|_| refusal(StatusCode::BAD_GATEWAY, DOWN))?
        .map_err(|f| match f {
            f if answering => answer_refused(app, who, factory, n, f),
            f => press_refused(app, who, f),
        })?;
    let said = match (press_kind, choice.as_deref()) {
        (PressKind::Answer, Some(c)) => format!("@{} answered {c} on #{n}", who.owner.login()),
        (PressKind::Reply, _) => format!("@{} replied to the planner on #{n}", who.owner.login()),
        _ => format!(
            "@{} pressed {} on #{n}",
            who.owner.login(),
            decide::presses::press_words(press_kind)
        ),
    };
    // The press waits for the factory's next look: said once, quietly (D16).
    let waits = answer
        .read
        .waiting()
        .filter(|w| !w.stale && decide::presses::same_press(w, press_kind, choice.as_deref()))
        .map(|_| decide::presses::pending_said(press_kind, choice.as_deref()));
    let data = LineData {
        pressed: Some(Pressed {
            n,
            kind: press_kind.word().to_owned(),
            choice,
            at: app.now(),
        }),
        ..LineData::default()
    };
    pressed(app, who, factory, n, (&said, data, waits), here);
    let view = with_stage(app, factory, n, &answer.read.state, answer.doc);
    Ok(Done { said, view })
}

/// What an answer's label is refused with when the question does not
/// offer it now.
const NOT_OFFERED: &str = "That answer is not one the question offers now.";
/// What an answer industry would not take as a press is refused with.
const NOT_SENT: &str = "That answer could not be sent.";
/// What the two text routes refuse with when the text cannot be changed
/// now, where the factory gave no words of its own.
const TEXT_NOT_NOW: &str = "The ticket's text cannot be changed now.";
/// What an answer says when the factory did not say in time whether it
/// has it, or the connection was lost after it went out (D26).
const MAY_BE_SENT: &str = "The factory did not say in time whether it has the answer. The ticket shows it on its next look.";

/// The answer labelled `label` on ticket `n`, as the page and the helper's
/// offers show it, sent as the word the question offers for that label,
/// read now (D26). A label the question does not offer now is refused.
async fn answer_press(
    app: &App,
    who: &Who,
    factory: &str,
    n: u64,
    label: Option<&str>,
) -> Result<Press, Refusal> {
    let on = On {
        session: &who.industry,
        factory,
    };
    let view = match app.industry.ticket(on, n).await.and_then(Ticket::read) {
        Ok(v) => v.read,
        Err(Fail::Down(d)) => return Err(down_refusal(app, who, d)),
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            return Err(refusal(
                StatusCode::NOT_FOUND,
                decide::text::NO_SUCH_OPEN_TICKET,
            ));
        }
        Err(_) => return Err(refusal(StatusCode::BAD_GATEWAY, DOWN)),
    };
    let choice = label.and_then(|l| view.question.as_ref()?.choice_of(l));
    let Some(choice) = choice else {
        return Err(refusal(StatusCode::CONFLICT, NOT_OFFERED));
    };
    Ok(Press::Answer(AnswerAsk {
        choice,
        by: who.owner.login().to_owned(),
    }))
}

/// Industry's no to an answer. A 400 is Obeya's to say. When the factory
/// did not say in time, or the connection was lost after the answer went
/// out, it may be recorded: no note and no waiting line, the ticket's pages
/// read it again, and nothing says to try again.
fn answer_refused(app: &App, who: &Who, factory: &str, n: u64, f: Fail) -> Refusal {
    match f {
        Fail::Down(Down::Unheard) => may_be_sent(app, factory, n),
        Fail::Refused(r) if r.why == Why::Late => may_be_sent(app, factory, n),
        Fail::Refused(r) if r.why == Why::Invalid => refusal(StatusCode::CONFLICT, NOT_SENT),
        f => press_refused(app, who, f),
    }
}

fn may_be_sent(app: &App, factory: &str, n: u64) -> Refusal {
    ticket_changed(app, factory, n);
    refusal(StatusCode::GATEWAY_TIMEOUT, MAY_BE_SENT)
}

/// Tells the factory's pages that ticket `n` may have changed.
fn ticket_changed(app: &App, factory: &str, n: u64) {
    app.hub.to_factory(factory, News::TicketChanged { n });
}

/// A person's close of ticket `n` (D15), from the page's own dialog only,
/// which asked first: never from a helper's line. It goes out held to
/// industry's shape, as the person. Industry's sentence, in Obeya's words,
/// and the ticket's view after it.
pub(in super::super) async fn close(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    n: u64,
    act: &CloseAsk,
) -> Result<Done, Response<Out>> {
    let ask = decide::closing::close_request(n, &act.asked())
        .map_err(|why| error(StatusCode::BAD_REQUEST, &why))?;
    let words = decide::closing::close_words(ask.reason.word(), ask.of);
    let task = {
        let app = Arc::clone(app);
        let (session, factory) = (who.industry.clone(), factory.to_owned());
        tokio::spawn(async move {
            let on = On {
                session: &session,
                factory: &factory,
            };
            app.industry.close(on, n, &ask).await
        })
    };
    let closed = task
        .await
        .map_err(|_| error(StatusCode::BAD_GATEWAY, DOWN))?
        .map_err(|f| press_refused(app, who, f).response)?;
    pressed(
        app,
        who,
        factory,
        n,
        (
            &format!("@{} closed #{n} as {words}", who.owner.login()),
            LineData::default(),
            None,
        ),
        None,
    );
    let said = obeya_core::plain::sentence(&decide::closing::close_said(&closed.said));
    let view = with_stage(app, factory, n, &closed.view.read.state, closed.view.doc);
    Ok(Done { said, view })
}

/// Industry's no to a press or a close, in its words where it gave them.
fn press_refused(app: &App, who: &Who, f: Fail) -> Refusal {
    match f {
        Fail::Down(d) => down_refusal(app, who, d),
        Fail::Refused(r) => match r.why {
            Why::Invalid | Why::Forbidden | Why::Conflict => {
                let why = r.sentence_or("That press is not allowed now.");
                refusal(StatusCode::CONFLICT, &why)
            }
            Why::Missing => refusal(StatusCode::NOT_FOUND, decide::text::NO_SUCH_OPEN_TICKET),
            _ => refusal(StatusCode::BAD_GATEWAY, DOWN),
        },
        Fail::Unreadable => refusal(StatusCode::BAD_GATEWAY, DOWN),
    }
}

/// The frozen gate's no when the fresh list does not hold the ticket: its
/// frozen state cannot be read, so nothing a frozen ticket refuses runs
/// (#440).
fn frozen_state_missing(n: u64) -> Refusal {
    let why = format!(
        "#{n} is not in the factory's list of open tickets, so Obeya cannot tell whether it is frozen."
    );
    refusal(StatusCode::CONFLICT, &why)
}

/// The frozen gate's no when the factory could not read the ticket on its
/// list: its state shown is last known, not current, so the gate fails
/// closed (#440).
fn frozen_state_unread(n: u64) -> Refusal {
    let why = format!(
        "#{n}'s state could not be read just now, so Obeya cannot tell whether it is frozen."
    );
    refusal(StatusCode::CONFLICT, &why)
}

/// What follows a press industry took: the note `said`, with its `data`,
/// in the person's chat about the ticket and in `here`, and the quiet line
/// of a press that waits for the factory after it (D16); the factory's
/// pages told, and the tickets read again.
fn pressed(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    n: u64,
    (said, data, waits): (&str, LineData, Option<String>),
    here: Option<&str>,
) {
    app.note_press(factory, n);
    let about = ticket_chat(app, &who.owner, factory, n);
    let mut chats: Vec<String> = about.into_iter().collect();
    if let Some(h) = here
        && !chats.iter().any(|c| c == h)
    {
        chats.push(h.to_owned());
    }
    for c in chats {
        let kept = app.append(&who.owner, factory, &c, Speaker::Note, said, data.clone());
        app.unkept(&c, "the note of a press", kept);
        if let Some(w) = &waits {
            note(app, &who.owner, factory, &c, w);
        }
    }
    ticket_changed(app, factory, n);
    let refresh = {
        let app = Arc::clone(app);
        let (session, factory) = (who.industry.clone(), factory.to_owned());
        async move {
            let _ = app.refresh(&factory, &session).await;
        }
    };
    app.spawn(refresh);
}

/// A point agreed in chat `cid` added to ticket `n`'s text, as the person,
/// through industry's own route, in a task of its own so a closed page
/// cannot cut it short. Refused while the ticket or its epic is frozen
/// (A13). The note it leaves names no words of the point: those are on
/// the ticket now, and in the line that offered it.
async fn add_text(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    n: u64,
    point: &str,
    cid: &str,
) -> Result<(), Response<Out>> {
    let Some(point) = decide::text::point_of(point) else {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "A point is one or two sentences.",
        ));
    };
    // Whether the ticket is frozen is read, not guessed from an old list:
    // a factory that cannot answer now answers DOWN, so the hold never
    // runs on a stale or empty cache.
    if let Err(d) = app
        .tickets_fresh(factory, &who.industry, decide::limits::TICKETS_FRESH_MS)
        .await
    {
        return Err(app.down(who, d));
    }
    // A ticket the fresh list lacks, or one the factory could not read,
    // has no knowable frozen state: the gate fails closed rather than
    // let the text through on an unknown (#440).
    let Some(t) = app.ticket(factory, n) else {
        return Err(frozen_state_missing(n).response);
    };
    if t.frozen {
        return Err(error(
            StatusCode::CONFLICT,
            &decide::text::text_frozen(n, &t.kind),
        ));
    }
    if t.unread {
        return Err(frozen_state_unread(n).response);
    }
    // The planner does not read the text again during its session (D16).
    if decide::state::blueprint_open(&t.kind) {
        return Err(error(StatusCode::CONFLICT, &decide::text::session_text(n)));
    }
    let task = {
        let app = Arc::clone(app);
        let (session, factory) = (who.industry.clone(), factory.to_owned());
        tokio::spawn(async move {
            let on = On {
                session: &session,
                factory: &factory,
            };
            app.industry.add_point(on, n, &point).await
        })
    };
    let added = task
        .await
        .map_err(|_| error(StatusCode::BAD_GATEWAY, DOWN))?;
    match added {
        Ok(_) => {}
        // A size refusal reads as out of reach here, as it always has;
        // the rest of industry's no goes to the one answer.
        Err(Fail::Refused(r)) if r.why == Why::TooLarge => {
            return Err(error(StatusCode::BAD_GATEWAY, DOWN));
        }
        Err(f) => return Err(app.failed(who, f, TEXT_NOT_NOW)),
    }
    let said = format!("@{} added a point to #{n}'s text", who.owner.login());
    let mut chats = vec![cid.to_owned()];
    if let Some(c) = ticket_chat(app, &who.owner, factory, n)
        && c != cid
    {
        chats.push(c);
    }
    for c in chats {
        note(app, &who.owner, factory, &c, &said);
    }
    app.hub.to_factory(factory, News::TicketChanged { n });
    Ok(())
}

/// The change shown in `line` made to its ticket's title and text, as the
/// person, through industry's own route, in a task of its own. The words
/// are the line's as kept, never the page's. Refused while the ticket or
/// its epic is frozen, and when the text changed since it was proposed.
/// The note it leaves names no words of the change.
async fn change_text(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    cid: &str,
    line: &Line,
) -> Result<(), Response<Out>> {
    let Some(e) = &line.data.edit else {
        return Err(error(StatusCode::CONFLICT, CLOSED));
    };
    let (n, title, body, base) = (e.n, &e.title, &e.body, &e.base);
    if e.state != EditState::Open {
        return Err(error(StatusCode::CONFLICT, CLOSED));
    }
    let mark = |state: EditState| {
        let mut l = line.clone();
        if let Some(e) = l.data.edit.as_mut() {
            e.state = state;
        }
        app.update_line(&who.owner, factory, cid, &l);
    };
    // Whether the ticket is frozen is read, not guessed from an old list:
    // a factory that cannot answer now answers DOWN, so the hold never
    // runs on a stale or empty cache.
    if let Err(d) = app
        .tickets_fresh(factory, &who.industry, decide::limits::TICKETS_FRESH_MS)
        .await
    {
        return Err(app.down(who, d));
    }
    // A ticket the fresh list lacks, or one the factory could not read,
    // has no knowable frozen state: the gate fails closed rather than
    // let the text through on an unknown (#440).
    let Some(t) = app.ticket(factory, n) else {
        return Err(frozen_state_missing(n).response);
    };
    if t.frozen {
        return Err(error(
            StatusCode::CONFLICT,
            &decide::text::text_frozen(n, &t.kind),
        ));
    }
    if t.unread {
        return Err(frozen_state_unread(n).response);
    }
    // The planner does not read the text again during its session (D16).
    if decide::state::blueprint_open(&t.kind) {
        return Err(error(StatusCode::CONFLICT, &decide::text::session_text(n)));
    }
    let on = On {
        session: &who.industry,
        factory,
    };
    let view = match app.industry.ticket(on, n).await.and_then(Ticket::read) {
        Ok(a) => a.read,
        Err(Fail::Down(d)) => return Err(app.down(who, d)),
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            return Err(error(
                StatusCode::NOT_FOUND,
                decide::text::NO_SUCH_OPEN_TICKET,
            ));
        }
        Err(Fail::Refused(_) | Fail::Unreadable) => {
            return Err(error(StatusCode::BAD_GATEWAY, DOWN));
        }
    };
    if !view.walk.may_change {
        return Err(error(StatusCode::FORBIDDEN, &decide::text::not_yours(n)));
    }
    if decide::text::text_base(&view.title, &view.text) != *base {
        mark(EditState::Stale);
        return Err(error(StatusCode::CONFLICT, &decide::text::text_stale(n)));
    }
    let task = {
        let app = Arc::clone(app);
        let (session, factory) = (who.industry.clone(), factory.to_owned());
        let ask = ChangeAsk {
            title: title.clone(),
            body: body.clone(),
        };
        tokio::spawn(async move {
            let on = On {
                session: &session,
                factory: &factory,
            };
            app.industry.change(on, n, &ask).await
        })
    };
    let changed = task
        .await
        .map_err(|_| error(StatusCode::BAD_GATEWAY, DOWN))?;
    match changed {
        Ok(_) => {}
        Err(Fail::Refused(r)) if r.why == Why::Forbidden => {
            return Err(error(StatusCode::FORBIDDEN, &decide::text::not_yours(n)));
        }
        // A size refusal reads as out of reach here, as it always has;
        // the rest of industry's no goes to the one answer.
        Err(Fail::Refused(r)) if r.why == Why::TooLarge => {
            return Err(error(StatusCode::BAD_GATEWAY, DOWN));
        }
        Err(f) => return Err(app.failed(who, f, TEXT_NOT_NOW)),
    }
    mark(EditState::Made);
    let said = format!("@{} changed #{n}'s text", who.owner.login());
    let mut chats = vec![cid.to_owned()];
    if let Some(c) = ticket_chat(app, &who.owner, factory, n)
        && c != cid
    {
        chats.push(c);
    }
    for c in chats {
        note(app, &who.owner, factory, &c, &said);
    }
    app.hub.to_factory(factory, News::TicketChanged { n });
    Ok(())
}

/// The chat about ticket `n`, if the person has one. One that cannot be read,
/// or a store that cannot be opened, is logged and read as none: the note it
/// would get is not the answer.
fn ticket_chat(app: &App, owner: &Owner, factory: &str, n: u64) -> Option<String> {
    let about = app.stores.chat_about(owner, factory, n);
    match about {
        Ok(c) => c.map(|c| c.cid),
        Err(e) => {
            eprintln!("tehas-obeya: a chat about #{n}: {e}");
            None
        }
    }
}

/// What a press on a choice says when the choice is not open.
pub(in super::super) const CLOSED: &str = "That choice is no longer open.";

/// The choice `choice` in line `seq` is one the line offers and may be
/// pressed, whether or not it is chosen yet: that is the claim's to say.
pub(in super::super) fn choosable(
    app: &App,
    owner: &Owner,
    cid: &str,
    seq: u64,
    choice: &str,
) -> Result<(), Response<Out>> {
    let gone = || error(StatusCode::CONFLICT, CLOSED);
    let line = app
        .stores
        .line(owner, cid, seq)
        .map_err(|_| store_failed())?
        .ok_or_else(gone)?;
    let it = line
        .data
        .choices
        .and_then(|c| c.items.into_iter().find(|i| i.id == choice))
        .ok_or_else(gone)?;
    // Said before the choice is taken, so the line's others stay open.
    if it.action.gone() {
        return Err(error(StatusCode::CONFLICT, decide::presses::REFINE_GONE));
    }
    if !it.enabled {
        let why = it.why.as_deref().unwrap_or("That choice is not open now.");
        return Err(error(StatusCode::CONFLICT, why));
    }
    Ok(())
}

/// The most characters of a refusal's reason that a chat keeps.
const WHY_KEPT: usize = 300;

/// Says in the chat that a press was refused, as the line shows it chosen
/// from then on. Only a refusal that is certain is said: what a factory that
/// does not answer did with a press is not known. It does not say that
/// nothing was done: the same press may have been sent before.
fn press_not_taken(
    app: &App,
    owner: &Owner,
    factory: &str,
    cid: &str,
    r: Refusal,
) -> Response<Out> {
    let certain = [
        StatusCode::BAD_REQUEST,
        StatusCode::NOT_FOUND,
        StatusCode::CONFLICT,
    ];
    if certain.contains(&r.response.status())
        && let Some(why) = r.refused.sentence()
    {
        let why: String = why
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(WHY_KEPT)
            .collect();
        let said = format!("That press was refused. {why}");
        note(app, owner, factory, cid, &said);
    }
    r.response
}

/// What the person chose in `line`, claimed and marked chosen already,
/// done: a reply goes to the helper, a press is made, a move is asked of
/// industry. Where the page goes next, if anywhere.
pub(in super::super) async fn choose(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    cid: &str,
    line: Line,
    choice: &str,
) -> Result<Option<Go>, Response<Out>> {
    let owner = &who.owner;
    // Fail closed, as before: a person whose store cannot be opened is
    // refused here, whatever the choice would go on to ask.
    let Ok(..) = app.stores.own(owner) else {
        return Err(error(StatusCode::BAD_GATEWAY, DOWN));
    };
    let gone = || error(StatusCode::CONFLICT, CLOSED);
    let it = line
        .data
        .choices
        .as_ref()
        .and_then(|c| c.items.iter().find(|i| i.id == choice))
        .cloned()
        .ok_or_else(gone)?;
    let label = it.label;
    let action = it.action;
    if let Some(w) = app.fixture() {
        tokio::time::sleep(w.choice_time()).await;
    }
    app.send_line(owner, factory, cid, &line);
    let mut go = None;
    match action {
        Action::Press { n, act } => {
            press_recorded(app, who, factory, n, &PressAsk::from(&act), Some(cid))
                .await
                .map_err(|r| press_not_taken(app, owner, factory, cid, r))?;
        }
        Action::Text { n, point } => {
            add_text(app, who, factory, n, &point, cid).await?;
        }
        Action::Change { .. } => change_text(app, who, factory, cid, &line).await?,
        Action::Move { pin, to, n } => {
            // Another release, at its end: the place in it is the board's.
            // The stored offer's pin and slot go as they came, and a yes of
            // any shape is the move made (owner's call 5).
            let ask = MoveAsk {
                pin: AsCame::of(json!(pin)),
                to: Place::AsCame(AsCame::of(json!(to))),
                at: None,
                basis: None,
            };
            let on = On {
                session: &who.industry,
                factory,
            };
            match app.industry.move_unit(on, &ask).await {
                Ok(_) | Err(Fail::Unreadable) => {}
                Err(Fail::Down(d)) => return Err(app.down(who, d)),
                Err(Fail::Refused(r))
                    if matches!(
                        r.why,
                        Why::Conflict | Why::Forbidden | Why::Invalid | Why::Missing
                    ) =>
                {
                    let why = r.sentence_or("That move is not allowed now.");
                    let no = refusal(StatusCode::CONFLICT, &why);
                    return Err(press_not_taken(app, owner, factory, cid, no));
                }
                Err(Fail::Refused(_)) => return Err(error(StatusCode::BAD_GATEWAY, DOWN)),
            }
            let place = match Slot::of(&to) {
                Some(Slot::Backlog) => "the backlog".to_owned(),
                Some(Slot::Current) => "the current release, as a patch".to_owned(),
                Some(Slot::Next) | None => format!("the {to} release"),
            };
            note(
                app,
                owner,
                factory,
                cid,
                &format!("@{} moved #{n} to {place}", owner.login()),
            );
            app.hub.to_factory(factory, News::ReleasesChanged);
        }
        Action::Plan => {
            go = Some(Go::Plan {
                view: "milestones",
                plan: "auto",
            });
        }
        Action::Open { n } => go = Some(Go::Ticket { ticket: n }),
        Action::Continue { cid: other, seq } => {
            let other = other.as_str();
            let there = app
                .stores
                .chat(owner, factory, other)
                .map_err(|_| store_failed())?;
            let here = app
                .stores
                .chat(owner, factory, cid)
                .map_err(|_| store_failed())?;
            let (Some(there), Some(here)) = (there, here) else {
                return Err(gone());
            };
            let moved = match seq {
                Some(s) => app.stores.line(owner, cid, s).map_err(|_| store_failed())?,
                None => None,
            }
            .map(|l| l.text)
            .unwrap_or_default();
            note(
                app,
                owner,
                factory,
                cid,
                &format!("Continued in {} #{}", there.helper, there.cid),
            );
            note(
                app,
                owner,
                factory,
                other,
                &format!("Continued here from {} #{}", here.helper, here.cid),
            );
            if !moved.is_empty() {
                app.append(
                    owner,
                    factory,
                    other,
                    Speaker::Person,
                    &moved,
                    LineData::default(),
                )
                .map_err(|_| store_failed())?;
            }
            let app2 = Arc::clone(app);
            let (l, f, c) = (owner.clone(), factory.to_owned(), other.to_owned());
            let delay = app.delay();
            app.work(owner, factory, other, async move {
                tokio::time::sleep(delay).await;
                turn::run(app2, l, f, c, Mode::Message).await
            });
            go = Some(Go::Chat {
                cid: other.to_owned(),
            });
        }
        // Keep it here, or try a failed turn again: the helper answers the
        // chat as it stands.
        Action::Keep | Action::Again => {
            let app2 = Arc::clone(app);
            let (l, f, c) = (owner.clone(), factory.to_owned(), cid.to_owned());
            let delay = app.delay();
            app.work(owner, factory, cid, async move {
                tokio::time::sleep(delay).await;
                turn::run(app2, l, f, c, Mode::Message).await
            });
        }
        Action::Sendto { cid: other, seq } => {
            let other = other.as_str();
            let Some(there) = app
                .stores
                .chat(owner, factory, other)
                .map_err(|_| store_failed())?
            else {
                return Err(gone());
            };
            let here = app
                .stores
                .chat(owner, factory, cid)
                .map_err(|_| store_failed())?;
            let text = app
                .stores
                .line(owner, cid, seq)
                .map_err(|_| store_failed())?
                .map(|l| l.text)
                .unwrap_or_default();
            let from = here
                .map(|h| format!("{} #{}", h.helper, h.cid))
                .unwrap_or_default();
            note(
                app,
                owner,
                factory,
                other,
                &format!("@{} sent a message here from {from}", owner.login()),
            );
            if !text.is_empty() {
                app.append(
                    owner,
                    factory,
                    other,
                    Speaker::Person,
                    &text,
                    LineData::default(),
                )
                .map_err(|_| store_failed())?;
            }
            let mark = app.stores.set_unread(owner, other, Some("a message"));
            app.unkept(other, "the unread mark of a message sent", mark);
            app.send_chat(owner, factory, other);
            let n = there.ticket;
            note(
                app,
                owner,
                factory,
                cid,
                &format!("Sent to the #{} chat", n.unwrap_or(0)),
            );
        }
        Action::Share { name } => {
            let name = name.as_str();
            let Some(_turn) = app.command_presses.turn(owner).await else {
                return Err(store_failed());
            };
            let own = app
                .stores
                .commands(owner, factory)
                .map_err(|_| store_failed())?;
            if let Some(mut c) = own.into_iter().find(|c| c.name == name) {
                // Said to be shared only once it is: the team's copy
                // first, then the person's own mark of it.
                app.stores
                    .share_command(factory, name, owner, Some(&c.text), app.now())
                    .map_err(|_| store_failed())?;
                c.shared = true;
                app.stores
                    .save_command(owner, factory, &c, app.now())
                    .map_err(|_| store_failed())?;
                note(
                    app,
                    owner,
                    factory,
                    cid,
                    &format!("@{} shared /{name}", owner.login()),
                );
            }
        }
        Action::Reply => {
            // A choice a shaped turn offered is its words: shaped too (D14).
            let said = LineData {
                shaped: line.data.shaped.clone(),
                ..LineData::default()
            };
            app.append(owner, factory, cid, Speaker::Person, &label, said)
                .map_err(|_| store_failed())?;
            let app2 = Arc::clone(app);
            let (l, f, c) = (owner.clone(), factory.to_owned(), cid.to_owned());
            let delay = app.delay();
            app.work(owner, factory, cid, async move {
                tokio::time::sleep(delay).await;
                turn::run(app2, l, f, c, Mode::Message).await
            });
        }
    }
    app.send_needs(owner, factory);
    Ok(go)
}
