//! The helper's tools (spec section 8). No tool takes a factory or a login:
//! they are the turn's own. Every read result carries `"untrusted": true`,
//! and every failure is a result in plain words, never an error. The tools
//! read; the only things they write are the chat's own draft card, the
//! buttons a person may press and the mark on a line kept for later. They
//! cannot press, move, file, comment or change a ticket's text, and a reply
//! to the planner they offer carries only the person's own words.

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{Value, json};

use crate::web::App;
use obeya_core::asks::PressKind;
use obeya_core::decide::blueprint::Pressed;
use obeya_core::decide::releases::Slot;
use obeya_core::decide::state::Stage;
use obeya_core::decide::{self, tickets::Ticket};
use obeya_core::outcomes::Fail;
use obeya_port::industry::On;
use obeya_port::model::{Args, Fields, Param, ToolSpec};
use obeya_store::{
    Act, Action, Adds, ChatKind, Draft, Edit, EditState, Pin, Queued, Shaped, Speaker, Sub,
};

/// The most proposals one turn makes.
const PROPOSALS_MAX: usize = 3;
const CHOICE_CHARS: usize = 60;
const LIST_MAX: usize = 40;
const CHAT_LINES: usize = 24;
pub(crate) const NOT_SHARED: &str = "Chats are one-to-one, so that chat is not shared here.";
/// A tool's answer when the person's own store cannot be read: never an
/// empty chat or "not here".
const CHATS_UNREAD: &str = "the person's chats cannot be read just now";

/// What a turn is about, and who it is for.
pub(crate) struct Ctx<'a> {
    pub app: &'a App,
    pub login: &'a str,
    pub factory: &'a str,
    pub cid: &'a str,
    /// The person's industry session, when one is live.
    pub session: Option<String>,
    /// The plugin skills in this turn's instructions (D14).
    pub shaping: &'a decide::skills::Shaping,
}

/// A button the helper offers; the person presses it, or not.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Offer {
    pub label: String,
    pub action: Action,
    pub enabled: bool,
    pub why: Option<String>,
}

/// What the tools left for the end of the turn.
#[derive(Default)]
pub(crate) struct Left {
    pub offers: Vec<Offer>,
    pub choices: Option<Vec<String>>,
    pub drafted: Option<Draft>,
    /// What "Add to the ticket" would add, shown above its button, with
    /// the plugins' labels in a shaped turn.
    pub adds: Option<Adds>,
    /// The change "Change the ticket" would make, shown as a change above
    /// its button, with the plugins' labels as for `adds`.
    pub edit: Option<Edit>,
}

/// The helper's tools, in the order they are offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Tool {
    ReadTicket,
    ListTickets,
    SearchMemory,
    ReadChat,
    ProposePress,
    ProposeMove,
    ProposeText,
    ProposeChange,
    ReadProgress,
    KeepForLater,
    ProposePlan,
    DraftTicket,
    OfferChoices,
    PointToChat,
}

/// A call's tool: one Obeya has, or a name it does not know, kept as the
/// model wrote it so the round can answer that there is no such tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Name {
    Tool(Tool),
    Unknown(String),
}

impl Tool {
    const ALL: [Tool; 14] = [
        Tool::ReadTicket,
        Tool::ListTickets,
        Tool::SearchMemory,
        Tool::ReadChat,
        Tool::ProposePress,
        Tool::ProposeMove,
        Tool::ProposeText,
        Tool::ProposeChange,
        Tool::ReadProgress,
        Tool::KeepForLater,
        Tool::ProposePlan,
        Tool::DraftTicket,
        Tool::OfferChoices,
        Tool::PointToChat,
    ];

    /// The name on the wire and in the prompts.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Tool::ReadTicket => "read_ticket",
            Tool::ListTickets => "list_tickets",
            Tool::SearchMemory => "search_memory",
            Tool::ReadChat => "read_chat",
            Tool::ProposePress => "propose_press",
            Tool::ProposeMove => "propose_move",
            Tool::ProposeText => "propose_text",
            Tool::ProposeChange => "propose_change",
            Tool::ReadProgress => "read_progress",
            Tool::KeepForLater => "keep_for_later",
            Tool::ProposePlan => "propose_plan",
            Tool::DraftTicket => "draft_ticket",
            Tool::OfferChoices => "offer_choices",
            Tool::PointToChat => "point_to_chat",
        }
    }

    pub(crate) fn parse(name: &str) -> Name {
        Tool::ALL
            .into_iter()
            .find(|t| t.name() == name)
            .map_or_else(|| Name::Unknown(name.to_owned()), Name::Tool)
    }
}

/// Every tool.
pub fn schemas() -> Vec<ToolSpec> {
    Tool::ALL.into_iter().map(spec).collect()
}

