//! One helper turn: the model answers one person's message in one chat,
//! with the tools, in the background (spec section 8). At most one turn
//! runs in a chat at a time; a message sent while one runs waits for it.
//!
//! The model is given the chat's last lines, the ticket for a ticket chat,
//! and the titles and ids of the person's other chats. Never another
//! person's anything.

use std::sync::Arc;

use serde::Serialize;
use serde_json::{Value, json};

use crate::tools::{self, Ctx, Left, Offer};
use crate::web::App;
use obeya_core::answers::{Fields, Verbatim};
use obeya_core::decide;
use obeya_core::outcomes::Fail;
use obeya_port::industry::On;
use obeya_port::model::{Failure, Message, Shown};
use obeya_port::store::{
    Action, Chat, ChatKind, Choice, Choices, EditState, Fail as StoreFail, Given, Line, LineData,
    Owner, Press, RecordData, Speaker, Use,
};

const SYSTEM_WIZARD: &str = include_str!("system-wizard.md");
const SYSTEM_TICKET: &str = include_str!("system-ticket.md");
/// The persona and the decided tone, the same for every helper (the spec's
/// section 8, "The persona").
const SYSTEM_VOICE: &str = include_str!("system-voice.md");
const TOOL_ROUNDS: usize = 3;

/// Said in the person's place when a ticket chat is just made.
pub(crate) const INTRO: &str = "(Obeya, not the person: the person just opened this chat. Say in one to three sentences where it stands and what can be done next, and offer what fits.)";
/// Sent back with an answer that speaks of a button no tool offered.
const PHANTOM: &str = "(Obeya, not the person: your answer speaks of a button to press, but no button was offered, so the person sees none. Call the tool that offers it, if it fits, and answer again; or answer again without speaking of a button.)";
const TOOLS_PER_ROUND: usize = 3;
const REPLY_CHARS: usize = 2000;
const LINES_GIVEN: usize = 24;
const OTHER_CHATS: usize = 30;
const RESULT_BYTES: usize = 24_000;

/// How the system prompt names a ticket chat's ticket: then `ticket #<n>.`
/// or `epic #<n>.`
pub(crate) const ABOUT: &str = "This chat is about ";
/// Before `decide::state::frozen_while` in the ticket's line of the system prompt.
pub(crate) const FROZEN_WHILE: &str = " It is frozen while ";
/// Before the ticket's brief, as JSON, on its own line of the system prompt.
pub(crate) const TICKET_DATA: &str = "The ticket now, as data: ";
/// Before a note's text, said in the person's place; a closing bracket
/// after it.
pub(crate) const NOTE_LEAD: &str = "(A note in the chat, not from the person: ";

/// What starts a turn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mode {
    /// The person's last line asks something.
    Message,
    /// A ticket chat was just made: say where the ticket stands.
    Intro,
    /// The ticket is no longer frozen: answer the requests kept meanwhile.
    CatchUp(Vec<String>),
}

pub const CATCH_UP: &str = "What you asked while it was frozen";
/// Said in the person's place when the ticket is no longer frozen, before
/// the requests kept meanwhile, as JSON, and a closing bracket.
pub const CATCH_UP_ASK: &str = "(Obeya, not the person: the work is done, so the ticket is no longer frozen. Answer these requests the person made while it was frozen together, starting with \"What you asked while it was frozen\": ";
/// What the helper is told while a blueprint session is open (D16): its
/// first sentence, which survives any cut of the brief, and the rest.
pub(crate) const SESSION_IS_OPEN: &str = "A blueprint session is open.";
const SESSION_OPEN: &str = "The planner read the ticket's text when it began and does not read it again until it ends, so a point or a change for the text reaches only a later blueprint or build. The person's words reach the planner only by Reply to the planner.";
const BUSY: &str = "The helper is busy just now. Try again in a moment.";
pub const FAILED: &str = "The helper could not answer just now. Try again soon.";
const TRY_AGAIN: &str = "Try again";

