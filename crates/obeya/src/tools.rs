//! The helper's tools (spec section 8). No tool takes a factory or a login:
//! they are the turn's own. Every read result carries `"untrusted": true`,
//! and every failure is a result in plain words, never an error. The tools
//! read; the only things they write are the chat's own draft card, the
//! buttons a person may press and the mark on a line kept for later. They
//! cannot press, move, file, comment or change a ticket's text, and a reply
//! to the planner they offer carries only the person's own words.

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::Value;

use crate::web::App;
use obeya_core::answers::{EntryKind, Verbatim};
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
/// What the helper is told of the releases when they cannot be read, and
/// of each ticket's release then, never that it is in none (OB-108).
const PLACES_UNREAD: &str = "the releases cannot be read just now";
const PLACE_UNREAD: &str = "cannot be read";
/// Where every read result says it came from.
const SOURCE: &str = "obeya";
/// What the helper does instead of a point or a change while a blueprint
/// session is open (D16).
const ANSWER_THE_PLANNER: &str = "when the person asked to answer the planner, offer their own words with propose_press, kind reply";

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

/// What a tool answers the model, written as JSON for it. A read says
/// where it came from and that it is untrusted, after its own fields; a
/// problem is an `error` in plain words, never a failure of the turn.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub(crate) struct Outcome(What);

impl Outcome {
    /// Why the tool did nothing, in plain words.
    pub(crate) fn refused(why: &str) -> Outcome {
        Outcome(What::refused(why))
    }
}

/// The answers the tools give, each written as its fields.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum What {
    Refused(Refused),
    Proposed {
        proposed: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        enabled: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        say: Option<&'static str>,
    },
    Offered {
        offered: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    Kept {
        kept: bool,
        say: String,
    },
    Drafted {
        drafted: bool,
        #[serde(rename = "as")]
        shape: String,
    },
    Listed(Read<Listed>),
    Ticket(Box<Read<TicketRead>>),
    Tickets(Read<Tickets>),
    Found(Read<Found>),
    Chat(Read<ChatRead>),
    Progress(Box<ProgressRead>),
}

impl What {
    fn refused(why: impl Into<String>) -> What {
        What::Refused(Refused {
            error: why.into(),
            say: None,
            next: None,
        })
    }

    /// Why the tool did nothing, and what the helper does instead.
    fn refused_next(why: impl Into<String>, next: &'static str) -> What {
        What::Refused(Refused {
            error: why.into(),
            say: None,
            next: Some(next),
        })
    }

    fn proposed() -> What {
        What::Proposed {
            proposed: true,
            enabled: None,
            say: None,
        }
    }

    fn proposed_saying(say: &'static str) -> What {
        What::Proposed {
            proposed: true,
            enabled: None,
            say: Some(say),
        }
    }

    fn offered(title: Option<String>) -> What {
        What::Offered {
            offered: true,
            title,
        }
    }
}

/// A tool that did nothing: why, and what to say or do instead.
#[derive(Debug, Serialize)]
struct Refused {
    error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    say: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<&'static str>,
}

/// What a tool read, marked as Obeya's and untrusted.
#[derive(Debug, Serialize)]
struct Read<T> {
    #[serde(flatten)]
    what: T,
    source: &'static str,
    untrusted: bool,
}

fn read<T>(what: T) -> Read<T> {
    Read {
        what,
        source: SOURCE,
        untrusted: true,
    }
}

/// A ticket as the list has it, when its view cannot be asked for.
#[derive(Debug, Serialize)]
struct Listed {
    ticket: Row,
    note: &'static str,
}

#[derive(Debug, Serialize)]
struct Tickets {
    tickets: Vec<Row>,
    /// The tickets industry could not read, absent when none (OB-66), so
    /// the helper never takes the list as whole.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    left_out: Vec<obeya_core::answers::LeftOut>,
    /// Said when the releases cannot be read, absent when they were
    /// (OB-108), so no ticket is taken as in no release.
    #[serde(skip_serializing_if = "Option::is_none")]
    releases: Option<&'static str>,
}