/// What a tool does and the fields it takes, as the model is told.
fn spec(tool: Tool) -> ToolSpec {
    let (about, fields, required): (
        &'static str,
        Vec<(&'static str, Param)>,
        &'static [&'static str],
    ) = match tool {
        Tool::ReadTicket => (
            "Read one ticket: its title, stage, whole text, last comments, the presses it allows with their reasons, and an open question from the millwright.",
            vec![("number", Param::Number)],
            &["number"],
        ),
        Tool::ListTickets => (
            "List the factory's open tickets, optionally those with some words in the title, at a stage, or in a release.",
            vec![
                ("words", Param::text()),
                ("stage", Param::one_of(&Stage::WORDS)),
                (
                    "release",
                    Param::Text {
                        one_of: Some(&Slot::WORDS),
                        about: Some(
                            "current: the latest release, which takes patches. next: the release the factory works toward. backlog: the rest.",
                        ),
                    },
                ),
            ],
            &[],
        ),
        Tool::SearchMemory => (
            "Search this person's own earlier chats, by words and by meaning.",
            vec![("words", Param::text())],
            &["words"],
        ),
        Tool::ReadChat => (
            "Read the lines of one of this person's own chats, by its id.",
            vec![("cid", Param::text())],
            &["cid"],
        ),
        Tool::ProposePress => (
            "Offer the person a press on a ticket as a button. Nothing happens unless they press it.",
            vec![
                ("number", Param::Number),
                ("kind", Param::one_of(&PressKind::WORDS)),
                (
                    "reason",
                    Param::about(
                        "Only for a hold: one plain sentence, shown on the button and posted on the ticket. Other presses carry no words.",
                    ),
                ),
                (
                    "choice",
                    Param::about(
                        "Only for an answer: one of the question's choices, word for word.",
                    ),
                ),
                (
                    "words",
                    Param::about(
                        "Only for a reply to the planner: the person's own words, quoted exactly as they wrote them in this chat. Never words of your own.",
                    ),
                ),
            ],
            &["number", "kind"],
        ),
        Tool::ProposeMove => (
            "Offer the person a button that moves a ticket, with its whole epic, to another release: current, the latest release, for a patch; next, the release the factory works toward; or the backlog.",
            vec![
                ("number", Param::Number),
                ("to", Param::one_of(&Slot::WORDS)),
            ],
            &["number", "to"],
        ),
        Tool::ProposeText => (
            "Offer the person a button that adds one point agreed in this chat to the ticket's text, as a bullet under \"Agreed in the chat\", so a later refine or build sees it. The point is shown to the person before they press. Nothing is written unless they press it.",
            vec![
                ("number", Param::Number),
                (
                    "point",
                    Param::about(
                        "One or two plain sentences, at most 500 characters, written as the person would write them in the ticket. Only what this person agreed in this chat; never another person's words.",
                    ),
                ),
            ],
            &["number", "point"],
        ),
        Tool::ProposeChange => (
            "Offer the person the ticket's whole text with what they asked changed and nothing else; it is shown as a change before they press \"Change the ticket\". Nothing is written unless they press it.",
            vec![
                ("number", Param::Number),
                (
                    "title",
                    Param::about("Only when they asked for a new title: one line."),
                ),
                (
                    "body",
                    Param::about(
                        "The ticket's whole text as it would be, at most 20,000 characters.",
                    ),
                ),
            ],
            &["number", "body"],
        ),
        Tool::ReadProgress => (
            "Read where the work on a ticket being blueprinted or built stands, and an estimate of how long it takes yet.",
            vec![("number", Param::Number)],
            &["number"],
        ),
        Tool::KeepForLater => (
            "Keep the person's last line in this ticket's chat for when the work on it is done, while it is frozen. It is answered then.",
            vec![],
            &[],
        ),
        Tool::ProposePlan => (
            "Offer the person a button that opens the releases with Auto release proposed.",
            vec![],
            &[],
        ),
        Tool::DraftTicket => (
            "Write or rewrite this chat's draft ticket, with its sub-tickets when it is an epic, all in one call. It is shown to the person, who files it themselves.",
            vec![
                ("kind", Param::one_of(&["idea", "problem"])),
                ("title", Param::text()),
                ("body", Param::text()),
                ("epic", Param::Number),
                (
                    "subs",
                    Param::Objects {
                        fields: Fields {
                            fields: vec![
                                ("title", Param::about("Short, the outcome of this part.")),
                                (
                                    "body",
                                    Param::about(
                                        "A What section and a Done when section, each a few plain lines.",
                                    ),
                                ),
                            ],
                            required: &["title", "body"],
                        },
                        max: Some(decide::filing::SUBS_MAX),
                        about: Some(
                            "For an idea of several separable parts: its tasks, two or more, in the order they are built. The draft is then an epic of them. Leave it out for one piece of work.",
                        ),
                        max_first: true,
                    },
                ),
            ],
            &["kind", "title", "body"],
        ),
        Tool::OfferChoices => (
            "Ask the person a question with one to three short choices.",
            vec![(
                "choices",
                Param::Texts {
                    min: Some(1),
                    max: Some(3),
                },
            )],
            &["choices"],
        ),
        Tool::PointToChat => (
            "Offer to continue in another of this person's own chats that fits better.",
            vec![("cid", Param::text())],
            &["cid"],
        ),
    };
    ToolSpec {
        name: tool.name(),
        about,
        takes: Fields { fields, required },
    }
}

/// The tools of a kind of chat: the wizard drafts and changes no ticket's
/// text; a ticket's or an epic's chat drafts no new ticket.
pub fn schemas_for(kind: ChatKind) -> Vec<ToolSpec> {
    Tool::ALL
        .into_iter()
        .filter(|t| fits(kind, *t))
        .map(spec)
        .collect()
}