/// The line a turn that could not answer leaves: it says so and offers to
/// try again. Marked `failed`, so a later turn is not given it as an answer.
fn failed_data() -> LineData {
    LineData {
        failed: true,
        choices: Some(Choices {
            offer: true,
            items: vec![Choice::new(0, TRY_AGAIN, Action::Again)],
            chosen: None,
        }),
        ..LineData::default()
    }
}

/// Marks every turn a restart cut short as failed, with the line a failed
/// turn leaves, so no chat stays busy. How many it marked.
pub fn recover(stores: &dyn obeya_port::store::Store, now: i64) -> Result<usize, String> {
    let mut n = 0;
    for owner in stores.people()? {
        n += cut(stores, &owner, now)?;
    }
    Ok(n)
}

/// The same for `owner`'s turns alone.
pub(crate) fn cut(
    stores: &dyn obeya_port::store::Store,
    owner: &Owner,
    now: i64,
) -> Result<usize, StoreFail> {
    let line = (Speaker::Helper, FAILED, &failed_data());
    Ok(stores.cut_turns(owner, now, line)?.len())
}

/// The words the model is first given, and the ticket as data in them,
/// which the debug output keeps for each turn (D17).
fn system(
    app: &App,
    owner: &Owner,
    factory: &str,
    chat: &Chat,
    view: Option<&Verbatim>,
    shaping: &decide::skills::Shaping,
) -> Result<(String, Option<String>), StoreFail> {
    let mut given = None;
    let base = if chat.kind == ChatKind::Wizard {
        SYSTEM_WIZARD
    } else {
        SYSTEM_TICKET
    };
    let mut out = base
        .replace("{factory}", factory)
        .replace("{login}", owner.login());
    out.push_str(SYSTEM_VOICE);
    // After Obeya's own rules, which come first, and before the chat's data.
    out.push_str(&shaping.section);
    out.push_str(&format!(
        "\n## This chat\n\nYou are {}, and this chat is #{}.\n",
        chat.helper, chat.cid
    ));
    if let Some(n) = chat.ticket {
        let what = if chat.kind == ChatKind::Epic {
            "epic"
        } else {
            "ticket"
        };
        out.push_str(&format!("{ABOUT}{what} #{n}.\n"));
        if let Some(t) = app.ticket(factory, n) {
            out.push_str(&format!(
                "Its title: {}. It stands: {}. Release: {}.{}\n",
                t.title,
                decide::state::state_words(&t.kind),
                t.release.as_deref().unwrap_or("not known"),
                if t.frozen {
                    format!("{FROZEN_WHILE}{}.", decide::state::frozen_while(&t.kind))
                } else {
                    String::new()
                }
            ));
            if !t.parts.is_empty() {
                let parts: Vec<String> = t
                    .parts
                    .iter()
                    .filter_map(|p| app.ticket(factory, *p))
                    .map(|p| {
                        format!(
                            "#{} {} ({})",
                            p.n,
                            p.title,
                            decide::state::state_words(&p.kind)
                        )
                    })
                    .collect();
                out.push_str(&format!("Its tickets: {}.\n", parts.join("; ")));
            }
        }
        if let Some(doc) = view {
            let v = doc.fields();
            // The view is read as its own whole type, once: what does not
            // read is none across the board, and a view that does not read
            // at all is marked so below, never left as a null `pending`
            // the model could read as "nothing waits" (rule 4, F1).
            let read = doc.read::<obeya_core::answers::View>();
            let unreadable = read.is_none();
            let frozen = app.ticket(factory, n).filter(|t| t.frozen);
            // A kind that does not read is none: no session is claimed
            // open, and no turn is said to be whose, never a default kind.
            let kind = read.as_ref().map(|p| p.state.kind.clone());
            let lines = app.stores.lines(owner, &chat.cid)?;
            // D16: a press that waits for the factory, the drafted blueprint
            // a question offers to file, an open session, and a turn the
            // person's own press started.
            let brief = Brief {
                says: read.as_ref().map(|p| p.state.says.clone()),
                text: read.as_ref().map(|p| p.text.clone()),
                // Whole documents Obeya does not read, given to the model
                // as industry sent them (the pass-through list).
                actions: v.at("actions"),
                question: read
                    .as_ref()
                    .and_then(|p| p.question.as_ref())
                    .map(tools::Asked::of),
                millwright: v.at("millwright"),
                frozen: frozen.as_ref().map(|_| decide::frozen::FROZEN_CANNOT),
                progress: frozen
                    .as_ref()
                    .filter(|t| decide::state::own_frozen(&t.kind))
                    .map(|_| doc.progress()),
                pending: read.as_ref().and_then(tools::pending),
                blueprint: read.as_ref().and_then(tools::blueprint),
                unreadable,
                session: kind.as_deref().and_then(|k| {
                    decide::state::blueprint_open(k)
                        .then(|| format!("{SESSION_IS_OPEN} {SESSION_OPEN}"))
                }),
                turn: kind.as_ref().and_then(|k| {
                    decide::blueprint::own_turn(
                        k,
                        crate::web::newest_press(&lines, n),
                        doc.progress().since,
                        &decide::blueprint::others_pressed(&doc.presses(), owner.login()),
                    )
                    .then_some(OwnTurn {
                        started_by: "the person's own press",
                        say: decide::blueprint::OWN_TURN,
                    })
                }),
                untrusted: true,
            };
            if let Some(b) = crate::turn::fit(&brief, 8000) {
                out.push_str(&format!("{TICKET_DATA}{b}\n"));
                given = Some(b);
            }
        }
    }
    {
        let others: Vec<String> = app
            .stores
            .chats(owner, factory)?
            .into_iter()
            .filter(|c| c.cid != chat.cid)
            .take(OTHER_CHATS)
            .map(|c| {
                format!(
                    "- {} #{}: {}",
                    c.helper,
                    c.cid,
                    c.title.unwrap_or_else(|| "a new chat".to_owned())
                )
            })
            .collect();
        if !others.is_empty() {
            out.push_str("\n## The person's other chats\n\n");
            out.push_str(&others.join("\n"));
            out.push('\n');
        }
    }
    Ok((out, given))
}