/// One of the factory's open tickets, as the list has it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    number: u64,
    title: String,
    stage: Option<Stage>,
    says: String,
    release: Option<String>,
    urgent: bool,
    frozen: bool,
    epic: Option<u64>,
    is_epic: bool,
    parts: Vec<u64>,
    /// A stage Obeya does not know, named by its word as it came (D28).
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
}

impl Row {
    /// The row of `t`, its release said unread when the releases were.
    fn of(t: &Ticket, places_unread: bool) -> Row {
        Row {
            number: t.n,
            title: t.title.clone(),
            stage: t.stage,
            says: t.says.clone(),
            release: if places_unread {
                Some(PLACE_UNREAD.to_owned())
            } else {
                t.release.clone()
            },
            urgent: t.urgent,
            frozen: t.frozen,
            epic: t.epic,
            is_epic: t.is_epic,
            parts: t.parts.clone(),
            state: t
                .stage
                .is_none()
                .then(|| decide::state::stage_name(&t.kind).into_owned()),
        }
    }
}

#[derive(Debug, Serialize)]
struct TicketRead {
    ticket: Viewed,
}

/// A ticket as its view shows it: its title, what its state says and its
/// kind, the text and the last comments as the view read them. The presses,
/// the millwright and what it waits on go to the model as they came, from
/// `Verbatim` (a pass-through floor item in docs/architecture.md, R4).
#[derive(Debug, Serialize)]
struct Viewed {
    number: u64,
    title: String,
    says: String,
    kind: String,
    stage: Option<Stage>,
    text: String,
    comments: Vec<Comment>,
    actions: Value,
    question: Option<Asked>,
    millwright: Value,
    waits: Value,
    pending: Option<Pending>,
    blueprint: Option<Blueprint>,
}

/// One of a ticket's last comments.
#[derive(Debug, Serialize)]
struct Comment {
    who: Option<String>,
    text: String,
}

#[derive(Debug, Serialize)]
struct Found {
    found: Vec<FoundLine>,
}

/// A line of the person's own chats that a search found.
#[derive(Debug, Serialize)]
struct FoundLine {
    cid: String,
    line: u64,
    snippet: String,
    related: bool,
}

/// One of the person's own chats, with its last lines.
#[derive(Debug, Serialize)]
struct ChatRead {
    cid: String,
    title: Option<String>,
    helper: String,
    lines: Vec<ChatLine>,
}

#[derive(Debug, Serialize)]
struct ChatLine {
    who: Speaker,
    text: String,
}

/// Where the work on a ticket stands, with the estimate (D6). What its
/// state says is industry's, as it came.
#[derive(Debug, Serialize)]
struct ProgressRead {
    number: u64,
    says: Value,
    progress: decide::frozen::Progress,
    cannot: &'static str,
    estimate: decide::frozen::Estimate,
    source: &'static str,
    untrusted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    started_by: Option<&'static str>,
    say: String,
}

/// Runs one tool call. Never fails: a problem is the result.
pub(crate) async fn run(ctx: &Ctx<'_>, left: &mut Left, name: &Name, args: &Args) -> Outcome {
    Outcome(answer(ctx, left, name, args).await)
}

