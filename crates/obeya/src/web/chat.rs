//! What happens in a chat after the person says something or presses: the
//! answers Obeya gives by its own rules (commands, chat mentions, a better
//! chat), the helper's turn otherwise, the presses a person makes from a
//! chat, the status lines when a ticket moves, and the stream of hints from
//! industry that tells Obeya to read again.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use http_body_util::BodyExt as _;
use hyper::{Response, StatusCode};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::{Instant, MissedTickBehavior};

use super::requests::{CloseAsk, PressAsk};
use super::{App, Out, Who, error, store_failed};
use crate::live::News;
use crate::tools::{self, NOT_SHARED};
use crate::turn::{self, Mode};
use obeya_core::answers::{
    self, Board, Fields, Hint, Preview, RefillHint, ReleasesAnswer, Ticket, Verbatim,
};
use obeya_core::asks::{AnswerAsk, AsCame, ChangeAsk, MoveAsk, Place, Press, PressKind};
use obeya_core::decide;
use obeya_core::decide::news;
use obeya_core::decide::releases::Slot;
use obeya_core::decide::state::Stage;
use obeya_core::outcomes::{Down, Fail, Why};
use obeya_port::industry::{Asker, Feed, Link, On, Said};
use obeya_port::store::{
    Act, Action, Chat, ChatKind, Choice, Choices, Command, EditState, Internal, Line, LineData,
    Pressed, Queued, RecordData, Refused, Sent, Speaker, Status,
};

/// What the helper says when the person's own store cannot be read: never
/// an empty chat, "not shared" or "no such command".
const CHATS_UNREAD: &str = "Your chats cannot be read just now. Try again soon.";

/// What /needs says when the chats or the tickets the person follows cannot
/// be read: never "Nothing needs you".
const NEEDS_UNREAD: &str = "What needs you cannot be read just now. Try again soon.";

const ASK_KIND: &str = "Is this an idea for something new or better, or is something not working?";
const IDEA: &str = "An idea for something new or better";
const PROBLEM: &str = "Something isn't working";
pub(super) const START: &str = "Start a new ticket";

/// A helper line with choices: a question (`offer` false) or buttons that
/// may be left (`offer` true).
fn helper(
    app: &App,
    login: &str,
    factory: &str,
    cid: &str,
    text: &str,
    items: Vec<(&str, Action)>,
    offer: bool,
) {
    let mut data = LineData::default();
    if !items.is_empty() {
        let list: Vec<Choice> = items
            .into_iter()
            .enumerate()
            .map(|(i, (l, a))| Choice::new(i, l, a))
            .collect();
        data.choices = Some(Choices {
            offer,
            items: list,
            chosen: None,
        });
    }
    let said = app.append(login, factory, cid, Speaker::Helper, text, data);
    app.unkept(cid, "a helper's line", said);
}

fn note(app: &App, login: &str, factory: &str, cid: &str, text: &str) {
    let said = app.append(
        login,
        factory,
        cid,
        Speaker::Note,
        text,
        LineData::default(),
    );
    app.unkept(cid, "a note", said);
}

/// The press a note in a chat records, newest first among `lines`, on
/// ticket `n`: its kind, an answer's choice and when (ms).
pub(crate) fn newest_press(lines: &[Line], n: u64) -> Option<(PressKind, Option<&str>, i64)> {
    let p = lines.iter().rev().find_map(|l| {
        let p = l.data.pressed.as_ref()?;
        (l.who == Speaker::Note && p.n == n).then_some(p)
    })?;
    Some((PressKind::of(&p.kind)?, p.choice.as_deref(), p.at))
}

/// The helper's last line asks the person something they answer by typing.
fn mid_question(lines: &[Line]) -> bool {
    lines
        .iter()
        .rev()
        .find(|l| l.who == Speaker::Helper && !l.text.trim().is_empty())
        .is_some_and(|l| l.text.trim_end().ends_with('?'))
}

/// The first question of shaping a ticket.
fn ask_kind(app: &App, login: &str, factory: &str, cid: &str) -> bool {
    helper(
        app,
        login,
        factory,
        cid,
        ASK_KIND,
        vec![(IDEA, Action::Reply), (PROBLEM, Action::Reply)],
        false,
    );
    true
}

/// What a chat is about, for finding a better one.
fn subject(app: &App, factory: &str, c: &Chat) -> Option<String> {
    match c.ticket.filter(|_| c.kind != ChatKind::Wizard) {
        Some(n) => {
            let t = app.ticket(factory, n);
            let mut text = c.title.clone().unwrap_or_default();
            if let Some(t) = t {
                text = format!("{} {}", t.title, text);
                for p in &t.parts {
                    if let Some(part) = app.ticket(factory, *p) {
                        text.push(' ');
                        text.push_str(&part.title);
                    }
                }
            }
            Some(text)
        }
        None => c.title.clone(),
    }
}