/// The ticket as data in the turn's first words: industry's parts as they
/// came (`Verbatim`), and Obeya's own reading of them.
#[derive(Serialize)]
struct Brief {
    says: Option<String>,
    text: Option<String>,
    actions: Fields,
    question: Option<tools::Asked>,
    millwright: Fields,
    #[serde(skip_serializing_if = "Option::is_none")]
    frozen: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    progress: Option<decide::frozen::Progress>,
    pending: Option<tools::Pending>,
    blueprint: Option<tools::Blueprint>,
    /// That the document did not read as a view at all: none of the parts
    /// above is known then, and the helper says so instead of reading a
    /// null `pending` as "nothing waits" (rule 4).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unreadable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    turn: Option<OwnTurn>,
    untrusted: bool,
}

/// That the person's own press started the turn of the work, and what to
/// say of it.
#[derive(Serialize)]
struct OwnTurn {
    started_by: &'static str,
    say: &'static str,
}

/// `value` as JSON text of at most `room` bytes, its long texts cut, or
/// None.
fn fit(value: &impl Serialize, room: usize) -> Option<String> {
    let whole = serde_json::to_string(value).ok()?;
    if whole.len() <= room {
        return Some(whole);
    }
    let tree = serde_json::to_value(value).ok()?;
    let mut chars = 2000;
    while chars >= 20 {
        let mut cut = tree.clone();
        let mut open = vec![&mut cut];
        while let Some(v) = open.pop() {
            match v {
                Value::String(s) if s.chars().count() > chars => {
                    *s = format!("{}\u{2026}", s.chars().take(chars).collect::<String>());
                }
                Value::Array(items) => open.extend(items.iter_mut()),
                Value::Object(fields) => open.extend(fields.values_mut()),
                _ => {}
            }
        }
        let text = cut.to_string();
        if text.len() <= room {
            return Some(text);
        }
        chars /= 2;
    }
    None
}