fn fits(kind: ChatKind, tool: Tool) -> bool {
    if kind == ChatKind::Wizard {
        !matches!(
            tool,
            Tool::ProposeText | Tool::ProposeChange | Tool::KeepForLater | Tool::ReadProgress
        )
    } else {
        tool != Tool::DraftTicket
    }
}

/// Whether a tool leaves something for the person: an offer, the
/// choices, the draft or the mark on a kept line.
fn leaves(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::ProposePress
            | Tool::ProposeMove
            | Tool::ProposeText
            | Tool::ProposeChange
            | Tool::ProposePlan
            | Tool::DraftTicket
            | Tool::OfferChoices
            | Tool::KeepForLater
    )
}

/// The tools offered on a turn's last round: those that leave something
/// for the person.
pub fn last_schemas(kind: ChatKind) -> Vec<ToolSpec> {
    Tool::ALL
        .into_iter()
        .filter(|t| fits(kind, *t) && leaves(*t))
        .map(spec)
        .collect()
}

fn read(v: Value) -> Value {
    let mut v = v;
    v["source"] = json!("obeya");
    v["untrusted"] = json!(true);
    v
}

fn refused(why: &str) -> Value {
    json!({"error": why})
}

fn ticket_json(t: &Ticket) -> Value {
    let mut v = json!({"number": t.n, "title": t.title, "stage": t.stage, "says": t.says, "release": t.release,
           "urgent": t.urgent, "frozen": t.frozen, "epic": t.epic, "isEpic": t.is_epic, "parts": t.parts});
    // A stage Obeya does not know is named by its word, as it came (D28).
    if t.stage.is_none() {
        v["state"] = json!(decide::state::stage_name(&t.kind));
    }
    v
}

/// Runs one tool call. Never fails: a problem is the result.
pub(crate) async fn run(ctx: &Ctx<'_>, left: &mut Left, name: &Name, args: &Args) -> Value {
    let kind = match this_chat(ctx) {
        Ok(c) => c.map_or(ChatKind::Wizard, |c| c.kind),
        Err(Unread) => return refused(CHATS_UNREAD),
    };
    let tool = match *name {
        Name::Tool(t) if !fits(kind, t) => return refused("that tool is not for this chat"),
        Name::Tool(t) => t,
        Name::Unknown(_) => return refused("there is no such tool"),
    };
    match tool {
        Tool::ReadTicket => read_ticket(ctx, args).await,
        Tool::ListTickets => list_tickets(ctx, args),
        Tool::SearchMemory => search_memory(ctx, args),
        Tool::ReadChat => read_chat(ctx, args),
        Tool::ProposePress => propose_press(ctx, left, args).await,
        Tool::ProposeMove => propose_move(ctx, left, args),
        Tool::ProposeText => propose_text(ctx, left, args),
        Tool::ProposeChange => propose_change(ctx, left, args).await,
        Tool::ReadProgress => read_progress(ctx, args).await,
        Tool::KeepForLater => keep_for_later(ctx),
        Tool::ProposePlan => {
            if left.offers.len() >= PROPOSALS_MAX {
                return refused("three proposals are enough for one answer");
            }
            left.offers.push(Offer {
                label: "Open the releases with a plan".to_owned(),
                action: Action::Plan,
                enabled: true,
                why: None,
            });
            json!({"proposed": true})
        }
        Tool::DraftTicket => draft_ticket(ctx, left, args),
        Tool::OfferChoices => {
            let list: Vec<String> = args
                .texts("choices")
                .into_iter()
                .map(|c| c.trim().to_owned())
                .filter(|c| !c.is_empty())
                .collect();
            if list.is_empty()
                || list.len() > 3
                || list.iter().any(|c| c.chars().count() > CHOICE_CHARS)
            {
                return refused("give one to three choices of at most 60 characters each");
            }
            left.choices = Some(list);
            json!({"offered": true})
        }
        Tool::PointToChat => {
            let cid = args.text("cid").unwrap_or("");
            match own_chat(ctx, cid) {
                Err(Unread) => refused(CHATS_UNREAD),
                Ok(Some(title)) if cid != ctx.cid => {
                    left.offers.push(Offer {
                        label: "Continue there".to_owned(),
                        action: Action::Continue {
                            cid: cid.to_owned(),
                            seq: None,
                        },
                        enabled: true,
                        why: None,
                    });
                    left.offers.push(Offer {
                        label: "Keep it here".to_owned(),
                        action: Action::Keep,
                        enabled: true,
                        why: None,
                    });
                    json!({"offered": true, "title": title})
                }
                _ => refused(NOT_SHARED),
            }
        }
    }
}

/// The person's own store or one of its reads failed: the tool says the
/// chats cannot be read, never that they are empty.
struct Unread;

/// The person's own store, or that it cannot be read.
fn person(ctx: &Ctx<'_>) -> Result<std::sync::Arc<obeya_store::Person>, Unread> {
    ctx.app.stores.person(ctx.login).map_err(|_| Unread)
}

