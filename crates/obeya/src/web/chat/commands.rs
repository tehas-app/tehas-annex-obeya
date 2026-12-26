//! Obeya's answers in a chat by its own rules (commands, chat mentions, a
//! better chat), the helper's turn otherwise, the helper's lines, the ask
//! about a chat's kind, and what the helper says once a draft is filed.

use std::sync::Arc;

use super::super::App;
use super::note;
use crate::tools::{self, NOT_SHARED};
use crate::turn::{self, Mode};
use obeya_core::answers::{self, Board, ReleasesAnswer};
use obeya_core::asks::PressKind;
use obeya_core::decide;
use obeya_core::decide::releases::Slot;
use obeya_port::industry::On;
use obeya_port::store::{
    Act, Action, Chat, ChatKind, Choice, Choices, Command, Line, LineData, Owner, Speaker,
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
pub(in super::super) const START: &str = "Start a new ticket";

/// A helper line with choices: a question (`offer` false) or buttons that
/// may be left (`offer` true).
fn helper(
    app: &App,
    owner: &Owner,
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
    let said = app.append(owner, factory, cid, Speaker::Helper, text, data);
    app.unkept(cid, "a helper's line", said);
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
fn ask_kind(app: &App, owner: &Owner, factory: &str, cid: &str) -> bool {
    helper(
        app,
        owner,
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
pub(in super::super) async fn respond(
    app: Arc<App>,
    owner: Owner,
    factory: String,
    cid: String,
    seq: u64,
    text: String,
) -> bool {
    tokio::time::sleep(app.delay()).await;
    let chat = match app.stores.chat(&owner, &factory, &cid) {
        Ok(Some(chat)) => chat,
        Ok(None) => return false,
        Err(_) => {
            helper(&app, &owner, &factory, &cid, CHATS_UNREAD, vec![], false);
            return false;
        }
    };
    let text = text.trim().to_owned();
    if chat.kind == ChatKind::Wizard && text == START {
        return ask_kind(&app, &owner, &factory, &cid);
    }
    if let Some((name, arg)) = decide::commands::command_of(&text) {
        return command(&app, &owner, &factory, &cid, name, arg).await;
    }
    let mut wrote = false;
    let mut own = Vec::new();
    for r in decide::refs::chat_refs(&text) {
        if r == cid {
            continue;
        }
        match app.stores.chat(&owner, &factory, &r) {
            Ok(Some(other)) => {
                note(
                    &app,
                    &owner,
                    &factory,
                    &other.cid,
                    &format!(
                        "Mentioned in {} #{} by @{}",
                        chat.helper,
                        cid,
                        owner.login()
                    ),
                );
                let mark = app.stores.set_unread(&owner, &other.cid, Some("mentioned"));
                app.unkept(&other.cid, "the unread mark of a mention", mark);
                app.send_chat(&owner, &factory, &other.cid);
                own.push(r);
            }
            Ok(None) => {
                helper(&app, &owner, &factory, &cid, NOT_SHARED, vec![], false);
                wrote = true;
            }
            Err(_) => {
                helper(&app, &owner, &factory, &cid, CHATS_UNREAD, vec![], false);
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
        match app.stores.chat_about(&owner, &factory, *n) {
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
            &owner,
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
            app.stores.lines(&owner, &cid),
            app.stores.chats(&owner, &factory),
        ) else {
            helper(&app, &owner, &factory, &cid, CHATS_UNREAD, vec![], false);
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
                && let Ok(Some(other)) = app.stores.chat(&owner, &factory, better)
            {
                let title = other
                    .title
                    .clone()
                    .unwrap_or_else(|| "a new chat".to_owned());
                helper(
                    &app,
                    &owner,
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
    turn::run(Arc::clone(&app), owner, factory, cid, Mode::Message).await
}

async fn command(
    app: &Arc<App>,
    owner: &Owner,
    factory: &str,
    cid: &str,
    name: &str,
    arg: &str,
) -> bool {
    let say = |text: &str| helper(app, owner, factory, cid, text, vec![], false);
    match name {
        "new" => return ask_kind(app, owner, factory, cid),
        "needs" => {
            let Some(needs) = app.needs(owner, factory) else {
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
        "status" => say(&status(app, owner, factory).await),
        "define" => match decide::commands::definition(arg) {
            Some((n, text)) if decide::commands::is_command_name(n) => {
                // The opening stays: a store that cannot be opened ends
                // the press quietly, as it did, before anything is said.
                let Ok(..) = app.stores.own(owner) else {
                    return false;
                };
                let c = Command {
                    name: n.to_owned(),
                    text: text.to_owned(),
                    by: Some(owner.login().to_owned()),
                    cid: Some(cid.to_owned()),
                    shared: false,
                    builtin: false,
                };
                let turn = app.command_presses.turn(owner).await;
                let is_kept = turn.is_some()
                    && app
                        .stores
                        .save_command(owner, factory, &c, app.now())
                        .is_ok();
                drop(turn);
                if !is_kept {
                    say("The command could not be saved just now. Try again soon.");
                    return false;
                }
                helper(
                    app,
                    owner,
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
            let Ok(..) = app.stores.own(owner) else {
                return false;
            };
            let Ok(own) = app.stores.commands(owner, factory) else {
                say(CHATS_UNREAD);
                return false;
            };
            let found = own.into_iter().find(|c| c.name == name).map(|c| {
                let src = if c.shared { "yours, shared" } else { "yours" };
                (c.text, src.to_owned())
            });
            let found = match found {
                Some(f) => Some(f),
                None => match app.stores.others_commands(owner, factory) {
                    Ok(others) => others
                        .into_iter()
                        .find(|c| c.name == name)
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
                owner,
                factory,
                cid,
                &format!("Ran /{name} ({src}): {text}"),
            );
            return turn::run(
                Arc::clone(app),
                owner.clone(),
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
async fn status(app: &Arc<App>, owner: &Owner, factory: &str) -> String {
    let unread = "How the next release stands could not be read just now.".to_owned();
    let Some(session) = app.session_of(owner) else {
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

/// What the helper says once a draft is filed: where the tickets are, and
/// a blueprint to ask for.
pub(in super::super) fn filed(
    app: &Arc<App>,
    owner: &Owner,
    factory: &str,
    cid: &str,
    filing: decide::filing::Filing<'_>,
    slot: Option<Slot>,
    release: &str,
) {
    let app2 = Arc::clone(app);
    let (owner2, factory2, cid2) = (owner.clone(), factory.to_owned(), cid.to_owned());
    let subs = filing.subs.to_vec();
    let (number, epic) = (filing.number, filing.epic);
    let release = release.to_owned();
    let delay = app.delay();
    app.work(owner, factory, cid, async move {
        tokio::time::sleep(delay).await;
        let filing = decide::filing::Filing {
            number,
            subs: &subs,
            epic,
        };
        helper(
            &app2,
            &owner2,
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
            &owner2,
            &factory2,
            &cid2,
            &where_,
            vec![("Ask for a blueprint", plan)],
            true,
        );
        false
    });
}