fn message_of(line: &Line) -> Option<Message> {
    let data = &line.data;
    if data.failed {
        return None;
    }
    if line.text.trim().is_empty() && data.draft.is_none() {
        return None;
    }
    Some(match line.who {
        Speaker::Person => Message::User(line.text.clone()),
        Speaker::Helper => {
            let mut text = line.text.clone();
            if let Some(c) = &data.choices {
                // A press that is no more is not read back to the helper,
                // which would offer it again by its name.
                let open = c.items.iter().filter(|i| !i.action.gone());
                let labels: Vec<&str> = open.map(|i| i.label.as_str()).collect();
                text.push_str(&format!("\n(Choices offered: {})", labels.join(" / ")));
            }
            if let Some(d) = &data.draft {
                text.push_str(&format!("\n(The draft shown: {})", json!(d)));
            }
            if let Some(e) = &data.edit {
                text.push_str(&format!(
                    "\n(The change shown to #{}, now {}: {})",
                    e.n,
                    e.state.as_str(),
                    json!(e.body)
                ));
            }
            Message::Assistant {
                text: Some(text),
                calls: vec![],
            }
        }
        Speaker::Note | Speaker::Status | Speaker::Other(_) => {
            Message::User(format!("{NOTE_LEAD}{})", line.text))
        }
    })
}

/// Runs one turn and writes what it left: a reply, choices, a draft card,
/// or a note saying it could not answer. Whether a decision is now open.
pub(crate) async fn run(
    app: Arc<App>,
    owner: Owner,
    factory: String,
    cid: String,
    mode: Mode,
) -> bool {
    let held = app.turn_lock(&owner, &cid).lock_owned().await;
    run_held(held, app, owner, factory, cid, mode).await
}