/// Answers the person's line `seq` with `text`: by Obeya's own rules where
/// one fits, else with a helper turn. Whether a decision is now open.
pub(super) async fn respond(
    app: Arc<App>,
    login: String,
    factory: String,
    cid: String,
    seq: u64,
    text: String,
) -> bool {
    tokio::time::sleep(app.delay()).await;
    let chat = match app.stores.chat(&login, &factory, &cid) {
        Ok(Some(chat)) => chat,
        Ok(None) => return false,
        Err(_) => {
            helper(&app, &login, &factory, &cid, CHATS_UNREAD, vec![], false);
            return false;
        }
    };
    let text = text.trim().to_owned();
    if chat.kind == ChatKind::Wizard && text == START {
        return ask_kind(&app, &login, &factory, &cid);
    }
    if let Some((name, arg)) = decide::commands::command_of(&text) {
        return command(&app, &login, &factory, &cid, name, arg).await;
    }
    let mut wrote = false;
    let mut own = Vec::new();
    for r in decide::refs::chat_refs(&text) {
        if r == cid {
            continue;
        }
        match app.stores.chat(&login, &factory, &r) {
            Ok(Some(other)) => {
                note(
                    &app,
                    &login,
                    &factory,
                    &other.cid,
                    &format!("Mentioned in {} #{} by @{login}", chat.helper, cid),
                );
                let mark = app.stores.set_unread(&login, &other.cid, Some("mentioned"));
                app.unkept(&other.cid, "the unread mark of a mention", mark);
                app.send_chat(&login, &factory, &other.cid);
                own.push(r);
            }
            Ok(None) => {
                helper(&app, &login, &factory, &cid, NOT_SHARED, vec![], false);
                wrote = true;
            }
            Err(_) => {
                helper(&app, &login, &factory, &cid, CHATS_UNREAD, vec![], false);
                wrote = true;
            }
        }
    }
    let refs: Vec<u64> = tools::known_refs(&app, &factory, &text)
        .into_iter()
        .filter(|n| chat.ticket != Some(*n))
        .take(2)
        .collect();
    // A ticket whose chat cannot be read gets no offer: "Start a chat" would
    // be wrong if the person has one.
    let mut offered: Vec<u64> = Vec::new();
    let mut items: Vec<(String, Action)> = Vec::new();
    for n in &refs {
        match app.stores.chat_about(&login, &factory, *n) {
            Ok(Some(have)) if have.cid != cid => items.push((
                format!("Send this to the #{n} chat"),
                Action::Sendto { cid: have.cid, seq },
            )),
            Ok(_) => items.push((format!("Start a chat about #{n}"), Action::Open { n: *n })),
            Err(e) => {
                eprintln!("tehas-obeya: a chat about #{n}: {e}");
                continue;
            }
        }
        offered.push(*n);
    }
    if !offered.is_empty() {
        let named: Vec<String> = offered.iter().map(|n| format!("#{n}")).collect();
        let whose = if offered.len() == 1 {
            "its own chat"
        } else {
            "their own chats"
        };
        let items: Vec<(&str, Action)> =
            items.iter().map(|(l, a)| (l.as_str(), a.clone())).collect();
        helper(
            &app,
            &login,
            &factory,
            &cid,
            &format!(
                "This mentions {}. It may belong in {whose}.",
                named.join(" and ")
            ),
            items,
            true,
        );
        wrote = true;
    }
    if wrote && own.is_empty() {
        return false;
    }
    if !wrote && own.is_empty() {
        let (Ok(lines), Ok(chats)) = (
            app.stores.lines(&login, &cid),
            app.stores.chats(&login, &factory),
        ) else {
            helper(&app, &login, &factory, &cid, CHATS_UNREAD, vec![], false);
            return false;
        };
        if !mid_question(&lines) {
            // A new chat named by this very message is about nothing yet.
            let fresh = chat.kind == ChatKind::Wizard && lines.len() <= 1;
            let texts: Vec<(String, String)> = chats
                .iter()
                .filter(|c| !(fresh && c.cid == cid))
                .filter_map(|c| Some((c.cid.clone(), subject(&app, &factory, c)?)))
                .collect();
            let mut subjects: Vec<decide::search::Subject> = texts
                .iter()
                .map(|(c, t)| decide::search::Subject {
                    cid: c,
                    text: t.clone(),
                })
                .collect();
            if !subjects.iter().any(|s| s.cid == cid) {
                subjects.push(decide::search::Subject {
                    cid: &cid,
                    text: String::new(),
                });
            }
            if let Some(better) = decide::search::better_chat(&cid, &text, &subjects)
                && let Ok(Some(other)) = app.stores.chat(&login, &factory, better)
            {
                let title = other
                    .title
                    .clone()
                    .unwrap_or_else(|| "a new chat".to_owned());
                helper(
                    &app,
                    &login,
                    &factory,
                    &cid,
                    &format!(
                        "This sounds like what you discussed in **{} #{}**, \u{201c}{}\u{201d}.",
                        other.helper, other.cid, title
                    ),
                    vec![
                        (
                            "Continue there",
                            Action::Continue {
                                cid: other.cid.clone(),
                                seq: Some(seq),
                            },
                        ),
                        ("Keep it here", Action::Keep),
                    ],
                    true,
                );
                return false;
            }
        }
    }
    turn::run(Arc::clone(&app), login, factory, cid, Mode::Message).await
}

async fn command(
    app: &Arc<App>,
    login: &str,
    factory: &str,
    cid: &str,
    name: &str,
    arg: &str,
) -> bool {
    let say = |text: &str| helper(app, login, factory, cid, text, vec![], false);
    match name {
        "new" => return ask_kind(app, login, factory, cid),
        "needs" => {
            let Some(needs) = app.needs(login, factory) else {
                say(NEEDS_UNREAD);
                return false;
            };
            let needs: Vec<String> = needs
                .into_iter()
                .filter_map(|n| match n {
                    decide::needs::Need::Ticket { n, text, .. } => {
                        Some(format!("- **#{n}**: {text}"))
                    }
                    decide::needs::Need::Chat { .. } => None,
                })
                .collect();
            if needs.is_empty() {
                say(decide::needs::NOTHING);
            } else {
                say(&format!(
                    "These need you:\n\n{}\n\nPick one under **Needs you** to go through it.",
                    needs.join("\n")
                ));
            }
        }
        "status" => say(&status(app, login, factory).await),
        "define" => match decide::commands::definition(arg) {
            Some((n, text)) if decide::commands::is_command_name(n) => {
                // The opening stays: a store that cannot be opened ends
                // the press quietly, as it did, before anything is said.
                let Ok(..) = app.stores.own(login) else {
                    return false;
                };
                let c = Command {
                    name: n.to_owned(),
                    text: text.to_owned(),
                    by: Some(login.to_owned()),
                    cid: Some(cid.to_owned()),
                    shared: false,
                    builtin: false,
                };
                if app
                    .stores
                    .save_command(login, factory, &c, app.now())
                    .is_err()
                {
                    say("The command could not be saved just now. Try again soon.");
                    return false;
                }
                helper(
                    app,
                    login,
                    factory,
                    cid,
                    &format!("Saved **/{n}**. Only you can use it for now."),
                    vec![(
                        "Share it with the team",
                        Action::Share { name: n.to_owned() },
                    )],
                    true,
                );
            }
            Some(_) => say(decide::commands::NAME_RULE),
            None => say("Write it as **/define name: what it does**, or use the Commands view."),
        },
        "find" => {
            say("Search is at the top: it looks through your chats and the factory's tickets.")
        }
        "commands" => say("Commands are listed in the Commands view, in the menu under your name."),
        _ => {
            // The opening stays: a store that cannot be opened ends the
            // press quietly, as it did, before anything is said.
            let Ok(..) = app.stores.own(login) else {
                return false;
            };
            let Ok(own) = app.stores.commands(login, factory) else {
                say(CHATS_UNREAD);
                return false;
            };
            let found = own.into_iter().find(|c| c.name == name).map(|c| {
                let src = if c.shared { "yours, shared" } else { "yours" };
                (c.text, src.to_owned())
            });
            let found = match found {
                Some(f) => Some(f),
                None => match app.stores.shared_commands(factory) {
                    Ok(shared) => shared
                        .into_iter()
                        .find(|c| c.name == name && c.by.as_deref() != Some(login))
                        .map(|c| (c.text, format!("from @{}", c.by.unwrap_or_default()))),
                    // A list that cannot be read is said so: telling the
                    // person the command does not exist would be a guess.
                    Err(e) => {
                        eprintln!("tehas-obeya: commands: {e}");
                        say("The shared commands cannot be read just now. Try again soon.");
                        return false;
                    }
                },
            };
            let Some((text, src)) = found else {
                say(&format!(
                    "There is no command /{name}. Type / to see them, or define it with /define."
                ));
                return false;
            };
            note(
                app,
                login,
                factory,
                cid,
                &format!("Ran /{name} ({src}): {text}"),
            );
            return turn::run(
                Arc::clone(app),
                login.to_owned(),
                factory.to_owned(),
                cid.to_owned(),
                Mode::Message,
            )
            .await;
        }
    }
    false
}