async fn answer(ctx: &Ctx<'_>, left: &mut Left, name: &Name, args: &Args) -> What {
    let kind = match this_chat(ctx) {
        Ok(c) => c.map_or(ChatKind::Wizard, |c| c.kind),
        Err(Unread) => return What::refused(CHATS_UNREAD),
    };
    let tool = match *name {
        Name::Tool(t) if !fits(kind, t) => {
            return What::refused("that tool is not for this chat");
        }
        Name::Tool(t) => t,
        Name::Unknown(_) => return What::refused("there is no such tool"),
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
                return What::refused("three proposals are enough for one answer");
            }
            left.offers.push(Offer {
                label: "Open the releases with a plan".to_owned(),
                action: Action::Plan,
                enabled: true,
                why: None,
            });
            What::proposed()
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
                return What::refused("give one to three choices of at most 60 characters each");
            }
            left.choices = Some(list);
            What::offered(None)
        }
        Tool::PointToChat => {
            let cid = args.text("cid").unwrap_or("");
            match own_chat(ctx, cid) {
                Err(Unread) => What::refused(CHATS_UNREAD),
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
                    What::offered(Some(title))
                }
                _ => What::refused(NOT_SHARED),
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

async fn read_ticket(ctx: &Ctx<'_>, args: &Args) -> What {
    let Some(n) = number(args) else {
        return What::refused("give a ticket number");
    };
    let Some(session) = &ctx.session else {
        let cache = ctx.app.tickets_read_of(ctx.factory);
        return match cache.ticket(n) {
            Some(t) => What::Listed(read(Listed {
                ticket: Row::of(t, cache.places_unread),
                note: "only the list's facts could be read",
            })),
            None => What::refused("that ticket could not be read"),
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
            let log = &a.read.logbook;
            let comments: Vec<Comment> = log[log.len().saturating_sub(5)..]
                .iter()
                .map(|e| Comment {
                    who: e.who.clone(),
                    text: e.text.clone(),
                })
                .collect();
            let q = obeya_core::answers::read::<obeya_core::answers::Question>(&v["question"]);
            let state = &a.read.state;
            What::Ticket(Box::new(read(TicketRead {
                ticket: Viewed {
                    number: n,
                    title: a.read.title.clone(),
                    // In Obeya's words (`plain_view`), which the view holds
                    // as text, as `a.read` does.
                    says: v["state"]["says"]
                        .as_str()
                        .map_or_else(|| state.says.clone(), str::to_owned),
                    kind: state.kind.clone(),
                    stage: decide::state::stage(&state.kind),
                    text: a.read.text.clone(),
                    comments,
                    actions: v["actions"].clone(),
                    question: q.as_ref().map(Asked::of),
                    millwright: v["millwright"].clone(),
                    waits: v["waits"].clone(),
                    pending: pending(&a.doc),
                    blueprint: blueprint(&a.doc),
                },
            })))
        }
        Err(Fail::Down(_)) => What::refused("the factory's records cannot be reached just now"),
        Err(_) => What::refused("that ticket could not be read"),
    }
}

fn list_tickets(ctx: &Ctx<'_>, args: &Args) -> What {
    let words = args.text("words").unwrap_or("").to_lowercase();
    let stage = args.text("stage").and_then(Stage::parse);
    let release = args.text("release");
    let cache = ctx.app.tickets_read_of(ctx.factory);
    let unread = cache.places_unread;
    // No ticket's release is known, so none is found in one.
    if unread && release.is_some() {
        return What::refused(PLACES_UNREAD);
    }
    let list: Vec<Row> = cache
        .list
        .iter()
        .filter(|t| words.is_empty() || t.title.to_lowercase().contains(&words))
        .filter(|t| stage.is_none() || t.stage == stage)
        .filter(|t| release.is_none() || t.release.as_deref() == release)
        .take(LIST_MAX)
        .map(|t| Row::of(t, unread))
        .collect();
    What::Tickets(read(Tickets {
        tickets: list,
        left_out: cache.left_out,
        releases: unread.then_some(PLACES_UNREAD),
    }))
}

fn search_memory(ctx: &Ctx<'_>, args: &Args) -> What {
    let words = args.text("words").unwrap_or("");
    if words.trim().is_empty() {
        return What::refused("give some words");
    }
    let Some(hits) = ctx.app.search_messages(ctx.login, ctx.factory, words, 10) else {
        return What::refused("the person's chats cannot be searched just now");
    };
    let list: Vec<FoundLine> = hits
        .iter()
        .map(|h| FoundLine {
            cid: h.cid.clone(),
            line: h.seq,
            snippet: h.snippet.clone(),
            related: h.related,
        })
        .collect();
    What::Found(read(Found { found: list }))
}

fn read_chat(ctx: &Ctx<'_>, args: &Args) -> What {
    let cid = args.text("cid").unwrap_or("");
    let p = match person(ctx) {
        Ok(p) => p,
        Err(Unread) => return What::refused(CHATS_UNREAD),
    };
    let c = match p.chat(ctx.factory, cid) {
        Ok(Some(c)) => c,
        Ok(None) => return What::refused(NOT_SHARED),
        Err(_) => return What::refused(CHATS_UNREAD),
    };
    let Ok(lines) = p.lines(&c.cid) else {
        return What::refused(CHATS_UNREAD);
    };
    let from = lines.len().saturating_sub(CHAT_LINES);
    let list: Vec<ChatLine> = lines[from..]
        .iter()
        .map(|l| ChatLine {
            who: l.who.clone(),
            text: l.text.clone(),
        })
        .collect();
    What::Chat(read(ChatRead {
        cid: c.cid,
        title: c.title,
        helper: c.helper,
        lines: list,
    }))
}

/// The press the factory has not acted on yet, for the helper: what it is,
/// and what to say of it (D16). An answer is named by its label (D26).
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Pending {
    kind: String,
    choice: Option<String>,
    stale: bool,
    say: String,
    rule: &'static str,
}

/// The press that waits in a ticket's view, when the view reads as one and
/// a press waits.
pub fn pending(view: &Verbatim) -> Option<Pending> {
    let v = view.read::<obeya_core::answers::View>()?;
    let w = v.waiting()?;
    let say = if w.stale {
        decide::presses::stale_said(w.kind, w.label)
    } else {
        decide::presses::pending_said(w.kind, w.label)
    };
    Some(Pending {
        kind: w.kind.word().to_owned(),
        choice: w.label.map(str::to_owned),
        stale: w.stale,
        say,
        rule: if w.stale {
            "it may be offered again"
        } else {
            "never offer this press again while it waits"
        },
    })
}

/// The question a ticket waits on, for the helper: the labels of the
/// answers it offers, which an answer is offered by, and why none may be
/// sent now, if so (D26).
#[derive(Debug, Serialize)]
pub(crate) struct Asked {
    choices: Vec<String>,
    why: Option<String>,
}

impl Asked {
    pub(crate) fn of(q: &obeya_core::answers::Question) -> Asked {
        Asked {
            choices: q.offered().map(|(l, _)| l.to_owned()).collect(),
            why: q.why.clone(),
        }
    }
}

/// The blueprint a planning question offers to make the ticket's text, for
/// the helper: the factory's newest question on the ticket, which holds the
/// drafted blueprint, when it offers the answer that updates the issue.
/// The drafted text is industry's, as it came.
#[derive(Debug, Serialize)]
pub(crate) struct Blueprint {
    drafted: Option<Value>,
    about: String,
}

/// The blueprint a ticket's view offers, when it offers one.
pub(crate) fn blueprint(view: &Verbatim) -> Option<Blueprint> {
    let view = view.as_json();
    let q = obeya_core::answers::read::<obeya_core::answers::Question>(&view["question"]);
    let update = q
        .as_ref()
        .and_then(|q| q.label_of(&obeya_core::asks::Choice::Update.word()))?;
    let draft = view["logbook"].as_array().and_then(|l| {
        l.iter()
            .rev()
            .find(|e| e["kind"] == EntryKind::Question.word())
            .or_else(|| {
                l.iter()
                    .rev()
                    .find(|e| e["kind"] != EntryKind::Opened.word())
            })
    });
    Some(Blueprint {
        drafted: draft.map(|e| e["text"].clone()),
        about: format!(
            "The drafted blueprint is the factory's newest comment. The answer \"{update}\" makes it the ticket's text."
        ),
    })
}

/// What the person wrote in this chat, for a reply to the planner.
fn person_said(ctx: &Ctx<'_>) -> Result<Vec<String>, Unread> {
    Ok(these_lines(ctx)?
        .into_iter()
        .filter(|l| l.who == Speaker::Person)
        .map(|l| l.text)
        .collect())
}

async fn propose_press(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> What {
    if left.offers.len() >= PROPOSALS_MAX {
        return What::refused("three proposals are enough for one answer");
    }
    let Some(n) = number(args) else {
        return What::refused("give a ticket number");
    };
    let Some(kind) = args.text("kind").and_then(PressKind::of) else {
        return What::refused("that is not a press");
    };
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return What::refused("that ticket is not one of the factory's open tickets");
    };
    if t.frozen && decide::presses::frozen_refuses(kind) {
        return What::refused(
            "the ticket is frozen while it or its epic is being blueprinted or built, so it is not held",
        );
    }
    // D5: the person may move frozen work, but the helper does not offer to.
    if t.frozen && kind == PressKind::Top {
        return What::refused(
            "work in progress is never pulled from the production line, so it is not offered a move",
        );
    }
    // D14: a hold posts its reason in one press, with no label to say what
    // shaped it.
    if ctx.shaping.shaped() && kind == PressKind::Hold {
        return What::refused(decide::skills::shaped_refused(n, &ctx.shaping.labels));
    }
    let mut action = Act::of(kind.word());
    if kind == PressKind::Hold {
        let reason = args.text("reason").unwrap_or("").trim();
        if reason.is_empty() || reason.chars().count() > decide::limits::HOLD_REASON_CHARS {
            return What::refused("a hold needs a reason of one line");
        }
        action.reason = Some(reason.to_owned());
    }
    let choice = args.text("choice").map(str::trim).filter(|c| !c.is_empty());
    if kind == PressKind::Answer {
        let Some(c) = choice else {
            return What::refused("an answer needs one of the question's choices");
        };
        action.choice = Some(c.to_owned());
    }
    // A reply sends the person's own words to the planner, quoted from what
    // they wrote here, never the helper's.
    let words = args.text("words").and_then(decide::blueprint::reply_of);
    if kind == PressKind::Reply {
        let Some(w) = &words else {
            return What::refused("a reply to the planner needs the person's own words");
        };
        let said = match person_said(ctx) {
            Ok(said) => said,
            Err(Unread) => return What::refused(CHATS_UNREAD),
        };
        let said: Vec<&str> = said.iter().map(String::as_str).collect();
        if !decide::blueprint::own_words(w, &said) {
            return What::refused(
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
                    return What::refused("the factory's records cannot be reached just now");
                }
                Err(_) => return What::refused("that ticket could not be read"),
            }
        }
        None => None,
    };
    let view = got.as_ref().map(|t| t.doc.as_json());
    // A press as the view lists it among its actions, each read by its word
    // as a PressKind.
    let action_of = |k: PressKind| {
        view.and_then(|v| v["actions"].as_array()).and_then(|l| {
            l.iter()
                .find(|x| x["kind"].as_str().and_then(PressKind::of) == Some(k))
        })
    };
    if kind == PressKind::Reply && action_of(PressKind::Reply).is_none() {
        return What::refused("no question of the planner waits for a reply");
    }
    // A press the factory has not acted on yet is not offered again (D16).
    let read = got.as_ref().and_then(|t| t.view.as_ref());
    let waiting = read.and_then(|v| v.waiting());
    let answered = choice.filter(|_| kind == PressKind::Answer);
    if decide::presses::waits_already(waiting.as_ref(), kind, answered) {
        let what = decide::presses::pending_said(kind, answered);
        return What::Refused(Refused {
            error: format!("{} {what}", decide::presses::SENT_ALREADY),
            say: Some(what),
            next: Some("say it is sent and waits for the factory; offer nothing for it"),
        });
    }
    // An answer is one the question offers, by its label word for word,
    // read now, never the helper's own words (D26).
    if kind == PressKind::Answer {
        let asked = view.as_ref().and_then(|v| {
            obeya_core::answers::read::<obeya_core::answers::Question>(&v["question"])
        });
        if !asked.is_some_and(|q| choice.is_some_and(|c| q.choice_of(c).is_some())) {
            return What::refused("give one of the question's choices word for word");
        }
    }
    let (mut enabled, mut why) = (true, None);
    if let Some(rule) = action_of(kind) {
        enabled = rule["enabled"].as_bool().unwrap_or(false);
        why = rule["why"].as_str().map(obeya_core::plain::sentence);
    }
    left.offers.push(Offer {
        label: decide::presses::press_label(
            kind,
            match kind {
                PressKind::Hold => action.reason.as_deref(),
                PressKind::Reply => words.as_deref(),
                _ => choice,
            },
        ),
        action: Action::Press { n, act: action },
        enabled,
        why,
    });
    What::Proposed {
        proposed: true,
        enabled: Some(enabled),
        say: None,
    }
}

