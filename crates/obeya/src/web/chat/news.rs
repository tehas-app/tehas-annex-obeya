//! The status lines when a ticket moves, told in each chat about it: the
//! move itself, its preview's address once it is up, the lines kept while
//! it was frozen answered once it is not, the refill's note, and what the
//! millwright did on it.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::Arc;

use super::super::App;
use super::note;
use crate::turn::{self, Mode};
use obeya_core::answers::{self, RefillHint, Ticket};
use obeya_core::decide;
use obeya_core::decide::news;
use obeya_core::decide::state::Stage;
use obeya_port::industry::On;
use obeya_port::store::{ChatKind, Internal, Line, LineData, Queued, Speaker, Status};

/// Tells the millwright's actions on ticket `n` in `login`'s chat about it,
/// each once.
pub(in super::super) fn tell_millwright(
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
pub(in super::super) async fn millwright_round(
    app: &Arc<App>,
    factory: &str,
    session: &str,
    n: u64,
) {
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
pub(in super::super) fn status_change(app: &Arc<App>, factory: &str, n: u64, from: &str, to: &str) {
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
pub(in super::super) fn preview_up(
    app: &Arc<App>,
    factory: &str,
    n: u64,
    link: &decide::tickets::TryIt,
) {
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
pub(in super::super) struct Told {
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
pub(super) fn refill(app: &Arc<App>, factory: &str, r: &RefillHint) {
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