/// How the next release stands, the one the factory works toward, from
/// industry's releases.
async fn status(app: &Arc<App>, login: &str, factory: &str) -> String {
    let unread = "How the next release stands could not be read just now.".to_owned();
    let Some(session) = app.session_of(login) else {
        return unread;
    };
    let on = On {
        session: &session,
        factory,
    };
    // Only a yes is read as a board: a refusal is said as unread, never
    // guessed from its body (the owner's answer A10, hard rule 4).
    let Ok(Board::Read(a)) = app.industry.releases(on).await else {
        return unread;
    };
    let ReleasesAnswer::Board(r) = a.read else {
        return unread;
    };
    let Some(slot) = r.slots.iter().find(|x| x.slot.plan() == Some(Slot::Next)) else {
        return unread;
    };
    let tickets: Vec<&obeya_core::answers::BoardTicket> =
        slot.units.iter().flat_map(|u| &u.tickets).collect();
    // A ticket industry could not read (OB-66) is neither finished nor
    // urgent as it was last read: it is said as one that cannot be read,
    // with those the answer left out, wherever they are.
    let read: Vec<_> = tickets.iter().filter(|t| !t.unread).collect();
    use decide::state::BoardStage;
    let finished =
        |t: &answers::BoardTicket| BoardStage::of(&t.stage) == Some(BoardStage::Finished);
    let done = read.iter().filter(|t| finished(t)).count();
    let title = slot.title.as_deref().unwrap_or("The next release");
    let mut out = format!("**{title}**: {done} of {} tickets finished.", tickets.len());
    let urgent: Vec<String> = read
        .iter()
        .filter(|t| t.urgent && !finished(t))
        .map(|t| format!("#{}", t.issue))
        .collect();
    if !urgent.is_empty() {
        out.push_str(&format!(" Urgent: {}.", urgent.join(", ")));
    }
    let unread = tickets.len() - read.len() + r.left_out.len();
    if unread > 0 {
        out.push_str(&format!(" {}.", decide::tickets::cannot_be_read(unread)));
    }
    out
}

/// Tells the millwright's actions on ticket `n` in `login`'s chat about it,
/// each once.
pub(super) fn tell_millwright(
    app: &App,
    login: &str,
    factory: &str,
    n: u64,
    acts: &[answers::Act],
) {
    // A person whose own store cannot be opened is passed by quietly, as
    // before: their note is not what the round is for.
    let Ok(..) = app.stores.own(login) else {
        return;
    };
    let c = match app.stores.chat_about(login, factory, n) {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(e) => {
            eprintln!("tehas-obeya: the millwright's notes: {e}");
            return;
        }
    };
    tell_millwright_in(app, login, factory, &c.cid, None, acts);
}

/// Tells the millwright's actions in chat `cid` of `login`, each once. In a
/// chat about more than this ticket, `n` names it.
fn tell_millwright_in(
    app: &App,
    login: &str,
    factory: &str,
    cid: &str,
    n: Option<u64>,
    acts: &[answers::Act],
) {
    // Every person's upstream that hears a ticket's hint tells its acts,
    // each on its own thread: the check of what was told and the write
    // are one step under this hold, or two could both find an act untold.
    let _held = app.told.lock().unwrap_or_else(|e| e.into_inner());
    // Lines that cannot be read are logged: read as none, every act would
    // be told again.
    let lines = match app.stores.lines(login, cid) {
        Ok(lines) => lines,
        Err(e) => {
            eprintln!("tehas-obeya: the millwright's notes: {e}");
            return;
        }
    };
    let told: std::collections::BTreeSet<String> = lines
        .iter()
        .filter_map(|l| l.data.internal.as_ref().map(|i| i.millwright.clone()))
        .collect();
    let acts: Vec<news::Acted> = acts
        .iter()
        .map(|a| news::Acted {
            what: &a.what,
            at: a.at,
        })
        .collect();
    for (key, text) in news::millwright_news(&acts, &told) {
        let data = LineData {
            internal: Some(Internal { millwright: key }),
            ..LineData::default()
        };
        let text = match n {
            Some(n) => format!("#{n}: {text}"),
            None => text,
        };
        let said = app.append(login, factory, cid, Speaker::Note, &text, data);
        app.unkept(cid, "a note of the millwright's", said);
    }
}

/// Reads ticket `n` as `session` and tells what the millwright did on it
/// in every chat that follows it. The millwright acts without a press, so
/// a person learns of it in their chats, not only when they open the
/// ticket.
pub(super) async fn millwright_round(app: &Arc<App>, factory: &str, session: &str, n: u64) {
    let watching = watchers(app, factory, n);
    if watching.is_empty() {
        return;
    }
    let on = On { session, factory };
    let Ok(a) = app.industry.ticket(on, n).await.and_then(Ticket::read) else {
        return;
    };
    let mut seen = BTreeSet::new();
    for (key, cid) in watching {
        if !seen.insert((key.clone(), cid.clone())) {
            continue;
        }
        let Some(login) = login_of(app, &key) else {
            continue;
        };
        // A chat that cannot be read is logged and not told, as a notice
        // to the chats about a ticket is.
        let direct = match app.stores.chat(&login, factory, &cid) {
            Ok(c) => c.is_some_and(|c| c.kind == ChatKind::Ticket && c.ticket == Some(n)),
            Err(e) => {
                eprintln!("tehas-obeya: the millwright's notes: {e}");
                continue;
            }
        };
        tell_millwright_in(
            app,
            &login,
            factory,
            &cid,
            (!direct).then_some(n),
            &a.read.millwright.acts,
        );
    }
}

/// The page's view of a ticket: industry's document passed through whole,
/// in Obeya's words, with Obeya's stage, frozen and `tryIt` added. It is on
/// R4's pass-through list (`docs/architecture.md`).
#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct PageView {
    doc: Fields,
}

/// What a press or a close answers the page: the sentence said, and the
/// ticket's view after it.
#[derive(Serialize)]
pub(super) struct Done {
    pub(super) said: String,
    pub(super) view: PageView,
}

/// What a choice answers the page: the chat's version, and where the page
/// goes next, if anywhere.
#[derive(Serialize)]
pub(super) struct Chosen {
    pub(super) version: u32,
    pub(super) go: Option<Go>,
}

/// Where the page goes after a choice: the board's milestones, planned
/// automatically; a ticket; or another chat.
#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum Go {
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
pub(super) const NOT_A_PRESS: &str = "That is not a press.";

