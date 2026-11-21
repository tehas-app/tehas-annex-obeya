//! The helper's tools (spec section 8). No tool takes a factory or a login:
//! they are the turn's own. Every read result carries `"untrusted": true`,
//! and every failure is a result in plain words, never an error. The tools
//! read; the only things they write are the chat's own draft card and the
//! buttons a person may press. They cannot press, move, file, comment or
//! change a ticket's text.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::decide::{self, Stage, Ticket};
use crate::web::App;

/// The most proposals one turn makes.
pub const PROPOSALS_MAX: usize = 3;
const CHOICE_CHARS: usize = 60;
const LIST_MAX: usize = 40;
const CHAT_LINES: usize = 24;
pub const NOT_SHARED: &str = "Chats are one-to-one, so that chat is not shared here.";

/// What a turn is about, and who it is for.
pub struct Ctx<'a> {
    pub app: &'a App,
    pub login: &'a str,
    pub factory: &'a str,
    pub cid: &'a str,
    /// The person's industry session, when one is live.
    pub session: Option<String>,
}

/// A button the helper offers; the person presses it, or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub label: String,
    pub action: Value,
    pub enabled: bool,
    pub why: Option<String>,
}

/// What the tools left for the end of the turn.
#[derive(Default)]
pub struct Left {
    pub offers: Vec<Offer>,
    pub choices: Option<Vec<String>>,
    pub drafted: Option<Value>,
    /// What "Add to the ticket" would add, shown above its button:
    /// `{"n", "point"}`.
    pub adds: Option<Value>,
}

fn function(name: &str, about: &str, params: Value) -> Value {
    json!({"type": "function", "function": {"name": name, "description": about, "parameters": params}})
}