/// `run` under the chat's turn lock, which the caller took.
pub(crate) async fn run_held(
    _held: tokio::sync::OwnedMutexGuard<()>,
    app: Arc<App>,
    owner: Owner,
    factory: String,
    cid: String,
    mode: Mode,
) -> bool {
    // A store that cannot be read stops the turn with its plain sentence;
    // a chat that is gone ends it quietly, as before. The chat is read
    // through the port first, so a store that cannot be opened is refused
    // here, before any of the turn's own keeping is asked (hard rule 4).
    let chat = match app.stores.chat(&owner, &factory, &cid) {
        Ok(Some(chat)) => chat,
        Ok(None) => return false,
        Err(_) => {
            could_not(&app, &owner, &factory, &cid, FAILED, true);
            return false;
        }
    };
    let session = app.session_of(&owner);
    let view = async {
        match (chat.ticket, &session) {
            (Some(n), Some(s)) if chat.kind != ChatKind::Wizard => {
                let on = On {
                    session: s,
                    factory: &factory,
                };
                // Any yes is given, whether or not it reads as a view.
                match app.industry.ticket(on, n).await {
                    Ok(mut t) => {
                        t.doc.plain_view();
                        Some(t.doc)
                    }
                    Err(_) => None,
                }
            }
            _ => None,
        }
    };
    let (view, mut shaping) = tokio::join!(view, shaping(&app, session.as_deref(), &factory));
    let Ok((prompt, given)) = system(&app, &owner, &factory, &chat, view.as_ref(), &shaping) else {
        could_not(&app, &owner, &factory, &cid, FAILED, true);
        return false;
    };
    // What the helper was given of the ticket at this turn, kept only while
    // the debug output is on (D17), so a reply can be read with what it saw.
    if app.experimental()
        && let Some(n) = chat.ticket
    {
        let row = app.ticket(&factory, n);
        let given = Given::new(n, row.as_ref(), given.as_deref());
        let kept = app
            .stores
            .record(&owner, &cid, app.now(), &RecordData::Given(given));
        app.unkept(&cid, "the record of what a turn was given", kept);
    }
    let mut messages = vec![Message::System(prompt)];
    let Ok(lines) = app.stores.lines(&owner, &cid) else {
        could_not(&app, &owner, &factory, &cid, FAILED, true);
        return false;
    };
    // A chat once shaped stays shaped: its earlier lines and its draft may
    // hold a plugin's words, whatever this turn's skills read. An
    // unreadable draft gives none, as no draft does (OB-73).
    let draft = chat
        .draft()
        .and_then(|d| d.shaped.as_ref())
        .map(|s| s.labels.clone());
    shaping.keep(
        lines
            .iter()
            .filter_map(|l| l.data.shaped.clone())
            .chain(draft)
            .flatten(),
    );
    let from = lines.len().saturating_sub(LINES_GIVEN);
    messages.extend(lines[from..].iter().filter_map(message_of));
    match &mode {
        Mode::Message => {}
        Mode::Intro => messages.push(Message::User(INTRO.to_owned())),
        Mode::CatchUp(kept) => messages.push(Message::User(format!(
            "{CATCH_UP_ASK}{})",
            serde_json::to_string(kept).unwrap_or_default()
        ))),
    }
    let ctx = Ctx {
        app: &app,
        owner: &owner,
        factory: &factory,
        cid: &cid,
        session: session.clone(),
        shaping: &shaping,
    };
    let mut left = Left::default();
    let mut reply: Option<String> = None;
    // An answer that speaks of a button it did not offer is sent back once.
    let mut nudged = false;
    // What the turn could not do, and whether trying again may help.
    let mut failed: Option<(String, bool)> = None;
    for round in 0..TOOL_ROUNDS {
        let last = round + 1 == TOOL_ROUNDS;
        let offered = if last {
            tools::last_schemas(chat.kind)
        } else {
            tools::schemas_for(chat.kind)
        };
        let now = app.now();
        // Uses that cannot be counted end the turn, never count as none.
        let Ok(used) = app
            .stores
            .uses_since(&owner, Use::Tokens, now - decide::limits::DAY_MS)
        else {
            failed = Some((FAILED.to_owned(), true));
            break;
        };
        if let Err(r) =
            decide::limits::may_call(app.config.obeya.limits.tokens_per_person_per_day, used)
        {
            failed = Some((r.text(), false));
            break;
        }
        let answer = match app.model.ask(&messages, &offered).await {
            Ok(a) => a,
            Err(Failure::Busy) => {
                failed = Some((BUSY.to_owned(), true));
                break;
            }
            Err(Failure::Unreadable { tokens }) => {
                // An answer that cannot be read was still a call: it is
                // counted, so the day's limit never fails open. The turn
                // fails whether or not the count is kept.
                if app
                    .stores
                    .used(&owner, Use::Tokens, tokens, app.now())
                    .is_err()
                {
                    eprintln!("tehas-obeya: an unreadable answer could not be counted");
                }
                failed = Some((FAILED.to_owned(), true));
                break;
            }
            Err(Failure::Other) => {
                failed = Some((FAILED.to_owned(), true));
                break;
            }
        };
        // A call that cannot be counted ends the turn.
        if app
            .stores
            .used(&owner, Use::Tokens, answer.tokens, app.now())
            .is_err()
        {
            failed = Some((FAILED.to_owned(), true));
            break;
        }
        if answer.calls.is_empty() || answer.cut {
            reply = answer.text.filter(|t| !t.trim().is_empty());
            if answer.cut && reply.is_none() && !last {
                continue;
            }
            if !answer.cut
                && !last
                && !nudged
                && left.offers.is_empty()
                && left.choices.is_none()
                && reply
                    .as_deref()
                    .is_some_and(decide::presses::speaks_of_press)
            {
                nudged = true;
                messages.push(Message::Assistant {
                    text: reply.take(),
                    calls: vec![],
                });
                messages.push(Message::User(PHANTOM.to_owned()));
                continue;
            }
            break;
        }
        messages.push(Message::Assistant {
            text: answer.text.clone(),
            calls: answer.calls.clone(),
        });
        for (i, c) in answer.calls.iter().enumerate() {
            let result = if i >= TOOLS_PER_ROUND {
                tools::Outcome::refused("three tools a round are enough")
            } else {
                tools::run(&ctx, &mut left, &tools::Tool::parse(&c.name), &c.args).await
            };
            let content = fit(&result, RESULT_BYTES)
                .or_else(|| {
                    fit(
                        &tools::Outcome::refused("the result was too long"),
                        RESULT_BYTES,
                    )
                })
                .unwrap_or_default();
            messages.push(Message::Tool {
                call: c.id.clone(),
                result: Shown::new(content),
            });
        }
        reply = answer.text.filter(|t| !t.trim().is_empty());
        if last {
            break;
        }
    }
    write(
        &app, &owner, &factory, &cid, &mode, reply, left, failed, &shaping,
    )
}