/// One of the person's chats, None when it is not theirs here, or the
/// answer that it cannot be read.
fn chat_of(ctx: &Ctx<'_>, cid: &str) -> Result<Option<obeya_store::Chat>, Unread> {
    person(ctx)?.chat(ctx.factory, cid).map_err(|_| Unread)
}

fn this_chat(ctx: &Ctx<'_>) -> Result<Option<obeya_store::Chat>, Unread> {
    chat_of(ctx, ctx.cid)
}

/// The lines of this chat, or the answer that they cannot be read.
fn these_lines(ctx: &Ctx<'_>) -> Result<Vec<obeya_store::Line>, Unread> {
    person(ctx)?.lines(ctx.cid).map_err(|_| Unread)
}

/// Whether ticket `t` is this chat's to change: its own ticket, or a ticket
/// of its epic.
fn here(ctx: &Ctx<'_>, t: &Ticket) -> Result<bool, Unread> {
    Ok(this_chat(ctx)?
        .and_then(|c| c.ticket)
        .is_some_and(|a| a == t.n || t.epic == Some(a)))
}

fn own_chat(ctx: &Ctx<'_>, cid: &str) -> Result<Option<String>, Unread> {
    Ok(chat_of(ctx, cid)?.map(|c| c.title.unwrap_or_else(|| "a new chat".to_owned())))
}

fn number(args: &Args) -> Option<u64> {
    args.number("number").filter(|n| *n > 0)
}

async fn read_ticket(ctx: &Ctx<'_>, args: &Args) -> Value {
    let Some(n) = number(args) else {
        return refused("give a ticket number");
    };
    let known = ctx.app.ticket(ctx.factory, n);
    let Some(session) = &ctx.session else {
        return match known {
            Some(t) => read(
                json!({"ticket": ticket_json(&t), "note": "only the list's facts could be read"}),
            ),
            None => refused("that ticket could not be read"),
        };
    };
    let on = On {
        session,
        factory: ctx.factory,
    };
    match ctx
        .app
        .industry
        .ticket(on, n)
        .await
        .and_then(obeya_core::answers::Ticket::read)
    {
        Ok(mut a) => {
            a.doc.plain_view();
            let v = a.doc.as_json();
            let comments: Vec<Value> = v["logbook"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .rev()
                        .take(5)
                        .rev()
                        .map(|e| json!({"who": e["who"], "text": e["text"]}))
                        .collect()
                })
                .unwrap_or_default();
            let q = obeya_core::answers::read::<obeya_core::answers::Question>(&v["question"]);
            read(json!({"ticket": {
                "number": n, "title": v["title"], "says": v["state"]["says"], "kind": v["state"]["kind"],
                "stage": decide::state::stage(v["state"]["kind"].as_str().unwrap_or("")),
                "text": v["text"], "comments": comments, "actions": v["actions"],
                "question": q.as_ref().map(Asked::of), "millwright": v["millwright"], "waits": v["waits"],
                "pending": pending_json(v), "blueprint": blueprint_json(v),
            }}))
        }
        Err(Fail::Down(_)) => refused("the factory's records cannot be reached just now"),
        Err(_) => refused("that ticket could not be read"),
    }
}

fn list_tickets(ctx: &Ctx<'_>, args: &Args) -> Value {
    let words = args.text("words").unwrap_or("").to_lowercase();
    let stage = args.text("stage").and_then(Stage::parse);
    let release = args.text("release");
    let list: Vec<Value> = ctx
        .app
        .tickets_of(ctx.factory)
        .iter()
        .filter(|t| words.is_empty() || t.title.to_lowercase().contains(&words))
        .filter(|t| stage.is_none() || t.stage == stage)
        .filter(|t| release.is_none() || t.release.as_deref() == release)
        .take(LIST_MAX)
        .map(ticket_json)
        .collect();
    read(json!({"tickets": list}))
}

fn search_memory(ctx: &Ctx<'_>, args: &Args) -> Value {
    let words = args.text("words").unwrap_or("");
    if words.trim().is_empty() {
        return refused("give some words");
    }
    let Some(hits) = ctx.app.search_messages(ctx.login, ctx.factory, words, 10) else {
        return refused("the person's chats cannot be searched just now");
    };
    let list: Vec<Value> = hits
        .iter()
        .map(|h| json!({"cid": h.cid, "line": h.seq, "snippet": h.snippet, "related": h.related}))
        .collect();
    read(json!({"found": list}))
}

fn read_chat(ctx: &Ctx<'_>, args: &Args) -> Value {
    let cid = args.text("cid").unwrap_or("");
    let p = match person(ctx) {
        Ok(p) => p,
        Err(Unread) => return refused(CHATS_UNREAD),
    };
    let c = match p.chat(ctx.factory, cid) {
        Ok(Some(c)) => c,
        Ok(None) => return refused(NOT_SHARED),
        Err(_) => return refused(CHATS_UNREAD),
    };
    let Ok(lines) = p.lines(&c.cid) else {
        return refused(CHATS_UNREAD);
    };
    let from = lines.len().saturating_sub(CHAT_LINES);
    let list: Vec<Value> = lines[from..]
        .iter()
        .map(|l| json!({"who": l.who, "text": l.text}))
        .collect();
    read(json!({"cid": c.cid, "title": c.title, "helper": c.helper, "lines": list}))
}