/// The page's view of a ticket from industry: its answer with Obeya's
/// stage and frozen added, and where to try it in place of the preview:
/// whenever its preview is up, at any stage (D40). `state` is the very
/// one the caller read from this answer: an answer that does not read as
/// a view never reaches here, so the server writes no kind, stage or
/// frozen of its own guessing (rule 4, the beta boss's F4 of 2026-11-26).
pub(super) fn with_stage(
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

/// A person's press on ticket `n`, made now through industry's own press
/// route, in a task of its own so a closed page cannot cut it short. The
/// sentence said, and the ticket's view after it.
pub(super) async fn press(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    n: u64,
    act: &PressAsk,
    here: Option<&str>,
) -> Result<Done, Response<Out>> {
    let r = press_sent(app, who, factory, n, act, here).await;
    if !app.experimental() {
        return r;
    }
    // The press as sent and what came of it, for the debug output (D17).
    let (answer, refused, back) = match r {
        Ok(ok) => ("accepted".to_owned(), None, Ok(ok)),
        Err(refused) => {
            let (parts, body) = refused.into_parts();
            let bytes = body
                .collect()
                .await
                .map(|b| b.to_bytes())
                .unwrap_or_default();
            let said = serde_json::from_slice::<Value>(&bytes).unwrap_or_default();
            (
                format!("refused ({})", parts.status.as_u16()),
                said.get("error")
                    .and_then(|e| Refused::of_json(e.to_string())),
                Err(Response::from_parts(parts, super::body(bytes))),
            )
        }
    };
    let about = ticket_chat(app, &who.login, factory, n);
    if let Some(cid) = here.map(str::to_owned).or(about) {
        let sent = RecordData::Sent(Sent {
            n,
            press: act.whole.clone(),
            answer,
            refused,
        });
        let kept = app.stores.record(&who.login, &cid, app.now(), &sent);
        app.unkept(&cid, "the record of a press sent", kept);
    }
    back
}

async fn press_sent(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    n: u64,
    act: &PressAsk,
    here: Option<&str>,
) -> Result<Done, Response<Out>> {
    let Some(press_kind) = act.kind else {
        return Err(error(StatusCode::BAD_REQUEST, NOT_A_PRESS));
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
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    &format!(
                        "A reply to the planner is 1 to {} characters.",
                        decide::blueprint::REPLY_MAX
                    ),
                ));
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
        return Err(app.down(who, d));
    }
    if frozen_press {
        match app.ticket(factory, n) {
            Some(t) if t.frozen => {
                return Err(error(
                    StatusCode::CONFLICT,
                    &format!(
                        "#{n} is frozen while {}. Work in progress is never pulled from the production line.",
                        decide::state::frozen_while(&t.kind)
                    ),
                ));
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
        .map_err(|_| error(StatusCode::BAD_GATEWAY, super::DOWN))?
        .map_err(|f| match f {
            f if answering => answer_refused(app, who, factory, n, f),
            f => press_refused(app, who, f),
        })?;
    let said = match (press_kind, choice.as_deref()) {
        (PressKind::Answer, Some(c)) => format!("@{} answered {c} on #{n}", who.login),
        (PressKind::Reply, _) => format!("@{} replied to the planner on #{n}", who.login),
        _ => format!(
            "@{} pressed {} on #{n}",
            who.login,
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
) -> Result<Press, Response<Out>> {
    let on = On {
        session: &who.industry,
        factory,
    };
    let view = match app.industry.ticket(on, n).await.and_then(Ticket::read) {
        Ok(v) => v.read,
        Err(Fail::Down(d)) => return Err(app.down(who, d)),
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            return Err(error(
                StatusCode::NOT_FOUND,
                decide::text::NO_SUCH_OPEN_TICKET,
            ));
        }
        Err(_) => return Err(error(StatusCode::BAD_GATEWAY, super::DOWN)),
    };
    let choice = label.and_then(|l| view.question.as_ref()?.choice_of(l));
    let Some(choice) = choice else {
        return Err(error(StatusCode::CONFLICT, NOT_OFFERED));
    };
    Ok(Press::Answer(AnswerAsk {
        choice,
        by: who.login.clone(),
    }))
}

/// Industry's no to an answer. A 400 is Obeya's to say. When the factory
/// did not say in time, or the connection was lost after the answer went
/// out, it may be recorded: no note and no waiting line, the ticket's pages
/// read it again, and nothing says to try again.
fn answer_refused(app: &App, who: &Who, factory: &str, n: u64, f: Fail) -> Response<Out> {
    match f {
        Fail::Down(Down::Unheard) => may_be_sent(app, factory, n),
        Fail::Refused(r) if r.why == Why::Late => may_be_sent(app, factory, n),
        Fail::Refused(r) if r.why == Why::Invalid => error(StatusCode::CONFLICT, NOT_SENT),
        f => press_refused(app, who, f),
    }
}

fn may_be_sent(app: &App, factory: &str, n: u64) -> Response<Out> {
    ticket_changed(app, factory, n);
    error(StatusCode::GATEWAY_TIMEOUT, MAY_BE_SENT)
}

/// Tells the factory's pages that ticket `n` may have changed.
fn ticket_changed(app: &App, factory: &str, n: u64) {
    app.hub.to_factory(factory, News::TicketChanged { n });
}

/// A person's close of ticket `n` (D15), from the page's own dialog only,
/// which asked first: never from a helper's line. It goes out held to
/// industry's shape, as the person. Industry's sentence, in Obeya's words,
/// and the ticket's view after it.
pub(super) async fn close(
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
        .map_err(|_| error(StatusCode::BAD_GATEWAY, super::DOWN))?
        .map_err(|f| press_refused(app, who, f))?;
    pressed(
        app,
        who,
        factory,
        n,
        (
            &format!("@{} closed #{n} as {words}", who.login),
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
fn press_refused(app: &App, who: &Who, f: Fail) -> Response<Out> {
    match f {
        Fail::Down(d) => app.down(who, d),
        Fail::Refused(r) => match r.why {
            Why::Invalid | Why::Forbidden | Why::Conflict => error(
                StatusCode::CONFLICT,
                &r.sentence_or("That press is not allowed now."),
            ),
            Why::Missing => error(StatusCode::NOT_FOUND, decide::text::NO_SUCH_OPEN_TICKET),
            _ => error(StatusCode::BAD_GATEWAY, super::DOWN),
        },
        Fail::Unreadable => error(StatusCode::BAD_GATEWAY, super::DOWN),
    }
}

/// The frozen gate's no when the fresh list does not hold the ticket: its
/// frozen state cannot be read, so nothing a frozen ticket refuses runs
/// (#440).
fn frozen_state_missing(n: u64) -> Response<Out> {
    error(
        StatusCode::CONFLICT,
        &format!(
            "#{n} is not in the factory's list of open tickets, so Obeya cannot tell whether it is frozen."
        ),
    )
}

/// The frozen gate's no when the factory could not read the ticket on its
/// list: its state shown is last known, not current, so the gate fails
/// closed (#440).
fn frozen_state_unread(n: u64) -> Response<Out> {
    error(
        StatusCode::CONFLICT,
        &format!(
            "#{n}'s state could not be read just now, so Obeya cannot tell whether it is frozen."
        ),
    )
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
    let about = ticket_chat(app, &who.login, factory, n);
    let mut chats: Vec<String> = about.into_iter().collect();
    if let Some(h) = here
        && !chats.iter().any(|c| c == h)
    {
        chats.push(h.to_owned());
    }
    for c in chats {
        let kept = app.append(&who.login, factory, &c, Speaker::Note, said, data.clone());
        app.unkept(&c, "the note of a press", kept);
        if let Some(w) = &waits {
            note(app, &who.login, factory, &c, w);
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
        return Err(frozen_state_missing(n));
    };
    if t.frozen {
        return Err(error(
            StatusCode::CONFLICT,
            &decide::text::text_frozen(n, &t.kind),
        ));
    }
    if t.unread {
        return Err(frozen_state_unread(n));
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
        .map_err(|_| error(StatusCode::BAD_GATEWAY, super::DOWN))?;
    match added {
        Ok(_) => {}
        Err(Fail::Down(d)) => return Err(app.down(who, d)),
        Err(Fail::Refused(r)) if matches!(r.why, Why::Invalid | Why::Forbidden | Why::Conflict) => {
            return Err(error(
                StatusCode::CONFLICT,
                &r.sentence_or("The ticket's text cannot be changed now."),
            ));
        }
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            return Err(error(
                StatusCode::NOT_FOUND,
                decide::text::NO_SUCH_OPEN_TICKET,
            ));
        }
        Err(Fail::Refused(_) | Fail::Unreadable) => {
            return Err(error(StatusCode::BAD_GATEWAY, super::DOWN));
        }
    }
    let said = format!("@{} added a point to #{n}'s text", who.login);
    let mut chats = vec![cid.to_owned()];
    if let Some(c) = ticket_chat(app, &who.login, factory, n)
        && c != cid
    {
        chats.push(c);
    }
    for c in chats {
        note(app, &who.login, factory, &c, &said);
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
        app.update_line(&who.login, factory, cid, &l);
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
        return Err(frozen_state_missing(n));
    };
    if t.frozen {
        return Err(error(
            StatusCode::CONFLICT,
            &decide::text::text_frozen(n, &t.kind),
        ));
    }
    if t.unread {
        return Err(frozen_state_unread(n));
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
            return Err(error(StatusCode::BAD_GATEWAY, super::DOWN));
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
        .map_err(|_| error(StatusCode::BAD_GATEWAY, super::DOWN))?;
    match changed {
        Ok(_) => {}
        Err(Fail::Down(d)) => return Err(app.down(who, d)),
        Err(Fail::Refused(r)) if r.why == Why::Forbidden => {
            return Err(error(StatusCode::FORBIDDEN, &decide::text::not_yours(n)));
        }
        Err(Fail::Refused(r)) if matches!(r.why, Why::Invalid | Why::Conflict) => {
            return Err(error(
                StatusCode::CONFLICT,
                &r.sentence_or("The ticket's text cannot be changed now."),
            ));
        }
        Err(Fail::Refused(r)) if r.why == Why::Missing => {
            return Err(error(
                StatusCode::NOT_FOUND,
                decide::text::NO_SUCH_OPEN_TICKET,
            ));
        }
        Err(Fail::Refused(_) | Fail::Unreadable) => {
            return Err(error(StatusCode::BAD_GATEWAY, super::DOWN));
        }
    }
    mark(EditState::Made);
    let said = format!("@{} changed #{n}'s text", who.login);
    let mut chats = vec![cid.to_owned()];
    if let Some(c) = ticket_chat(app, &who.login, factory, n)
        && c != cid
    {
        chats.push(c);
    }
    for c in chats {
        note(app, &who.login, factory, &c, &said);
    }
    app.hub.to_factory(factory, News::TicketChanged { n });
    Ok(())
}

/// The chat about ticket `n`, if the person has one. One that cannot be read,
/// or a store that cannot be opened, is logged and read as none: the note it
/// would get is not the answer.
fn ticket_chat(app: &App, login: &str, factory: &str, n: u64) -> Option<String> {
    let about = app.stores.chat_about(login, factory, n);
    match about {
        Ok(c) => c.map(|c| c.cid),
        Err(e) => {
            eprintln!("tehas-obeya: a chat about #{n}: {e}");
            None
        }
    }
}

/// What a press on a choice says when the choice is not open.
pub(super) const CLOSED: &str = "That choice is no longer open.";

/// The choice `choice` in line `seq` is one the line offers and may be
/// pressed, whether or not it is chosen yet: that is the claim's to say.
pub(super) fn choosable(
    app: &App,
    login: &str,
    cid: &str,
    seq: u64,
    choice: &str,
) -> Result<(), Response<Out>> {
    let gone = || error(StatusCode::CONFLICT, CLOSED);
    let line = app
        .stores
        .line(login, cid, seq)
        .map_err(|_| store_failed())?
        .ok_or_else(gone)?;
    let it = line
        .data
        .choices
        .and_then(|c| c.items.into_iter().find(|i| i.id == choice))
        .ok_or_else(gone)?;
    if !it.enabled {
        let why = it.why.as_deref().unwrap_or("That choice is not open now.");
        return Err(error(StatusCode::CONFLICT, why));
    }
    Ok(())
}

/// What the person chose in `line`, claimed and marked chosen already,
/// done: a reply goes to the helper, a press is made, a move is asked of
/// industry. Where the page goes next, if anywhere.
pub(super) async fn choose(
    app: &Arc<App>,
    who: &Who,
    factory: &str,
    cid: &str,
    line: Line,
    choice: &str,
) -> Result<Option<Go>, Response<Out>> {
    let login = who.login.as_str();
    // Fail closed, as before: a person whose store cannot be opened is
    // refused here, whatever the choice would go on to ask.
    let Ok(..) = app.stores.own(login) else {
        return Err(error(StatusCode::BAD_GATEWAY, super::DOWN));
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
    app.send_line(login, factory, cid, &line);
    let mut go = None;
    match action {
        Action::Press { n, act } => {
            press(app, who, factory, n, &PressAsk::from(&act), Some(cid)).await?;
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
                Err(Fail::Refused(r)) if r.why == Why::Conflict => {
                    return Err(error(
                        StatusCode::CONFLICT,
                        &r.sentence_or("That move is not allowed now."),
                    ));
                }
                Err(Fail::Refused(_)) => return Err(error(StatusCode::BAD_GATEWAY, super::DOWN)),
            }
            let place = match Slot::of(&to) {
                Some(Slot::Backlog) => "the backlog".to_owned(),
                Some(Slot::Current) => "the current release, as a patch".to_owned(),
                Some(Slot::Next) | None => format!("the {to} release"),
            };
            note(
                app,
                login,
                factory,
                cid,
                &format!("@{login} moved #{n} to {place}"),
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
                .chat(login, factory, other)
                .map_err(|_| store_failed())?;
            let here = app
                .stores
                .chat(login, factory, cid)
                .map_err(|_| store_failed())?;
            let (Some(there), Some(here)) = (there, here) else {
                return Err(gone());
            };
            let moved = match seq {
                Some(s) => app.stores.line(login, cid, s).map_err(|_| store_failed())?,
                None => None,
            }
            .map(|l| l.text)
            .unwrap_or_default();
            note(
                app,
                login,
                factory,
                cid,
                &format!("Continued in {} #{}", there.helper, there.cid),
            );
            note(
                app,
                login,
                factory,
                other,
                &format!("Continued here from {} #{}", here.helper, here.cid),
            );
            if !moved.is_empty() {
                app.append(
                    login,
                    factory,
                    other,
                    Speaker::Person,
                    &moved,
                    LineData::default(),
                )
                .map_err(|_| store_failed())?;
            }
            let app2 = Arc::clone(app);
            let (l, f, c) = (login.to_owned(), factory.to_owned(), other.to_owned());
            let delay = app.delay();
            app.work(login, factory, other, async move {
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
            let (l, f, c) = (login.to_owned(), factory.to_owned(), cid.to_owned());
            let delay = app.delay();
            app.work(login, factory, cid, async move {
                tokio::time::sleep(delay).await;
                turn::run(app2, l, f, c, Mode::Message).await
            });
        }
        Action::Sendto { cid: other, seq } => {
            let other = other.as_str();
            let Some(there) = app
                .stores
                .chat(login, factory, other)
                .map_err(|_| store_failed())?
            else {
                return Err(gone());
            };
            let here = app
                .stores
                .chat(login, factory, cid)
                .map_err(|_| store_failed())?;
            let text = app
                .stores
                .line(login, cid, seq)
                .map_err(|_| store_failed())?
                .map(|l| l.text)
                .unwrap_or_default();
            let from = here
                .map(|h| format!("{} #{}", h.helper, h.cid))
                .unwrap_or_default();
            note(
                app,
                login,
                factory,
                other,
                &format!("@{login} sent a message here from {from}"),
            );
            if !text.is_empty() {
                app.append(
                    login,
                    factory,
                    other,
                    Speaker::Person,
                    &text,
                    LineData::default(),
                )
                .map_err(|_| store_failed())?;
            }
            let mark = app.stores.set_unread(login, other, Some("a message"));
            app.unkept(other, "the unread mark of a message sent", mark);
            app.send_chat(login, factory, other);
            let n = there.ticket;
            note(
                app,
                login,
                factory,
                cid,
                &format!("Sent to the #{} chat", n.unwrap_or(0)),
            );
        }
        Action::Share { name } => {
            let name = name.as_str();
            let own = app
                .stores
                .commands(login, factory)
                .map_err(|_| store_failed())?;
            if let Some(mut c) = own.into_iter().find(|c| c.name == name) {
                // Said to be shared only once it is: the team's copy
                // first, then the person's own mark of it.
                app.stores
                    .share_command(factory, name, login, Some(&c.text), app.now())
                    .map_err(|_| store_failed())?;
                c.shared = true;
                app.stores
                    .save_command(login, factory, &c, app.now())
                    .map_err(|_| store_failed())?;
                note(
                    app,
                    login,
                    factory,
                    cid,
                    &format!("@{login} shared /{name}"),
                );
            }
        }
        Action::Reply => {
            // A choice a shaped turn offered is its words: shaped too (D14).
            let said = LineData {
                shaped: line.data.shaped.clone(),
                ..LineData::default()
            };
            app.append(login, factory, cid, Speaker::Person, &label, said)
                .map_err(|_| store_failed())?;
            let app2 = Arc::clone(app);
            let (l, f, c) = (login.to_owned(), factory.to_owned(), cid.to_owned());
            let delay = app.delay();
            app.work(login, factory, cid, async move {
                tokio::time::sleep(delay).await;
                turn::run(app2, l, f, c, Mode::Message).await
            });
        }
    }
    app.send_needs(login, factory);
    Ok(go)
}

/// The chats about ticket `n`. A notice goes only where the store says it
/// goes: one that cannot be read reaches no chat, and the failure is logged.
fn watchers(app: &App, factory: &str, n: u64) -> Vec<(String, String)> {
    app.stores.watchers(factory, n).unwrap_or_else(|e| {
        eprintln!("tehas-obeya: watchers: {e}");
        Vec::new()
    })
}

/// The login of a file key; one that cannot be read is logged.
fn login_of(app: &App, key: &str) -> Option<String> {
    app.stores.login_of(key).unwrap_or_else(|e| {
        eprintln!("tehas-obeya: people: {e}");
        None
    })
}

/// Each chat about ticket `n`, once each: the person's login, the chat's
/// id, and whether it is the ticket's own chat.
fn chats_about(app: &App, factory: &str, n: u64) -> Vec<(String, String, bool)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (key, cid) in watchers(app, factory, n) {
        if !seen.insert((key.clone(), cid.clone())) {
            continue;
        }
        let Some(login) = login_of(app, &key) else {
            continue;
        };
        let chat = match app.stores.chat(&login, factory, &cid) {
            Ok(Some(chat)) => chat,
            Ok(None) => continue,
            // Logged and not told, never read as a chat that is gone.
            Err(e) => {
                eprintln!("tehas-obeya: a chat about #{n}: {e}");
                continue;
            }
        };
        let direct = chat.kind == ChatKind::Ticket && chat.ticket == Some(n);
        out.push((login, cid, direct));
    }
    out
}

/// What a status line says in a chat: a chat that is not the ticket's own
/// names its title first.
fn headed(direct: bool, title: &str, said: String) -> String {
    if direct || title.is_empty() {
        said
    } else {
        format!("{title}: {said}")
    }
}

/// A status line in one of `login`'s chats, which comes to the top, marked
/// unread with `unread`. False when it could not be kept.
fn tell_status(
    app: &App,
    factory: &str,
    at: (&str, &str),
    text: &str,
    status: Status,
    unread: &str,
) -> bool {
    let (login, cid) = at;
    let data = LineData {
        status: Some(status),
        ..LineData::default()
    };
    if app
        .append(login, factory, cid, Speaker::Status, text, data)
        .is_err()
    {
        return false;
    }
    app.unkept(
        cid,
        "its unread mark",
        app.stores.set_unread(login, cid, Some(unread)),
    );
    app.send_chat(login, factory, cid);
    app.send_needs(login, factory);
    true
}

/// Ticket `n` moved from `from` to `to`: a status line in each chat about
/// it, which comes to the top, marked unread. A ticket ready to merge says
/// where to try it, when its preview is up (A22). A ticket chat with
/// requests kept while it was frozen gets them answered.
pub(super) fn status_change(app: &Arc<App>, factory: &str, n: u64, from: &str, to: &str) {
    let by = if app.pressed_lately(factory, n) {
        "person"
    } else {
        "factory"
    };
    let ticket = app.ticket(factory, n);
    let title = ticket.as_ref().map(|t| t.title.clone()).unwrap_or_default();
    // The factory's own words for where it stands now, beside Obeya's stage.
    let says = ticket
        .as_ref()
        .filter(|t| t.kind == to)
        .map(|t| t.says.clone())
        .filter(|s| !s.trim().is_empty());
    let link = ticket
        .and_then(|t| t.try_it)
        .filter(|_| decide::state::is_ready(to));
    for (login, cid, direct) in chats_about(app, factory, n) {
        let said = if decide::state::is_ready(to) {
            news::ready_said(n, link.as_ref())
        } else {
            decide::state::said(to, n, &login)
        };
        let status = Status {
            n,
            from: decide::state::stage(from),
            to: decide::state::stage(to),
            by: by.to_owned(),
            from_name: decide::state::stage_name(from).into_owned(),
            to_name: decide::state::stage_name(to).into_owned(),
            says: says.clone(),
            try_it: link.clone(),
            preview_up: None,
        };
        let text = headed(direct, &title, said);
        let at = (login.as_str(), cid.as_str());
        if !tell_status(
            app,
            factory,
            at,
            &text,
            status,
            &decide::state::stage_name(to),
        ) {
            continue;
        }
        // Still frozen through its epic: the epic's last work to end
        // answers its kept lines, below.
        if direct
            && decide::state::own_frozen(from)
            && !decide::state::own_frozen(to)
            && app.ticket(factory, n).is_none_or(|t| !t.frozen)
        {
            catch_up(app, factory, (&login, &cid));
        }
    }
    // The work on `n` ended, so its epic's other tickets may be free too:
    // their kept lines are answered once nothing of the epic is frozen.
    if decide::state::own_frozen(from) && !decide::state::own_frozen(to) {
        let epic = app
            .ticket(factory, n)
            .and_then(|t| t.epic.or(t.is_epic.then_some(t.n)));
        if let Some(e) = epic {
            let mut group = vec![e];
            group.extend(app.ticket(factory, e).map(|t| t.parts).unwrap_or_default());
            for k in group.into_iter().filter(|k| *k != n) {
                if app.ticket(factory, k).is_none_or(|t| t.frozen) {
                    continue;
                }
                for (login, cid, direct) in chats_about(app, factory, k) {
                    if direct {
                        catch_up(app, factory, (&login, &cid));
                    }
                }
            }
        }
    }
}

/// The lines kept in a chat while its ticket was frozen, answered together
/// by one turn, once the ticket is no longer frozen.
fn catch_up(app: &Arc<App>, factory: &str, at: (&str, &str)) {
    let (login, cid) = at;
    let lines = match app.stores.lines(login, cid) {
        Ok(lines) => lines,
        Err(e) => {
            eprintln!("tehas-obeya: what was kept for later: {e}");
            return;
        }
    };
    let kept: Vec<Line> = lines
        .into_iter()
        .filter(|l| l.data.queued == Some(Queued::Waiting))
        .collect();
    if kept.is_empty() {
        return;
    }
    let texts: Vec<String> = kept.iter().map(|l| l.text.clone()).collect();
    for mut l in kept {
        l.data.queued = Some(Queued::Answered);
        app.update_line(login, factory, cid, &l);
    }
    let app2 = Arc::clone(app);
    let (l, f, c) = (login.to_owned(), factory.to_owned(), cid.to_owned());
    let delay = app.delay();
    app.work(login, factory, cid, async move {
        tokio::time::sleep(delay).await;
        turn::run(app2, l, f, c, Mode::CatchUp(texts)).await
    });
}

/// Ticket `n` stayed ready to merge and its preview came up, or moved to a
/// new address: a line in each chat about it that was not told this
/// address since the ticket became ready (A22).
pub(super) fn preview_up(app: &Arc<App>, factory: &str, n: u64, link: &decide::tickets::TryIt) {
    let title = app.ticket(factory, n).map(|t| t.title).unwrap_or_default();
    for (login, cid, direct) in chats_about(app, factory, n) {
        // Lines that cannot be read are logged and not told: read as none,
        // the address would be told again.
        let lines = match app.stores.lines(&login, &cid) {
            Ok(lines) => lines,
            Err(e) => {
                eprintln!("tehas-obeya: a chat about #{n}: {e}");
                continue;
            }
        };
        let lines: Vec<Status> = lines
            .into_iter()
            .filter(|l| l.who == Speaker::Status)
            .filter_map(|l| l.data.status)
            .collect();
        let told: Vec<news::Told> = lines
            .iter()
            .map(|s| news::Told {
                n: s.n,
                url: s.try_it.as_ref().map(|t| t.url.as_str()),
                preview_up: s.preview_up == Some(true),
            })
            .collect();
        if !news::tell_try(link, &news::told_since_ready(&told, n)) {
            continue;
        }
        let review = Some(Stage::Review);
        let data = Status {
            n,
            from: review,
            to: review,
            by: "factory".to_owned(),
            from_name: Stage::Review.name().to_owned(),
            to_name: Stage::Review.name().to_owned(),
            says: None,
            try_it: Some(link.clone()),
            preview_up: Some(true),
        };
        let text = headed(direct, &title, news::ready_said(n, Some(link)));
        let at = (login.as_str(), cid.as_str());
        tell_status(app, factory, at, &text, data, Stage::Review.name());
    }
}

/// What the hints that every person's stream carries have had told, so
/// each is told once (the blind review's finding A). Its hold also makes a
/// millwright note's check and its write one step.
#[derive(Default)]
pub(super) struct Told {
    /// The refills told, by factory, the newest last.
    refills: HashMap<String, VecDeque<RefillHint>>,
}

/// How many of a factory's refills are kept in [`Told`]. Each comes once a
/// completed release (B4), and each person's stream carries it within
/// moments of the others, so a few are plenty.
const REFILLS_KEPT: usize = 16;

impl Told {
    /// Whether refill `r` of `factory` is not yet told; it counts as told
    /// from now on.
    fn first(&mut self, factory: &str, r: &RefillHint) -> bool {
        let kept = self.refills.entry(factory.to_owned()).or_default();
        if kept.contains(r) {
            return false;
        }
        if kept.len() == REFILLS_KEPT {
            kept.pop_front();
        }
        kept.push_back(r.clone());
        true
    }
}

/// The next release was filled from the backlog: a note in the chats about
/// the tickets that moved. The pages hear it as those chats' lines (D27).
/// Industry sends it on every person's stream, and the first to hear it
/// tells every chat, whoever's it is (A10).
fn refill(app: &Arc<App>, factory: &str, r: &RefillHint) {
    let RefillHint { release, tickets } = r;
    if tickets.is_empty() {
        return;
    }
    if !app
        .told
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .first(factory, r)
    {
        return;
    }
    let named: Vec<String> = tickets.iter().map(|n| format!("#{n}")).collect();
    let text = format!(
        "The next release{} was filled from the backlog with {}, since nobody had chosen tickets for it.",
        if release.is_empty() {
            String::new()
        } else {
            format!(", {release},")
        },
        decide::filing::listed(&named)
    );
    let mut told = BTreeSet::new();
    for n in tickets {
        for (key, cid) in watchers(app, factory, *n) {
            if !told.insert((key.clone(), cid.clone())) {
                continue;
            }
            if let Some(login) = login_of(app, &key) {
                note(app, &login, factory, &cid, &text);
            }
        }
    }
}

/// One hint from industry, acted on. False when the session is over.
async fn hint(app: &Arc<App>, factory: &str, login: &str, session: &str, h: Hint) -> bool {
    match h {
        Hint::Tickets | Hint::Queue => {
            if let Err(Down::SignIn) = app.refresh(factory, session).await {
                return false;
            }
        }
        Hint::Releases => app.hub.to_factory(factory, News::ReleasesChanged),
        // A hint only names what its data read as, in the adapter: a
        // ticket event whose data did not read never became this hint.
        Hint::Ticket(n) => {
            app.hub.to_factory(factory, News::TicketChanged { n });
            millwright_round(app, factory, session, n).await;
            if let Err(Down::SignIn) = app.refresh(factory, session).await {
                return false;
            }
        }
        Hint::Refill(r) => refill(app, factory, &r),
        Hint::SignedOut => return false,
        // To the person's own pages, as each person's stream from industry
        // carries it once: to the factory's it would come once a person.
        Hint::Factory { name, envelope } => {
            app.hub
                .to_person(login, factory, News::Factory { name, envelope });
        }
        // A kind Obeya does not act on is passed over.
        Hint::Other => {}
    }
    true
}

/// How long the upstream waits between its checks that the person still
/// has a page open: on its own time while a stream is open, and after each
/// thing the adapter says while none is.
const KEEPALIVE: Duration = Duration::from_secs(15);

/// Why `upstream` ended.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ended {
    /// No page of the person listens.
    Idle,
    /// No session was left to ask as. `App::upstream` looks again, and
    /// tells the pages only if there is still none.
    SignedOut,
    /// For good: the person may no longer read the factory.
    NotReader,
}

/// Industry's stream for one factory and person, while the person has a
/// page open: each hint read again and passed on. The stream itself is
/// kept up by the industry adapter (`obeya_port::industry::Stream`, R6):
/// it is asked again after the adapter's waits while industry cannot be
/// reached, and the person's pages are told of the stream going out of
/// reach before the first wait, once an ask has gone unanswered for the
/// adapter's hang, or once connections that each dropped before the
/// steady time have gone on for it, and of its coming back once one has
/// stayed open for the steady time: back is told only then, never as
/// this ends. It says only why it ended, to `App::upstream`, and tells no
/// page to sign in.
pub(super) async fn upstream(app: &Arc<App>, factory: &str, login: &str) -> Ended {
    let asker = Arc::new(Asking {
        app: Arc::clone(app),
        login: login.to_owned(),
    });
    let mut feed = app.stream.keep(asker, factory).await;
    loop {
        let event = loop {
            tokio::select! {
                e = feed.link.recv() => break e,
                () = tokio::time::sleep(KEEPALIVE) => {
                    if app.hub.listening(login) == 0 {
                        return Ended::Idle;
                    }
                }
            }
        };
        // `Nobody`, `Refused` and an open each get one word that ends
        // them, sent below and nowhere else, or the upstream ends.
        let word = match event {
            // The adapter asks no more without one of the reasons below,
            // which cannot happen while this is held.
            None => return Ended::Idle,
            Some(Link::Out) => {
                app.reach(factory, login, false);
                continue;
            }
            Some(Link::Back) => {
                app.reach(factory, login, true);
                continue;
            }
            Some(Link::NotReader) => return not_reader(app, login, factory),
            Some(Link::Nobody) => nobody(app, login),
            Some(Link::Refused { asked }) => refused(app, login, &asked),
            Some(Link::Opened { hints, asked }) => {
                read_open(app, factory, login, &mut feed, hints, &asked).await
            }
        };
        match word {
            Ok(word) => {
                let _ = feed.said.send(word).await;
            }
            Err(ended) => return ended,
        }
    }
}

/// Who the person's stream is asked as: this login's session and no one
/// else's, while a page of theirs listens.
struct Asking {
    app: Arc<App>,
    login: String,
}

impl Asker for Asking {
    fn session(&self) -> Option<String> {
        wanted(&self.app, &self.login).ok()
    }
}

/// The session to ask as while the person has a page open, else why the
/// upstream ends. The asker, the answer when it gave nobody and the check
/// before each hint all look here. So the first two differ only when a
/// page or a session came or went between them.
fn wanted(app: &App, login: &str) -> Result<String, Ended> {
    if app.hub.listening(login) == 0 {
        return Err(Ended::Idle);
    }
    app.session_of(login).ok_or(Ended::SignedOut)
}

/// The asker gave nobody to ask as: why the upstream ends, or the word to
/// ask again when someone has signed in since.
fn nobody(app: &App, login: &str) -> Result<Said, Ended> {
    wanted(app, login).map(|_| Said::Again)
}

/// Industry said the session `asked` is over, whichever way it did: it
/// ends alone. The upstream ends only when there is no other session to
/// ask as; else the word is to ask again. If industry has ended the whole
/// person, that ask is refused too, and comes here.
///
/// This cannot go on for ever: each word to ask again has ended a session,
/// and only a sign-in makes another. The fixture's session is always the
/// same and never ends, so one that is still `asked` is no other.
fn refused(app: &App, login: &str, asked: &str) -> Result<Said, Ended> {
    app.sessions.end_industry(asked);
    match app.session_of(login) {
        Some(now) if now != asked => Ok(Said::Again),
        _ => Err(Ended::SignedOut),
    }
}

/// One open of the stream, asked as `asked`, read until it ends: the one
/// word that ends it, or why the upstream does.
///
/// With nobody signed in any more, nothing of it is read. Each hint is
/// acted on only while the person has a page open and a live session.
/// Another session being the person's now does not show that `asked` is
/// over: with two browsers, `session_of` follows the one used last. So the
/// open stays as `asked`, even with another session live, until industry
/// refuses `asked` or the open ends.
async fn read_open(
    app: &Arc<App>,
    factory: &str,
    login: &str,
    feed: &mut Feed,
    mut hints: mpsc::Receiver<Hint>,
    asked: &str,
) -> Result<Said, Ended> {
    if app.session_of(login).is_none() {
        return Err(Ended::SignedOut);
    }
    if let Err(Down::SignIn) = app.refresh(factory, asked).await {
        return refused(app, login, asked);
    }
    // The adapter counts this open from here: from when the read after it
    // is done, not from before it (OB-98).
    let _ = feed.said.send(Said::Read).await;
    // Its own time: nothing said in the open puts it off.
    let mut pages = tokio::time::interval_at(Instant::now() + KEEPALIVE, KEEPALIVE);
    pages.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            biased;
            // A word of the stream first, as the steady time was polled
            // first: it is told before a hint.
            e = feed.link.recv() => match e {
                Some(Link::Out) => app.reach(factory, login, false),
                Some(Link::Back) => app.reach(factory, login, true),
                Some(Link::NotReader) => return Err(not_reader(app, login, factory)),
                // Nothing is asked until the word that ends this open.
                Some(Link::Opened { .. } | Link::Refused { .. } | Link::Nobody) | None => {
                    return Err(Ended::Idle);
                }
            },
            // Then the pages, before a hint that is ready.
            _ = pages.tick() => {
                if app.hub.listening(login) == 0 {
                    return Err(Ended::Idle);
                }
            }
            h = hints.recv() => match h {
                // The open died as its reader saw it, its last hint read:
                // the adapter's policy counts the run of short ones here.
                None => return Ok(Said::Gone),
                Some(h) => {
                    wanted(app, login)?;
                    if !hint(app, factory, login, asked, h).await {
                        return refused(app, login, asked);
                    }
                }
            },
        }
    }
}

/// The person may no longer read the factory: nothing more of it is
/// passed on, and their pages find out on their next read. Each page of
/// theirs asks industry again on its next connect, and is refused there,
/// rather than let in from a kept standing to start the next upstream and
/// be refused again.
fn not_reader(app: &App, login: &str, factory: &str) -> Ended {
    app.sessions.forget_standing_of(login, factory);
    Ended::NotReader
}

/// What the helper says once a draft is filed: where the tickets are, and
/// a blueprint to ask for.
pub(super) fn filed(
    app: &Arc<App>,
    login: &str,
    factory: &str,
    cid: &str,
    filing: decide::filing::Filing<'_>,
    slot: Option<Slot>,
    release: &str,
) {
    let app2 = Arc::clone(app);
    let (login2, factory2, cid2) = (login.to_owned(), factory.to_owned(), cid.to_owned());
    let subs = filing.subs.to_vec();
    let (number, epic) = (filing.number, filing.epic);
    let release = release.to_owned();
    let delay = app.delay();
    app.work(login, factory, cid, async move {
        tokio::time::sleep(delay).await;
        let filing = decide::filing::Filing {
            number,
            subs: &subs,
            epic,
        };
        helper(
            &app2,
            &login2,
            &factory2,
            &cid2,
            &filing.said(),
            vec![],
            false,
        );
        let title = epic
            .and_then(|e| app2.ticket(&factory2, e))
            .map(|t| t.title);
        let where_ = filing.place(slot, &release, title.as_deref());
        let plan = Action::Press {
            n: filing.first(),
            act: Act::of(PressKind::Plan.word()),
        };
        helper(
            &app2,
            &login2,
            &factory2,
            &cid2,
            &where_,
            vec![("Ask for a blueprint", plan)],
            true,
        );
        false
    });
}