/// The plugin skills for this turn. Any failure means none: one line in the
/// log, and the turn runs.
async fn shaping(app: &App, session: Option<&str>, factory: &str) -> decide::skills::Shaping {
    let Some(s) = session else {
        return decide::skills::Shaping::default();
    };
    let on = On {
        session: s,
        factory,
    };
    let why = match app.industry.skills(on).await {
        Ok(k) if decide::skills::skills_hold(&k) => {
            return decide::skills::shaping(&k.skills, decide::skills::SKILL_BYTES);
        }
        Ok(_) | Err(Fail::Unreadable) => "did not read".to_owned(),
        Err(Fail::Refused(r)) => r.to_string(),
        Err(Fail::Down(_)) => "could not be reached".to_owned(),
    };
    eprintln!("tehas-obeya: the plugin skills of {factory} {why}; this turn runs without them");
    decide::skills::Shaping::default()
}

/// Leaves the line of a turn that could not answer: a note when trying
/// again cannot help, else the line that offers it.
fn could_not(app: &App, owner: &Owner, factory: &str, cid: &str, why: &str, retry: bool) {
    let (who, data) = if retry {
        (Speaker::Helper, failed_data())
    } else {
        (Speaker::Note, LineData::default())
    };
    let said = app.append(owner, factory, cid, who, why, data);
    app.unkept(cid, "the line of a turn that could not answer", said);
}

/// A new change to ticket `n`'s text, kept from line `before` on, replaces
/// the open ones before it: they can no longer be pressed.
fn replace_edits(app: &App, owner: &Owner, factory: &str, cid: &str, n: u64, before: u64) {
    // Lines that cannot be read are logged, never read as no lines.
    let lines = match app.stores.lines(owner, cid) {
        Ok(lines) => lines,
        Err(e) => {
            eprintln!("tehas-obeya: the open changes could not be replaced: {e}");
            return;
        }
    };
    for mut l in lines {
        let seq = l.seq;
        let Some(e) = l.data.edit.as_mut() else {
            continue;
        };
        if seq < before && e.state == EditState::Open && e.n == n {
            e.state = EditState::Replaced;
            app.update_line(owner, factory, cid, &l);
        }
    }
}