/// The press the factory has not acted on yet, for the helper: what it is,
/// and what to say of it (D16). An answer is named by its label (D26).
/// Null when none waits.
pub fn pending_json(view: &Value) -> Value {
    let Some(v) = obeya_core::answers::read::<obeya_core::answers::View>(view) else {
        return Value::Null;
    };
    let Some(w) = v.waiting() else {
        return Value::Null;
    };
    let say = if w.stale {
        decide::presses::stale_said(w.kind, w.label)
    } else {
        decide::presses::pending_said(w.kind, w.label)
    };
    json!({"kind": w.kind, "choice": w.label, "stale": w.stale, "say": say,
           "rule": if w.stale { "it may be offered again" } else { "never offer this press again while it waits" }})
}

/// The question a ticket waits on, for the helper: the labels of the
/// answers it offers, which an answer is offered by, and why none may be
/// sent now, if so (D26).
#[derive(Serialize)]
pub(crate) struct Asked<'a> {
    choices: Vec<&'a str>,
    why: Option<&'a str>,
}

impl<'a> Asked<'a> {
    pub(crate) fn of(q: &'a obeya_core::answers::Question) -> Asked<'a> {
        Asked {
            choices: q.offered().map(|(l, _)| l).collect(),
            why: q.why.as_deref(),
        }
    }
}

/// The blueprint a planning question offers to make the ticket's text, for
/// the helper: the factory's newest question on the ticket, which holds the
/// drafted blueprint, when it offers the answer that updates the issue.
/// Null otherwise.
pub(crate) fn blueprint_json(view: &Value) -> Value {
    let q = obeya_core::answers::read::<obeya_core::answers::Question>(&view["question"]);
    let Some(update) = q
        .as_ref()
        .and_then(|q| q.label_of(&obeya_core::asks::Choice::Update.word()))
    else {
        return Value::Null;
    };
    let draft = view["logbook"].as_array().and_then(|l| {
        l.iter()
            .rev()
            .find(|e| e["kind"] == json!("question"))
            .or_else(|| l.iter().rev().find(|e| e["kind"] != json!("opened")))
    });
    json!({"drafted": draft.map(|e| e["text"].clone()),
           "about": format!("The drafted blueprint is the factory's newest comment. The answer \"{update}\" makes it the ticket's text.")})
}

/// What the person wrote in this chat, for a reply to the planner.
fn person_said(ctx: &Ctx<'_>) -> Result<Vec<String>, Unread> {
    Ok(these_lines(ctx)?
        .into_iter()
        .filter(|l| l.who == Speaker::Person)
        .map(|l| l.text)
        .collect())
}

async fn propose_press(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> Value {
    if left.offers.len() >= PROPOSALS_MAX {
        return refused("three proposals are enough for one answer");
    }
    let Some(n) = number(args) else {
        return refused("give a ticket number");
    };
    let kind = args.text("kind").unwrap_or("");
    if PressKind::of(kind).is_none() {
        return refused("that is not a press");
    }
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return refused("that ticket is not one of the factory's open tickets");
    };
    if t.frozen && decide::presses::frozen_refuses(kind) {
        return refused(
            "the ticket is frozen while it or its epic is being blueprinted or built, so it is not held",
        );
    }
    // D5: the person may move frozen work, but the helper does not offer to.
    if t.frozen && kind == "top" {
        return refused(
            "work in progress is never pulled from the production line, so it is not offered a move",
        );
    }
    // D14: a hold posts its reason in one press, with no label to say what
    // shaped it.
    if ctx.shaping.shaped() && kind == "hold" {
        return refused(&decide::skills::shaped_refused(n, &ctx.shaping.labels));
    }
    let mut action = Act::of(kind);
    if kind == "hold" {
        let reason = args.text("reason").unwrap_or("").trim();
        if reason.is_empty() || reason.chars().count() > decide::limits::HOLD_REASON_CHARS {
            return refused("a hold needs a reason of one line");
        }
        action.reason = Some(reason.to_owned());
    }
    let choice = args.text("choice").map(str::trim).filter(|c| !c.is_empty());
    if kind == "answer" {
        let Some(c) = choice else {
            return refused("an answer needs one of the question's choices");
        };
        action.choice = Some(c.to_owned());
    }
    // A reply sends the person's own words to the planner, quoted from what
    // they wrote here, never the helper's.
    let words = args.text("words").and_then(decide::blueprint::reply_of);
    if kind == "reply" {
        let Some(w) = &words else {
            return refused("a reply to the planner needs the person's own words");
        };
        let said = match person_said(ctx) {
            Ok(said) => said,
            Err(Unread) => return refused(CHATS_UNREAD),
        };
        let said: Vec<&str> = said.iter().map(String::as_str).collect();
        if !decide::blueprint::own_words(w, &said) {
            return refused(
                "a reply to the planner carries only the person's own words, quoted as they wrote them in this chat",
            );
        }
        action.text = Some(w.clone());
    }
    // Checked against what the ticket allows now. A read that fails offers
    // nothing, never a press unchecked (hard rule 4).
    // Any yes is read by key, whether or not it reads as a view.
    let got = match &ctx.session {
        Some(session) => {
            let on = On {
                session,
                factory: ctx.factory,
            };
            match ctx.app.industry.ticket(on, n).await {
                Ok(t) => Some(t),
                Err(Fail::Down(_)) => {
                    return refused("the factory's records cannot be reached just now");
                }
                Err(_) => return refused("that ticket could not be read"),
            }
        }
        None => None,
    };
    let view = got.as_ref().map(|t| t.doc.as_json());
    if kind == "reply"
        && !view.as_ref().is_some_and(|v| {
            v["actions"]
                .as_array()
                .is_some_and(|l| l.iter().any(|x| x["kind"] == json!("reply")))
        })
    {
        return refused("no question of the planner waits for a reply");
    }
    // A press the factory has not acted on yet is not offered again (D16).
    let read = got.as_ref().and_then(|t| t.view.as_ref());
    let waiting = read.and_then(|v| v.waiting());
    if decide::presses::waits_already(waiting.as_ref(), kind, choice.filter(|_| kind == "answer")) {
        let what = decide::presses::pending_said(kind, choice.filter(|_| kind == "answer"));
        return json!({"error": format!("{} {what}", decide::presses::SENT_ALREADY),
                      "say": what, "next": "say it is sent and waits for the factory; offer nothing for it"});
    }
    // An answer is one the question offers, by its label word for word,
    // read now, never the helper's own words (D26).
    if kind == "answer" {
        let asked = view.as_ref().and_then(|v| {
            obeya_core::answers::read::<obeya_core::answers::Question>(&v["question"])
        });
        if !asked.is_some_and(|q| choice.is_some_and(|c| q.choice_of(c).is_some())) {
            return refused("give one of the question's choices word for word");
        }
    }
    let (mut enabled, mut why) = (true, None);
    if let Some(v) = &view
        && let Some(rule) = v["actions"]
            .as_array()
            .and_then(|l| l.iter().find(|x| x["kind"] == json!(kind)))
    {
        enabled = rule["enabled"].as_bool().unwrap_or(false);
        why = rule["why"].as_str().map(obeya_core::plain::sentence);
    }
    left.offers.push(Offer {
        label: decide::presses::press_label(
            kind,
            match kind {
                "hold" => action.reason.as_deref(),
                "reply" => words.as_deref(),
                _ => choice,
            },
        ),
        action: Action::Press { n, act: action },
        enabled,
        why,
    });
    json!({"proposed": true, "enabled": enabled})
}

fn propose_move(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> Value {
    if left.offers.len() >= PROPOSALS_MAX {
        return refused("three proposals are enough for one answer");
    }
    let Some(n) = number(args) else {
        return refused("give a ticket number");
    };
    let Some(to) = args.text("to").and_then(Slot::of) else {
        return refused("a release is current, next or backlog");
    };
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return refused("that ticket is not one of the factory's open tickets");
    };
    if t.frozen {
        return refused("work in progress is never pulled from the production line");
    }
    let pin = match (t.is_epic, t.epic) {
        (true, _) => Pin::Epic(n),
        (false, Some(e)) => Pin::Epic(e),
        (false, None) => Pin::Issue(n),
    };
    let epic = match pin {
        Pin::Epic(e) => Some(e),
        Pin::Issue(_) => None,
    };
    if let Some(why) =
        decide::releases::epic_refused(epic, t.release.as_deref().and_then(Slot::of), to)
    {
        return refused(&why);
    }
    let label = match to {
        Slot::Current => "Move it to the current release, as a patch",
        Slot::Next => "Move it to the next release",
        Slot::Backlog => "Move it to the backlog",
    };
    left.offers.push(Offer {
        label: label.to_owned(),
        action: Action::Move {
            pin,
            to: to.word().to_owned(),
            n,
        },
        enabled: true,
        why: None,
    });
    json!({"proposed": true})
}

/// A point for the ticket's text, offered as a press. The chat's own
/// ticket only, or a part of the chat's epic, and never a frozen one.
fn propose_text(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> Value {
    if left.offers.len() >= PROPOSALS_MAX {
        return refused("three proposals are enough for one answer");
    }
    if left.adds.is_some() {
        return refused("one point for the text is enough for one answer");
    }
    let Some(n) = number(args) else {
        return refused("give a ticket number");
    };
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return refused("that ticket is not one of the factory's open tickets");
    };
    match here(ctx, &t) {
        Ok(true) => {}
        Ok(false) => {
            return refused(
                "only this chat's ticket, or a ticket of its epic, takes a point from it",
            );
        }
        Err(Unread) => return refused(CHATS_UNREAD),
    }
    if t.frozen {
        return refused(&decide::text::text_frozen(n, &t.kind));
    }
    // The planner reads the text only when its session begins (D16).
    if decide::state::blueprint_open(&t.kind) {
        return json!({"error": decide::text::session_text(n),
                      "next": "when the person asked to answer the planner, offer their own words with propose_press, kind reply"});
    }
    let Some(point) = args.text("point").and_then(decide::text::point_of) else {
        return refused("give the point as one or two plain sentences of at most 500 characters");
    };
    left.offers.push(Offer {
        label: decide::text::ADD_TO_TICKET.to_owned(),
        action: Action::Text {
            n,
            point: point.clone(),
        },
        enabled: true,
        why: None,
    });
    left.adds = Some(Adds {
        n,
        point,
        shaped: ctx.shaping.shaped().then(|| ctx.shaping.labels.clone()),
    });
    json!({"proposed": true, "say": decide::text::ENDS_GO_AHEAD})
}

/// The ticket's whole text with a change, offered as a press and shown as
/// a change first. This chat's ticket, or a ticket of its epic, which the
/// person may change, and never a frozen one: its request is kept instead.
async fn propose_change(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> Value {
    if left.offers.len() >= PROPOSALS_MAX {
        return refused("three proposals are enough for one answer");
    }
    if left.edit.is_some() {
        return refused("one change to the text is enough for one answer");
    }
    let Some(n) = number(args) else {
        return refused("give a ticket number");
    };
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return refused("that ticket is not one of the factory's open tickets");
    };
    match here(ctx, &t) {
        Ok(true) => {}
        Ok(false) => {
            return refused("only this chat's ticket, or a ticket of its epic, is changed from it");
        }
        Err(Unread) => return refused(CHATS_UNREAD),
    }
    if t.frozen {
        return json!({"error": decide::text::text_frozen(n, &t.kind),
                      "next": "keep the request for when that work is done, with keep_for_later"});
    }
    if decide::state::blueprint_open(&t.kind) {
        return json!({"error": decide::text::session_text(n),
                      "next": "when the person asked to answer the planner, offer their own words with propose_press, kind reply"});
    }
    let Some(session) = &ctx.session else {
        return refused("the factory's records cannot be reached just now");
    };
    let on = On {
        session,
        factory: ctx.factory,
    };
    let view = match ctx
        .app
        .industry
        .ticket(on, n)
        .await
        .and_then(obeya_core::answers::Ticket::read)
    {
        Ok(a) => a.read,
        Err(Fail::Down(_)) => return refused("the factory's records cannot be reached just now"),
        Err(_) => return refused("that ticket could not be read"),
    };
    if !view.walk.may_change {
        return refused(&decide::text::not_yours(n));
    }
    let edit = match decide::text::edit_of(
        &view.title,
        &view.text,
        args.text("title"),
        args.text("body").unwrap_or(""),
    ) {
        Ok(e) => e,
        Err(why) => return refused(why),
    };
    left.offers.push(Offer {
        label: decide::text::CHANGE_TICKET.to_owned(),
        action: Action::Change { n },
        enabled: true,
        why: None,
    });
    left.edit = Some(Edit {
        n,
        base: decide::text::text_base(&view.title, &view.text),
        title_was: view.title,
        title: edit.title,
        was: view.text,
        body: edit.body,
        state: EditState::Open,
        shaped: ctx.shaping.shaped().then(|| ctx.shaping.labels.clone()),
    });
    json!({"proposed": true, "say": decide::text::CHANGE_ENDS_GO_AHEAD})
}

/// Where the work on a ticket being blueprinted or built stands, with the
/// estimate (D6): read from its view, and the factory's finished tickets.
async fn read_progress(ctx: &Ctx<'_>, args: &Args) -> Value {
    let Some(n) = number(args) else {
        return refused("give a ticket number");
    };
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return refused("that ticket is not one of the factory's open tickets");
    };
    if !decide::state::own_frozen(&t.kind) {
        return refused("the ticket is not being blueprinted or built now");
    }
    let Some(session) = &ctx.session else {
        return refused("the factory's records cannot be reached just now");
    };
    let on = On {
        session,
        factory: ctx.factory,
    };
    // Any yes is read by key, whether or not it reads as a view.
    let got = match ctx.app.industry.ticket(on, n).await {
        Ok(t) => t,
        Err(Fail::Down(_)) => return refused("the factory's records cannot be reached just now"),
        Err(_) => return refused("that ticket could not be read"),
    };
    let view = got.doc.as_json();
    let p = got.doc.progress();
    let past = ctx.app.past_durations(ctx.factory, session).await;
    // From when the step or turn began: shorter than the whole run, so the
    // estimate errs long.
    let elapsed = p.since.map(|s| ctx.app.now() / 1000 - s);
    let e = decide::frozen::estimate(&past, elapsed, p.step);
    let mut out = read(
        json!({"number": n, "says": view["state"]["says"], "progress": p,
                              "cannot": decide::frozen::FROZEN_CANNOT, "estimate": e}),
    );
    let mut say = format!(
        "{} {}",
        decide::frozen::progress_said(n, &t.kind, &p),
        decide::frozen::estimate_said(&e)
    );
    // The person's own press started this turn: said as such, never put on
    // anyone else.
    let own = match own_turn(ctx, n, &t.kind, p.since, &got.doc.presses()) {
        Ok(own) => own,
        Err(Unread) => return refused(CHATS_UNREAD),
    };
    if own {
        say = format!("{} {say}", decide::blueprint::OWN_TURN);
        out["started_by"] = json!("the person's own press");
    }
    out["say"] = json!(say);
    out
}