fn object(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

/// Every tool.
pub fn schemas() -> Vec<Value> {
    vec![
        function(
            "read_ticket",
            "Read one ticket: its title, stage, whole text, last comments, the presses it allows with their reasons, and an open question from the millwright.",
            object(json!({"number": {"type": "integer"}}), &["number"]),
        ),
        function(
            "list_tickets",
            "List the factory's open tickets, optionally those with some words in the title, at a stage, or in a release.",
            object(
                json!({"words": {"type": "string"},
                       "stage": {"type": "string", "enum": ["queue", "plan", "build", "review", "stop", "ship"]},
                       "release": {"type": "string", "enum": ["current", "next", "backlog"], "description": "current: the latest release, which takes patches. next: the release the factory works toward. backlog: the rest."}}),
                &[],
            ),
        ),
        function(
            "search_memory",
            "Search this person's own earlier chats, by words and by meaning.",
            object(json!({"words": {"type": "string"}}), &["words"]),
        ),
        function(
            "read_chat",
            "Read the lines of one of this person's own chats, by its id.",
            object(json!({"cid": {"type": "string"}}), &["cid"]),
        ),
        function(
            "propose_press",
            "Offer the person a press on a ticket as a button. Nothing happens unless they press it.",
            object(
                json!({"number": {"type": "integer"},
                       "kind": {"type": "string", "enum": decide::PRESS_KINDS},
                       "reason": {"type": "string", "description": "Only for a hold: one plain sentence, shown on the button and posted on the ticket. Other presses carry no words."},
                       "choice": {"type": "string", "description": "Only for an answer: one of the question's choices, word for word."}}),
                &["number", "kind"],
            ),
        ),
        function(
            "propose_move",
            "Offer the person a button that moves a ticket, with its whole epic, to another release: current, the latest release, for a patch; next, the release the factory works toward; or the backlog.",
            object(
                json!({"number": {"type": "integer"},
                       "to": {"type": "string", "enum": ["current", "next", "backlog"]}}),
                &["number", "to"],
            ),
        ),
        function(
            "propose_text",
            "Offer the person a button that adds one point agreed in this chat to the ticket's text, as a bullet under \"Agreed in the chat\", so a later refine or build sees it. The point is shown to the person before they press. Nothing is written unless they press it.",
            object(
                json!({"number": {"type": "integer"},
                       "point": {"type": "string", "description": "One or two plain sentences, at most 500 characters, written as the person would write them in the ticket. Only what this person agreed in this chat; never another person's words."}}),
                &["number", "point"],
            ),
        ),
        function(
            "propose_plan",
            "Offer the person a button that opens the releases with Auto release proposed.",
            object(json!({}), &[]),
        ),
        draft_schema(),
        choices_schema(),
        function(
            "point_to_chat",
            "Offer to continue in another of this person's own chats that fits better.",
            object(json!({"cid": {"type": "string"}}), &["cid"]),
        ),
    ]
}

fn draft_schema() -> Value {
    function(
        "draft_ticket",
        "Write or rewrite this chat's draft ticket, with its sub-tickets when it is an epic, all in one call. It is shown to the person, who files it themselves.",
        object(
            json!({"kind": {"type": "string", "enum": ["idea", "problem"]},
                   "title": {"type": "string"},
                   "body": {"type": "string"},
                   "epic": {"type": "integer"},
                   "subs": {"type": "array", "maxItems": decide::SUBS_MAX, "description": "For an idea of several separable parts: its tasks, two or more, in the order they are built. The draft is then an epic of them. Leave it out for one piece of work.",
                       "items": object(
                       json!({"title": {"type": "string", "description": "Short, the outcome of this part."},
                              "body": {"type": "string", "description": "A What section and a Done when section, each a few plain lines."}}), &["title", "body"])}}),
            &["kind", "title", "body"],
        ),
    )
}

fn choices_schema() -> Value {
    function(
        "offer_choices",
        "Ask the person a question with one to three short choices.",
        object(
            json!({"choices": {"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 3}}),
            &["choices"],
        ),
    )
}

/// The tools offered on a turn's last round: those that leave something
/// for the person.
pub fn last_schemas() -> Vec<Value> {
    schemas()
        .into_iter()
        .filter(|s| {
            let name = s["function"]["name"].as_str().unwrap_or("");
            name.starts_with("propose_") || name == "draft_ticket" || name == "offer_choices"
        })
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
    json!({"number": t.n, "title": t.title, "stage": t.stage, "says": t.says, "release": t.release,
           "urgent": t.urgent, "frozen": t.frozen, "epic": t.epic, "isEpic": t.is_epic, "parts": t.parts})
}

/// Runs one tool call. Never fails: a problem is the result.
pub async fn run(ctx: &Ctx<'_>, left: &mut Left, name: &str, args: &Value) -> Value {
    match name {
        "read_ticket" => read_ticket(ctx, args).await,
        "list_tickets" => list_tickets(ctx, args),
        "search_memory" => search_memory(ctx, args),
        "read_chat" => read_chat(ctx, args),
        "propose_press" => propose_press(ctx, left, args).await,
        "propose_move" => propose_move(ctx, left, args),
        "propose_text" => propose_text(ctx, left, args),
        "propose_plan" => {
            if left.offers.len() >= PROPOSALS_MAX {
                return refused("three proposals are enough for one answer");
            }
            left.offers.push(Offer {
                label: "Open the releases with a plan".to_owned(),
                action: json!({"kind": "plan"}),
                enabled: true,
                why: None,
            });
            json!({"proposed": true})
        }
        "draft_ticket" => draft_ticket(ctx, left, args),
        "offer_choices" => {
            let list: Vec<String> = args["choices"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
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
        "point_to_chat" => {
            let cid = args["cid"].as_str().unwrap_or("");
            match own_chat(ctx, cid) {
                Some(title) if cid != ctx.cid => {
                    left.offers.push(Offer {
                        label: "Continue there".to_owned(),
                        action: json!({"kind": "continue", "cid": cid}),
                        enabled: true,
                        why: None,
                    });
                    left.offers.push(Offer {
                        label: "Keep it here".to_owned(),
                        action: json!({"kind": "keep"}),
                        enabled: true,
                        why: None,
                    });
                    json!({"offered": true, "title": title})
                }
                _ => refused(NOT_SHARED),
            }
        }
        _ => refused("there is no such tool"),
    }
}

fn own_chat(ctx: &Ctx<'_>, cid: &str) -> Option<String> {
    let p = ctx.app.stores.person(ctx.login).ok()?;
    let c = p.chat(ctx.factory, cid).ok()??;
    Some(c.title.unwrap_or_else(|| "a new chat".to_owned()))
}

fn number(args: &Value) -> Option<u64> {
    args["number"].as_u64().filter(|n| *n > 0)
}

async fn read_ticket(ctx: &Ctx<'_>, args: &Value) -> Value {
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
    match crate::industry::get(
        &*ctx.app.industry,
        session,
        ctx.factory,
        &format!("ticket/{n}"),
    )
    .await
    {
        Ok(a) if a.ok() && crate::answers::read::<crate::answers::View>(&a.body).is_some() => {
            let mut v = a.body;
            crate::plain::view(&mut v);
            let v = &v;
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
            read(json!({"ticket": {
                "number": n, "title": v["title"], "says": v["state"]["says"], "kind": v["state"]["kind"],
                "stage": decide::stage(v["state"]["kind"].as_str().unwrap_or("")),
                "text": v["text"], "comments": comments, "actions": v["actions"],
                "question": v["question"], "millwright": v["millwright"], "waits": v["waits"],
            }}))
        }
        Ok(_) => refused("that ticket could not be read"),
        Err(_) => refused("the factory's records cannot be reached just now"),
    }
}

fn list_tickets(ctx: &Ctx<'_>, args: &Value) -> Value {
    let words = args["words"].as_str().unwrap_or("").to_lowercase();
    let stage = args["stage"].as_str().and_then(Stage::parse);
    let release = args["release"].as_str();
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

fn search_memory(ctx: &Ctx<'_>, args: &Value) -> Value {
    let words = args["words"].as_str().unwrap_or("");
    if words.trim().is_empty() {
        return refused("give some words");
    }
    let hits = ctx.app.search_messages(ctx.login, ctx.factory, words, 10);
    let list: Vec<Value> = hits
        .iter()
        .map(|h| json!({"cid": h.cid, "line": h.seq, "snippet": h.snippet, "related": h.related}))
        .collect();
    read(json!({"found": list}))
}

fn read_chat(ctx: &Ctx<'_>, args: &Value) -> Value {
    let cid = args["cid"].as_str().unwrap_or("");
    let Ok(p) = ctx.app.stores.person(ctx.login) else {
        return refused(NOT_SHARED);
    };
    let Ok(Some(c)) = p.chat(ctx.factory, cid) else {
        return refused(NOT_SHARED);
    };
    let lines = p.lines(&c.cid).unwrap_or_default();
    let from = lines.len().saturating_sub(CHAT_LINES);
    let list: Vec<Value> = lines[from..]
        .iter()
        .map(|l| json!({"who": l.who, "text": l.text}))
        .collect();
    read(json!({"cid": c.cid, "title": c.title, "helper": c.helper, "lines": list}))
}

async fn propose_press(ctx: &Ctx<'_>, left: &mut Left, args: &Value) -> Value {
    if left.offers.len() >= PROPOSALS_MAX {
        return refused("three proposals are enough for one answer");
    }
    let Some(n) = number(args) else {
        return refused("give a ticket number");
    };
    let kind = args["kind"].as_str().unwrap_or("");
    if !decide::PRESS_KINDS.contains(&kind) {
        return refused("that is not a press");
    }
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return refused("that ticket is not one of the factory's open tickets");
    };
    if t.frozen && decide::frozen_refuses(kind) {
        return refused(
            "the ticket is frozen while it or its epic is being planned or built, so it is not held",
        );
    }
    let mut action = json!({"kind": kind});
    if kind == "hold" {
        let reason = args["reason"].as_str().unwrap_or("").trim();
        if reason.is_empty() || reason.chars().count() > 300 {
            return refused("a hold needs a reason of one line");
        }
        action["reason"] = json!(reason);
    }
    let choice = args["choice"]
        .as_str()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    if kind == "answer" {
        let Some(c) = choice else {
            return refused("an answer needs one of the question's choices");
        };
        action["choice"] = json!(c);
    }
    // Checked against what the ticket allows now, when it can be read.
    let (mut enabled, mut why) = (true, None);
    if let Some(session) = &ctx.session
        && let Ok(a) = crate::industry::get(
            &*ctx.app.industry,
            session,
            ctx.factory,
            &format!("ticket/{n}"),
        )
        .await
        && a.ok()
        && let Some(rule) = a.body["actions"]
            .as_array()
            .and_then(|l| l.iter().find(|x| x["kind"] == json!(kind)))
    {
        enabled = rule["enabled"].as_bool().unwrap_or(false);
        why = rule["why"].as_str().map(crate::plain::sentence);
    }
    left.offers.push(Offer {
        label: decide::press_label(
            kind,
            if kind == "hold" {
                action["reason"].as_str()
            } else {
                choice
            },
        ),
        action: json!({"kind": "press", "n": n, "act": action}),
        enabled,
        why,
    });
    json!({"proposed": true, "enabled": enabled})
}

fn propose_move(ctx: &Ctx<'_>, left: &mut Left, args: &Value) -> Value {
    if left.offers.len() >= PROPOSALS_MAX {
        return refused("three proposals are enough for one answer");
    }
    let Some(n) = number(args) else {
        return refused("give a ticket number");
    };
    let to = args["to"].as_str().unwrap_or("");
    if !matches!(to, "current" | "next" | "backlog") {
        return refused("a release is current, next or backlog");
    }
    let Some(t) = ctx.app.ticket(ctx.factory, n) else {
        return refused("that ticket is not one of the factory's open tickets");
    };
    if t.frozen {
        return refused("work in progress is never pulled from the production line");
    }
    let pin = match (t.is_epic, t.epic) {
        (true, _) => json!({"epic": n}),
        (false, Some(e)) => json!({"epic": e}),
        (false, None) => json!({"issue": n}),
    };
    if let Some(why) = decide::epic_refused(pin["epic"].as_u64(), t.release.as_deref(), to) {
        return refused(&why);
    }
    let label = match to {
        "current" => "Move it to the current release, as a patch",
        "next" => "Move it to the next release",
        _ => "Move it to the backlog",
    };
    left.offers.push(Offer {
        label: label.to_owned(),
        action: json!({"kind": "move", "pin": pin, "to": to, "n": n}),
        enabled: true,
        why: None,
    });
    json!({"proposed": true})
}

/// A point for the ticket's text, offered as a press. The chat's own
/// ticket only, or a part of the chat's epic, and never a frozen one.
fn propose_text(ctx: &Ctx<'_>, left: &mut Left, args: &Value) -> Value {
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
    let about = ctx
        .app
        .stores
        .person(ctx.login)
        .ok()
        .and_then(|p| p.chat(ctx.factory, ctx.cid).ok().flatten())
        .and_then(|c| c.ticket);
    let here = about.is_some_and(|a| a == n || t.epic == Some(a));
    if !here {
        return refused("only this chat's ticket, or a ticket of its epic, takes a point from it");
    }
    if t.frozen {
        return refused(&decide::text_frozen(n, &t.kind));
    }
    let Some(point) = args["point"].as_str().and_then(decide::point_of) else {
        return refused("give the point as one or two plain sentences of at most 500 characters");
    };
    left.offers.push(Offer {
        label: decide::ADD_TO_TICKET.to_owned(),
        action: json!({"kind": "text", "n": n, "point": point}),
        enabled: true,
        why: None,
    });
    left.adds = Some(json!({"n": n, "point": point}));
    json!({"proposed": true, "say": decide::ENDS_GO_AHEAD})
}

fn draft_ticket(ctx: &Ctx<'_>, left: &mut Left, args: &Value) -> Value {
    let kind = args["kind"].as_str().unwrap_or("");
    if !matches!(kind, "idea" | "problem") {
        return refused("a draft is an idea or a problem");
    }
    let title = args["title"].as_str().unwrap_or("").trim();
    let body = args["body"].as_str().unwrap_or("").trim();
    if title.is_empty() || title.chars().count() > 256 || title.contains('\n') {
        return refused("give a title of one line, at most 256 characters");
    }
    if body.chars().count() > 20_000 {
        return refused("the body is too long");
    }
    let given: &[Value] = args["subs"].as_array().map_or(&[], Vec::as_slice);
    let mut parts = Vec::new();
    for s in given {
        let t = s["title"].as_str().unwrap_or("").trim();
        let b = s["body"].as_str().unwrap_or("").trim();
        if t.is_empty() || t.chars().count() > 256 || t.contains('\n') {
            return refused("give each sub-ticket a title of one line, at most 256 characters");
        }
        if b.chars().count() > 20_000 {
            return refused("a sub-ticket's body is too long");
        }
        parts.push((t, b));
    }
    let shape = match decide::draft_shape(kind, &parts) {
        Ok(s) => s,
        Err(why) => return refused(why),
    };
    let subs: Vec<Value> = parts
        .iter()
        .map(|(t, b)| json!({"title": t, "body": b, "on": true}))
        .collect();
    let epic = args["epic"].as_u64().filter(|e| {
        ctx.app
            .ticket(ctx.factory, *e)
            .is_some_and(|t| t.is_epic || !t.parts.is_empty())
    });
    let draft = json!({"kind": kind, "title": title, "body": body, "epic": epic,
                       "split": !subs.is_empty(), "subs": subs, "filed": null});
    left.drafted = Some(draft);
    match shape {
        decide::Shape::One => json!({"drafted": true, "as": "one ticket"}),
        decide::Shape::Epic(n) => json!({"drafted": true, "as": format!("an epic of {n} tickets")}),
    }
}

/// Tickets named in a text that the factory has, each once.
pub fn known_refs(app: &App, factory: &str, text: &str) -> Vec<u64> {
    let have: BTreeSet<u64> = app.tickets_of(factory).iter().map(|t| t.n).collect();
    decide::ticket_refs(text)
        .into_iter()
        .filter(|n| have.contains(n))
        .collect()
}