/// Writes the turn's lines, all or none: when they cannot all be kept, the
/// chat is left as it was with the line that says it could not answer.
/// Whether a decision is now open in the chat.
#[allow(clippy::too_many_arguments)]
fn write(
    app: &App,
    owner: &Owner,
    factory: &str,
    cid: &str,
    mode: &Mode,
    reply: Option<String>,
    left: Left,
    failed: Option<(String, bool)>,
    shaping: &decide::skills::Shaping,
) -> bool {
    if let Some((why, retry)) = failed {
        could_not(app, owner, factory, cid, &why, retry);
        return false;
    }
    let mut text = decide::presses::own_names(&reply.unwrap_or_default());
    if let Mode::CatchUp(_) = mode
        && !text.contains(CATCH_UP)
    {
        text = format!("{CATCH_UP}:\n\n{text}");
    }
    if left.adds.is_some() {
        text = decide::text::says_go_ahead(&text);
    }
    if left.edit.is_some() {
        text = decide::text::says_go_ahead_for(&text, decide::text::CHANGE_ENDS_GO_AHEAD);
    }
    if text.chars().count() > REPLY_CHARS {
        text = format!(
            "{}\u{2026}",
            text.chars().take(REPLY_CHARS).collect::<String>()
        );
    }
    let mut items: Vec<Choice> = Vec::new();
    let mut offer = false;
    if let Some(choices) = &left.choices {
        for c in choices {
            items.push(Choice::new(items.len(), c, Action::Reply));
        }
    }
    let press = left.offers.iter().find_map(|o| match &o.action {
        Action::Press { n, act } => Some(Press {
            action: act.clone(),
            label: o.label.clone(),
            n: *n,
        }),
        _ => None,
    });
    if !left.offers.is_empty() {
        offer = left.choices.is_none();
        for Offer {
            label,
            action,
            enabled,
            why,
        } in &left.offers
        {
            items.push(Choice {
                enabled: *enabled,
                why: why.clone(),
                ..Choice::new(items.len(), label, action.clone())
            });
        }
        if offer && !left.offers.iter().any(|o| o.action == Action::Keep) {
            items.push(Choice::new(items.len(), "Not now", Action::Reply));
        }
    }
    let mut data = LineData::default();
    if !items.is_empty() {
        data.choices = Some(Choices {
            offer,
            items: items.clone(),
            chosen: None,
        });
    }
    data.press = press;
    data.adds.clone_from(&left.adds);
    data.edit.clone_from(&left.edit);
    // A shaped reply: the page shows its links as text, and the logbook
    // leaves it out (D14).
    if shaping.shaped() {
        data.shaped = Some(shaping.labels.clone());
    }
    let decision = !items.is_empty() && !offer;
    if text.trim().is_empty() && items.is_empty() && left.drafted.is_none() {
        could_not(app, owner, factory, cid, FAILED, true);
        return false;
    }
    let mut lines: Vec<(Speaker, &str, LineData)> = Vec::new();
    if !text.trim().is_empty() || !items.is_empty() {
        lines.push((Speaker::Helper, &text, data));
    }
    // A draft names a chat that has no name of its own yet.
    let title = left.drafted.as_ref().and_then(|d| {
        // A chat that cannot be read keeps the name it has: it is logged,
        // never read as a chat with no name.
        let untitled = match app.stores.chat(owner, factory, cid) {
            Ok(c) => c.is_some_and(|c| c.title.as_deref().is_none_or(|t| t == "New ticket")),
            Err(e) => {
                eprintln!("tehas-obeya: the chat's name could not be read: {e}");
                false
            }
        };
        untitled.then(|| decide::naming::title_from(&d.title))
    });
    if let Some(d) = &left.drafted {
        let card = LineData {
            draft: Some(d.clone()),
            ..LineData::default()
        };
        lines.push((Speaker::Helper, "", card));
    }
    let draft = left.drafted.as_ref().map(|d| (d, title.as_deref()));
    let Ok(kept) = app.append_all(owner, factory, cid, &lines, draft) else {
        could_not(app, owner, factory, cid, FAILED, true);
        return false;
    };
    // Only once the new change is kept: else the earlier one stays open.
    let edited = left.edit.as_ref().map(|e| e.n);
    if let (Some(n), Some(first)) = (edited, kept.first()) {
        replace_edits(app, owner, factory, cid, n, first.seq);
    }
    decision
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_that_fits_is_written_whole() {
        let v = json!({"b": "x", "a": [1, "y"]});
        assert_eq!(fit(&v, 100).as_deref(), Some(r#"{"b":"x","a":[1,"y"]}"#));
    }

    #[test]
    fn a_value_too_long_has_its_long_texts_cut_by_halves_until_it_fits() {
        let v = json!({"a": "x".repeat(3000), "b": ["y".repeat(3000), 7], "c": {"d": "z"}});
        let cut = json!({"a": format!("{}\u{2026}", "x".repeat(250)),
                         "b": [format!("{}\u{2026}", "y".repeat(250)), 7], "c": {"d": "z"}});
        assert_eq!(fit(&v, 1000), Some(cut.to_string()));
        assert_eq!(fit(&v, 10), None);
    }
}