/// Whether the turn of the blueprint running on ticket `n` was started by
/// the person's own press, by the presses noted in this chat and everyone's
/// `presses` on the ticket.
fn own_turn(
    ctx: &Ctx<'_>,
    n: u64,
    kind: &str,
    since: Option<i64>,
    presses: &[Pressed],
) -> Result<bool, Unread> {
    let lines = these_lines(ctx)?;
    let newest = crate::web::newest_press(&lines, n);
    Ok(decide::blueprint::own_turn(
        kind,
        newest
            .as_ref()
            .map(|(k, c, at)| (k.as_str(), c.as_deref(), *at)),
        since,
        &decide::blueprint::others_pressed(presses, ctx.login),
    ))
}

/// Marks the person's last line in this ticket's chat to be answered when
/// the work on the ticket is done, while it is frozen.
fn keep_for_later(ctx: &Ctx<'_>) -> Value {
    const ONLY: &str = "only while the work on this ticket goes on";
    let chat = match this_chat(ctx) {
        Ok(chat) => chat.filter(|c| c.kind == ChatKind::Ticket),
        Err(Unread) => return refused(CHATS_UNREAD),
    };
    let Some(chat) = chat else {
        return refused(ONLY);
    };
    let Some(t) = chat.ticket.and_then(|n| ctx.app.ticket(ctx.factory, n)) else {
        return refused(ONLY);
    };
    if !t.frozen {
        return refused(ONLY);
    }
    let lines = match these_lines(ctx) {
        Ok(lines) => lines,
        Err(Unread) => return refused(CHATS_UNREAD),
    };
    let Some(mut l) = lines.into_iter().rev().find(|l| l.who == Speaker::Person) else {
        return refused("there is nothing to keep");
    };
    if l.data.unread() {
        return refused("there is nothing to keep");
    }
    if l.data.queued != Some(Queued::Waiting) {
        l.data.queued = Some(Queued::Waiting);
        ctx.app.update_line(ctx.login, ctx.factory, ctx.cid, &l);
    }
    json!({"kept": true, "say": decide::frozen::kept_said(t.n, &t.kind)})
}