fn propose_move(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> What {
    if left.offers.len() >= PROPOSALS_MAX {
        return What::refused("three proposals are enough for one answer");
    }
    let Some(n) = number(args) else {
        return What::refused("give a ticket number");
    };
    let Some(to) = args.text("to").and_then(Slot::of) else {
        return What::refused("a release is current, next or backlog");
    };
    let cache = ctx.app.tickets_read_of(ctx.factory);
    let Some(t) = cache.ticket(n) else {
        return What::refused("that ticket is not one of the factory's open tickets");
    };
    if t.frozen {
        return What::refused("work in progress is never pulled from the production line");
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
    if decide::releases::needs_place(epic, to) && cache.places_unread {
        return What::refused(PLACES_UNREAD);
    }
    if let Some(why) =
        decide::releases::epic_refused(epic, t.release.as_deref().and_then(Slot::of), to)
    {
        return What::refused(why);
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
    What::proposed()
}

/// A point for the ticket's text, offered as a press. The chat's own
/// ticket only, or a part of the chat's epic, and never a frozen one.
fn propose_text(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> What {
    if left.offers.len() >= PROPOSALS_MAX {
        return What::refused("three proposals are enough for one answer");
    }
    if left.adds.is_some() {
        return What::refused("one point for the text is enough for one answer");
    }
    let Some(n) = number(args) else {
        return What::refused("give a ticket number");
    };
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return What::refused("that ticket is not one of the factory's open tickets");
    };
    match here(ctx, &t) {
        Ok(true) => {}
        Ok(false) => {
            return What::refused(
                "only this chat's ticket, or a ticket of its epic, takes a point from it",
            );
        }
        Err(Unread) => return What::refused(CHATS_UNREAD),
    }
    if t.frozen {
        return What::refused(decide::text::text_frozen(n, &t.kind));
    }
    // The planner reads the text only when its session begins (D16).
    if decide::state::blueprint_open(&t.kind) {
        return What::refused_next(decide::text::session_text(n), ANSWER_THE_PLANNER);
    }
    let Some(point) = args.text("point").and_then(decide::text::point_of) else {
        return What::refused(
            "give the point as one or two plain sentences of at most 500 characters",
        );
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
    What::proposed_saying(decide::text::ENDS_GO_AHEAD)
}

/// The ticket's whole text with a change, offered as a press and shown as
/// a change first. This chat's ticket, or a ticket of its epic, which the
/// person may change, and never a frozen one: its request is kept instead.
async fn propose_change(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> What {
    if left.offers.len() >= PROPOSALS_MAX {
        return What::refused("three proposals are enough for one answer");
    }
    if left.edit.is_some() {
        return What::refused("one change to the text is enough for one answer");
    }
    let Some(n) = number(args) else {
        return What::refused("give a ticket number");
    };
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return What::refused("that ticket is not one of the factory's open tickets");
    };
    match here(ctx, &t) {
        Ok(true) => {}
        Ok(false) => {
            return What::refused(
                "only this chat's ticket, or a ticket of its epic, is changed from it",
            );
        }
        Err(Unread) => return What::refused(CHATS_UNREAD),
    }
    if t.frozen {
        return What::refused_next(
            decide::text::text_frozen(n, &t.kind),
            "keep the request for when that work is done, with keep_for_later",
        );
    }
    if decide::state::blueprint_open(&t.kind) {
        return What::refused_next(decide::text::session_text(n), ANSWER_THE_PLANNER);
    }
    let Some(session) = &ctx.session else {
        return What::refused("the factory's records cannot be reached just now");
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
        Err(Fail::Down(_)) => {
            return What::refused("the factory's records cannot be reached just now");
        }
        Err(_) => return What::refused("that ticket could not be read"),
    };
    if !view.walk.may_change {
        return What::refused(decide::text::not_yours(n));
    }
    let edit = match decide::text::edit_of(
        &view.title,
        &view.text,
        args.text("title"),
        args.text("body").unwrap_or(""),
    ) {
        Ok(e) => e,
        Err(why) => return What::refused(why),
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
    What::proposed_saying(decide::text::CHANGE_ENDS_GO_AHEAD)
}

/// Where the work on a ticket being blueprinted or built stands, with the
/// estimate (D6): read from its view, and the factory's finished tickets.
async fn read_progress(ctx: &Ctx<'_>, args: &Args) -> What {
    let Some(n) = number(args) else {
        return What::refused("give a ticket number");
    };
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return What::refused("that ticket is not one of the factory's open tickets");
    };
    if !decide::state::own_frozen(&t.kind) {
        return What::refused("the ticket is not being blueprinted or built now");
    }
    let Some(session) = &ctx.session else {
        return What::refused("the factory's records cannot be reached just now");
    };
    let on = On {
        session,
        factory: ctx.factory,
    };
    // Any yes is read by key, whether or not it reads as a view.
    let got = match ctx.app.industry.ticket(on, n).await {
        Ok(t) => t,
        Err(Fail::Down(_)) => {
            return What::refused("the factory's records cannot be reached just now");
        }
        Err(_) => return What::refused("that ticket could not be read"),
    };
    let view = got.doc.as_json();
    let p = got.doc.progress();
    let past = ctx.app.past_durations(ctx.factory, session).await;
    // From when the step or turn began: shorter than the whole run, so the
    // estimate errs long.
    let elapsed = p.since.map(|s| ctx.app.now() / 1000 - s);
    let e = decide::frozen::estimate(&past, elapsed, p.step);
    let mut say = format!(
        "{} {}",
        decide::frozen::progress_said(n, &t.kind, &p),
        decide::frozen::estimate_said(&e)
    );
    // The person's own press started this turn: said as such, never put on
    // anyone else.
    let own = match own_turn(ctx, n, &t.kind, p.since, &got.doc.presses()) {
        Ok(own) => own,
        Err(Unread) => return What::refused(CHATS_UNREAD),
    };
    if own {
        say = format!("{} {say}", decide::blueprint::OWN_TURN);
    }
    What::Progress(Box::new(ProgressRead {
        number: n,
        says: view["state"]["says"].clone(),
        progress: p,
        cannot: decide::frozen::FROZEN_CANNOT,
        estimate: e,
        source: SOURCE,
        untrusted: true,
        started_by: own.then_some("the person's own press"),
        say,
    }))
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
    Ok(decide::blueprint::own_turn(
        kind,
        crate::web::newest_press(&lines, n),
        since,
        &decide::blueprint::others_pressed(presses, ctx.login),
    ))
}

/// Marks the person's last line in this ticket's chat to be answered when
/// the work on the ticket is done, while it is frozen.
fn keep_for_later(ctx: &Ctx<'_>) -> What {
    const ONLY: &str = "only while the work on this ticket goes on";
    let chat = match this_chat(ctx) {
        Ok(chat) => chat.filter(|c| c.kind == ChatKind::Ticket),
        Err(Unread) => return What::refused(CHATS_UNREAD),
    };
    let Some(chat) = chat else {
        return What::refused(ONLY);
    };
    let Some(t) = chat.ticket.and_then(|n| ctx.app.ticket(ctx.factory, n)) else {
        return What::refused(ONLY);
    };
    if !t.frozen {
        return What::refused(ONLY);
    }
    let lines = match these_lines(ctx) {
        Ok(lines) => lines,
        Err(Unread) => return What::refused(CHATS_UNREAD),
    };
    let Some(mut l) = lines.into_iter().rev().find(|l| l.who == Speaker::Person) else {
        return What::refused("there is nothing to keep");
    };
    if l.data.unread() {
        return What::refused("there is nothing to keep");
    }
    if l.data.queued != Some(Queued::Waiting) {
        l.data.queued = Some(Queued::Waiting);
        ctx.app.update_line(ctx.login, ctx.factory, ctx.cid, &l);
    }
    What::Kept {
        kept: true,
        say: decide::frozen::kept_said(t.n, &t.kind),
    }
}

fn draft_ticket(ctx: &Ctx<'_>, left: &mut Left, args: &Args) -> What {
    let kind = args.text("kind").unwrap_or("");
    if !matches!(kind, "idea" | "problem") {
        return What::refused("a draft is an idea or a problem");
    }
    let title = args.text("title").unwrap_or("").trim();
    let body = args.text("body").unwrap_or("").trim();
    if !decide::text::is_title(title) {
        return What::refused(decide::text::title_refused());
    }
    if body.chars().count() > decide::text::TEXT_CHARS {
        return What::refused("the body is too long");
    }
    let given = args.items("subs");
    let mut parts = Vec::new();
    for s in &given {
        let t = s.text("title").unwrap_or("").trim();
        let b = s.text("body").unwrap_or("").trim();
        if !decide::text::is_title(t) {
            return What::refused(format!(
                "give each sub-ticket a title of one line, at most {} characters",
                decide::text::TITLE_CHARS
            ));
        }
        if b.chars().count() > decide::text::TEXT_CHARS {
            return What::refused("a sub-ticket's body is too long");
        }
        parts.push((t, b));
    }
    let shape = match decide::filing::draft_shape(kind, &parts) {
        Ok(s) => s,
        Err(why) => return What::refused(why),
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
        decide::filing::Shape::One => What::Drafted {
            drafted: true,
            shape: "one ticket".to_owned(),
        },
        decide::filing::Shape::Epic(n) => What::Drafted {
            drafted: true,
            shape: format!("an epic of {n} tickets"),
        },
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
    use serde_json::json;

    #[test]
    fn each_tool_is_read_back_from_its_name() {
        for t in Tool::ALL {
            assert_eq!(Tool::parse(t.name()), Name::Tool(t));
        }
        let names: BTreeSet<&str> = Tool::ALL.iter().map(|t| t.name()).collect();
        assert_eq!(names.len(), Tool::ALL.len());
    }

    fn written(w: What) -> String {
        serde_json::to_string(&Outcome(w)).unwrap()
    }

    #[test]
    fn the_answers_are_written_as_the_model_read_them_before_they_were_typed() {
        assert_eq!(
            written(What::refused("no")),
            json!({"error": "no"}).to_string()
        );
        assert_eq!(
            written(What::Refused(Refused {
                error: "e".into(),
                say: Some("s".into()),
                next: Some("n"),
            })),
            json!({"error": "e", "say": "s", "next": "n"}).to_string()
        );
        assert_eq!(
            written(What::refused_next("e", "n")),
            json!({"error": "e", "next": "n"}).to_string()
        );
        assert_eq!(
            written(What::proposed()),
            json!({"proposed": true}).to_string()
        );
        assert_eq!(
            written(What::proposed_saying("s")),
            json!({"proposed": true, "say": "s"}).to_string()
        );
        assert_eq!(
            written(What::Proposed {
                proposed: true,
                enabled: Some(false),
                say: None,
            }),
            json!({"proposed": true, "enabled": false}).to_string()
        );
        assert_eq!(
            written(What::offered(None)),
            json!({"offered": true}).to_string()
        );
        assert_eq!(
            written(What::offered(Some("t".into()))),
            json!({"offered": true, "title": "t"}).to_string()
        );
        assert_eq!(
            written(What::Drafted {
                drafted: true,
                shape: "one ticket".into(),
            }),
            json!({"drafted": true, "as": "one ticket"}).to_string()
        );
        assert_eq!(
            written(What::Found(read(Found {
                found: vec![FoundLine {
                    cid: "c".into(),
                    line: 3,
                    snippet: "s".into(),
                    related: false,
                }],
            }))),
            json!({"found": [{"cid": "c", "line": 3, "snippet": "s", "related": false}],
                   "source": "obeya", "untrusted": true})
            .to_string()
        );
    }

    #[test]
    fn a_progress_read_is_marked_before_what_to_say() {
        let p = ProgressRead {
            number: 7,
            says: json!("Building"),
            progress: decide::frozen::Progress::default(),
            cannot: "c",
            estimate: decide::frozen::estimate(&[], None, None),
            source: "obeya",
            untrusted: true,
            started_by: Some("the person's own press"),
            say: "s".into(),
        };
        let mut was = json!({"number": 7, "says": "Building", "progress": p.progress,
                             "cannot": "c", "estimate": p.estimate});
        was["source"] = json!("obeya");
        was["untrusted"] = json!(true);
        was["started_by"] = json!("the person's own press");
        was["say"] = json!("s");
        assert_eq!(written(What::Progress(Box::new(p))), was.to_string());
    }

    #[test]
    fn a_name_obeya_does_not_know_is_kept_as_it_came() {
        for name in ["", "Read_Ticket", "read_ticket ", "file_ticket"] {
            assert_eq!(Tool::parse(name), Name::Unknown(name.to_owned()));
        }
    }
}