fn draft_ticket(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> Value {
    let kind = args.text("kind").unwrap_or("");
    if !matches!(kind, "idea" | "problem") {
        return refused("a draft is an idea or a problem");
    }
    let title = args.text("title").unwrap_or("").trim();
    let body = args.text("body").unwrap_or("").trim();
    if title.is_empty() || title.chars().count() > 256 || title.contains('\n') {
        return refused("give a title of one line, at most 256 characters");
    }
    if body.chars().count() > 20_000 {
        return refused("the body is too long");
    }
    let given = args.items("subs");
    let mut parts = Vec::new();
    for s in &given {
        let t = s.text("title").unwrap_or("").trim();
        let b = s.text("body").unwrap_or("").trim();
        if t.is_empty() || t.chars().count() > 256 || t.contains('\n') {
            return refused("give each sub-ticket a title of one line, at most 256 characters");
        }
        if b.chars().count() > 20_000 {
            return refused("a sub-ticket's body is too long");
        }
        parts.push((t, b));
    }
    let shape = match decide::filing::draft_shape(kind, &parts) {
        Ok(s) => s,
        Err(why) => return refused(why),
    };
    let subs: Vec<Sub> = parts
        .iter()
        .map(|(t, b)| Sub {
            title: (*t).to_owned(),
            body: (*b).to_owned(),
            on: true,
        })
        .collect();
    let epic = args.number("epic").filter(|e| {
        ctx.app
            .ticket(ctx.factory, *e)
            .is_some_and(|t| t.is_epic || !t.parts.is_empty())
    });
    left.drafted = Some(Draft {
        kind: kind.to_owned(),
        title: title.to_owned(),
        body: body.to_owned(),
        epic,
        split: !subs.is_empty(),
        subs,
        filed: None,
        shaped: ctx.shaping.shaped().then(|| Shaped {
            skills: ctx.shaping.skills.clone(),
            labels: ctx.shaping.labels.clone(),
        }),
    });
    match shape {
        decide::filing::Shape::One => json!({"drafted": true, "as": "one ticket"}),
        decide::filing::Shape::Epic(n) => {
            json!({"drafted": true, "as": format!("an epic of {n} tickets")})
        }
    }
}

/// Tickets named in a text that the factory has, each once.
pub(crate) fn known_refs(app: &App, factory: &str, text: &str) -> Vec<u64> {
    let have: BTreeSet<u64> = app.tickets_of(factory).iter().map(|t| t.n).collect();
    decide::refs::ticket_refs(text)
        .into_iter()
        .filter(|n| have.contains(n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tool_is_read_back_from_its_name() {
        for t in Tool::ALL {
            assert_eq!(Tool::parse(t.name()), Name::Tool(t));
        }
        let names: BTreeSet<&str> = Tool::ALL.iter().map(|t| t.name()).collect();
        assert_eq!(names.len(), Tool::ALL.len());
    }

    #[test]
    fn a_name_obeya_does_not_know_is_kept_as_it_came() {
        for name in ["", "Read_Ticket", "read_ticket ", "file_ticket"] {
            assert_eq!(Tool::parse(name), Name::Unknown(name.to_owned()));
        }
    }
}
