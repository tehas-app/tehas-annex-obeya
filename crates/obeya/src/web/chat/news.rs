//! The status lines when a ticket moves, told in each chat about it: the
//! move itself, its preview's address once it is up, the lines kept while
//! it was frozen answered once it is not, the refill's note, and what the
//! millwright did on it. All of it is told in the background, and only to a
//! person whom industry says may read the factory now.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::time::Instant;

use super::super::{App, Who};
use super::note;
use crate::turn::{self, Mode};
use obeya_core::answers::{self, RefillHint, Ticket};
use obeya_core::decide;
use obeya_core::decide::news;
use obeya_core::decide::state::Stage;
use obeya_port::industry::On;
use obeya_port::store::{Chat, ChatKind, Internal, Line, LineData, Owner, Queued, Speaker, Status};

/// Tells the millwright's actions on ticket `n` in `owner`'s chat about it,
/// each once.
pub(in super::super) fn tell_millwright(
    app: &App,
    owner: &Owner,
    factory: &str,
    n: u64,
    acts: &[answers::Act],
) {
    // A person whose own store cannot be opened is passed by quietly, as
    // before: their note is not what the round is for.
    let Ok(..) = app.stores.own(owner) else {
        return;
    };
    let c = match app.stores.chat_about(owner, factory, n) {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(e) => {
            eprintln!("tehas-obeya: the millwright's notes: {e}");
            return;
        }
    };
    tell_millwright_in(app, owner, factory, &c.cid, None, acts);
}

/// Tells the millwright's actions in chat `cid` of `owner`, each once. In a
/// chat about more than this ticket, `n` names it.
fn tell_millwright_in(
    app: &App,
    owner: &Owner,
    factory: &str,
    cid: &str,
    n: Option<u64>,
    acts: &[answers::Act],
) {
    // Every person's upstream that hears a ticket's hint tells its acts,
    // each on its own thread: the check of what was told and the write
    // are one step under this hold, or two could both find an act untold.
    let _held = app.told.lock().unwrap_or_else(|e| e.into_inner());
    for (key, text) in acts_untold(app, owner, cid, acts) {
        let data = LineData {
            internal: Some(Internal { millwright: key }),
            ..LineData::default()
        };
        let text = match n {
            Some(n) => format!("#{n}: {text}"),
            None => text,
        };
        let said = app.append(owner, factory, cid, Speaker::Note, &text, data);
        app.unkept(cid, "a note of the millwright's", said);
    }
}

/// The millwright's actions not yet told in chat `cid` of `owner`, each with
/// its key and its words.
fn acts_untold(
    app: &App,
    owner: &Owner,
    cid: &str,
    acts: &[answers::Act],
) -> Vec<(String, String)> {
    // Lines that cannot be read are logged: read as none, every act would
    // be told again.
    let lines = match app.stores.lines(owner, cid) {
        Ok(lines) => lines,
        Err(e) => {
            eprintln!("tehas-obeya: the millwright's notes: {e}");
            return Vec::new();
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
    news::millwright_news(&acts, &told)
}

/// How long a person's yes holds within one piece of news.
const YES_HOLDS: Duration = Duration::from_secs(2);

/// Who may read `factory` now, for one piece of news, asked of industry.
/// What Obeya writes to a person with no page of theirs asking goes by this:
/// with no live session, a no, or no answer, nothing is written. A no holds
/// for the piece; a yes only a moment, and while the session that it was
/// said for is theirs.
struct Readers<'a> {
    app: &'a App,
    factory: &'a str,
    known: HashMap<Owner, Option<(Instant, String)>>,
}

impl<'a> Readers<'a> {
    fn of(app: &'a App, factory: &'a str) -> Readers<'a> {
        Readers {
            app,
            factory,
            known: HashMap::new(),
        }
    }

    async fn has(&mut self, owner: &Owner) -> bool {
        match self.known.get(owner) {
            Some(None) => return false,
            Some(Some((yes, of))) if yes.elapsed() < YES_HOLDS && self.app.is_in(owner, of) => {
                return true;
            }
            _ => {}
        }
        let of = self.app.reads_now(owner, self.factory).await;
        let may = of.is_some();
        self.known
            .insert(owner.clone(), of.map(|of| (Instant::now(), of)));
        may
    }
}

/// What changed in one read of a factory's tickets, for the chats about them.
pub(in super::super) struct Moved {
    /// Industry's session that the tickets were read with.
    pub(in super::super) session: String,
    /// Each ticket, its state before and after, and whether a person pressed
    /// on it here lately.
    pub(in super::super) changes: Vec<(u64, String, String, bool)>,
    pub(in super::super) previews: Vec<(u64, decide::tickets::TryIt)>,
}

/// One factory's changes not yet told, the oldest first, each with the end
/// that says it is told. One task at a time tells the oldest, so the chats
/// hear a ticket's changes in their order.
#[derive(Default)]
struct Queue {
    waiting: Mutex<VecDeque<(Moved, oneshot::Sender<()>)>>,
    turn: tokio::sync::Mutex<()>,
}

/// The changes not yet told, by factory.
#[derive(Default)]
pub(in super::super) struct Untold(Mutex<HashMap<String, Arc<Queue>>>);

impl Untold {
    fn of(&self, factory: &str) -> Arc<Queue> {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(map.entry(factory.to_owned()).or_default())
    }

    /// Puts `moved` after the factory's other changes. What it gives ends
    /// when it is told, by a task that `tell` starts: one for each.
    pub(in super::super) fn push(&self, factory: &str, moved: Moved) -> oneshot::Receiver<()> {
        let (told, heard) = oneshot::channel();
        let queue = self.of(factory);
        let mut waiting = queue.waiting.lock().unwrap_or_else(|e| e.into_inner());
        waiting.push_back((moved, told));
        heard
    }
}

/// The longest that a read of the tickets waits for its changes to be told.
const TELL_WAIT: Duration = Duration::from_millis(500);

/// Tells the factory's oldest change in the background. The read that
/// brought `heard` waits a moment, so that its page finds the news in the
/// chats, but not on an industry that is slow to say who may read.
pub(in super::super) async fn tell(app: &Arc<App>, factory: &str, heard: oneshot::Receiver<()>) {
    let (app2, factory) = (Arc::clone(app), factory.to_owned());
    app.spawn(async move {
        let queue = app2.untold.of(&factory);
        let _turn = queue.turn.lock().await;
        let next = {
            let mut waiting = queue.waiting.lock().unwrap_or_else(|e| e.into_inner());
            waiting.pop_front()
        };
        // `_told` is dropped at the end, however it ends.
        let Some((m, _told)) = next else {
            return;
        };
        let mut readers = Readers::of(&app2, &factory);
        for (n, from, to, pressed) in &m.changes {
            status_change(&app2, &mut readers, *n, (from, to), *pressed).await;
        }
        for (n, link) in &m.previews {
            preview_up(&app2, &mut readers, *n, link).await;
        }
        // Moved without a press here: the millwright may have done it. Told
        // after the move itself, and beside the news that waits.
        for (n, ..) in m.changes.into_iter().filter(|(.., pressed)| !pressed) {
            let app = Arc::clone(&app2);
            let (factory, session) = (factory.clone(), m.session.clone());
            app2.spawn(async move {
                millwright_round(&app, &factory, &session, n).await;
            });
        }
    });
    let _ = tokio::time::timeout(TELL_WAIT, heard).await;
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
    let acts = &a.read.millwright.acts;
    let mut readers = Readers::of(app, factory);
    let mut seen = BTreeSet::new();
    for (key, cid) in watching {
        if !seen.insert((key.clone(), cid.clone())) {
            continue;
        }
        let Some(owner) = owner_of(app, &key) else {
            continue;
        };
        if acts_untold(app, &owner, &cid, acts).is_empty() || !readers.has(&owner).await {
            continue;
        }
        // A chat that cannot be read is logged and not told, as a notice
        // to the chats about a ticket is.
        let direct = match app.stores.chat(&owner, factory, &cid) {
            Ok(c) => c.is_some_and(|c| c.kind == ChatKind::Ticket && c.ticket == Some(n)),
            Err(e) => {
                eprintln!("tehas-obeya: the millwright's notes: {e}");
                continue;
            }
        };
        tell_millwright_in(app, &owner, factory, &cid, (!direct).then_some(n), acts);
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

/// The person of a file key; one that cannot be read is logged.
fn owner_of(app: &App, key: &str) -> Option<Owner> {
    app.stores.owner_of(key).unwrap_or_else(|e| {
        eprintln!("tehas-obeya: people: {e}");
        None
    })
}

/// Each chat about ticket `n`, once each: the person, the chat's
/// id, and whether it is the ticket's own chat.
fn chats_about(app: &App, factory: &str, n: u64) -> Vec<(Owner, String, bool)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (key, cid) in watchers(app, factory, n) {
        if !seen.insert((key.clone(), cid.clone())) {
            continue;
        }
        let Some(owner) = owner_of(app, &key) else {
            continue;
        };
        let chat = match app.stores.chat(&owner, factory, &cid) {
            Ok(Some(chat)) => chat,
            Ok(None) => continue,
            // Logged and not told, never read as a chat that is gone.
            Err(e) => {
                eprintln!("tehas-obeya: a chat about #{n}: {e}");
                continue;
            }
        };
        let direct = chat.kind == ChatKind::Ticket && chat.ticket == Some(n);
        out.push((owner, cid, direct));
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

/// A status line in one of `owner`'s chats, which comes to the top, marked
/// unread with `unread`. False when it could not be kept.
fn tell_status(
    app: &App,
    factory: &str,
    at: (&Owner, &str),
    text: &str,
    status: Status,
    unread: &str,
) -> bool {
    let (owner, cid) = at;
    let data = LineData {
        status: Some(status),
        ..LineData::default()
    };
    if app
        .append(owner, factory, cid, Speaker::Status, text, data)
        .is_err()
    {
        return false;
    }
    app.unkept(
        cid,
        "its unread mark",
        app.stores.set_unread(owner, cid, Some(unread)),
    );
    app.send_chat(owner, factory, cid);
    app.send_needs(owner, factory);
    true
}

/// Ticket `n` moved from `from` to `to`: a status line in each chat about
/// it, which comes to the top, marked unread. A ticket ready to merge says
/// where to try it, when its preview is up (A22). A ticket chat with
/// requests kept while it was frozen gets them answered.
async fn status_change(
    app: &Arc<App>,
    readers: &mut Readers<'_>,
    n: u64,
    (from, to): (&str, &str),
    pressed: bool,
) {
    let factory = readers.factory;
    let by = if pressed { "person" } else { "factory" };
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
    for (owner, cid, direct) in chats_about(app, factory, n) {
        if !readers.has(&owner).await {
            continue;
        }
        let said = if decide::state::is_ready(to) {
            news::ready_said(n, link.as_ref())
        } else {
            decide::state::said(to, n, owner.login())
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
        let at = (&owner, cid.as_str());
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
        // Still frozen through its epic, they wait on: the epic's last work
        // to end answers them, below.
        if direct && decide::state::own_frozen(from) && !decide::state::own_frozen(to) {
            catch_up_later(app, factory, owner, cid, n);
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
                for (owner, cid, direct) in chats_about(app, factory, k) {
                    if direct {
                        catch_up_later(app, factory, owner, cid, k);
                    }
                }
            }
        }
    }
}

/// Whether the work on ticket `n` goes on by the last read of the list, or
/// that read could not say.
fn goes_on(app: &App, factory: &str, n: u64) -> bool {
    let read = app.tickets_read_of(factory);
    read.left_out.iter().any(|l| l.issue == n)
        || read.list.iter().any(|t| t.n == n && (t.frozen || t.unread))
}

/// The lines of `owner`'s chat `cid` kept for later and not answered yet.
/// Empty when they cannot be read, which is logged.
fn waiting(app: &App, owner: &Owner, cid: &str) -> Vec<Line> {
    let mut lines = app.stores.lines(owner, cid).unwrap_or_else(|e| {
        eprintln!("tehas-obeya: what was kept for later: {e}");
        Vec::new()
    });
    lines.retain(|l| l.data.queued == Some(Queued::Waiting));
    lines
}

/// The lines kept in `owner`'s chat about ticket `n` while it was frozen,
/// answered together by one turn, once the ticket is no longer frozen and
/// the person may read the factory. Otherwise they go on waiting.
async fn catch_up(app: &Arc<App>, factory: &str, at: (&Owner, &str), n: u64) {
    // Entered before anybody is asked: a yes for one person starts nothing
    // in a file that has gone to another.
    let mut here = app.at_work.enter(at.0);
    tokio::select! {
        biased;
        () = here.over() => {}
        () = caught_up(app, factory, at, n) => {}
    }
}

async fn caught_up(app: &Arc<App>, factory: &str, (owner, cid): (&Owner, &str), n: u64) {
    if waiting(app, owner, cid).is_empty() {
        return;
    }
    // Held from here to the turn's end: the ticket's news and the person's
    // own page can't both answer a line, and no other turn comes between
    // the asking and this one.
    let held = app.turn_lock(owner, cid).lock_owned().await;
    let kept = waiting(app, owner, cid);
    if kept.is_empty() || goes_on(app, factory, n) || !app.may_read_now(owner, factory).await {
        return;
    }
    let mut texts = Vec::new();
    for mut l in kept {
        l.data.queued = Some(Queued::Answered);
        // One whose mark is not kept waits on, or it would be answered again.
        if app.update_line(owner, factory, cid, &l) {
            texts.push(l.text);
        }
    }
    if texts.is_empty() {
        return;
    }
    let app2 = Arc::clone(app);
    let (l, f, c) = (owner.clone(), factory.to_owned(), cid.to_owned());
    let delay = app.delay();
    app.work(owner, factory, cid, async move {
        tokio::time::sleep(delay).await;
        turn::run_held(held, app2, l, f, c, Mode::CatchUp(texts)).await
    });
}

/// `catch_up` in the background: it may wait for a turn that runs.
fn catch_up_later(app: &Arc<App>, factory: &str, owner: Owner, cid: String, n: u64) {
    let (app2, factory) = (Arc::clone(app), factory.to_owned());
    app.spawn(async move {
        catch_up(&app2, &factory, (&owner, &cid), n).await;
    });
}

/// How long the word that a chat was opened waits for what it starts.
const OPENED_WAIT: Duration = Duration::from_secs(6);

/// The person opened their ticket's chat `c`: a line kept while the ticket
/// was frozen, and not answered since as they could not be asked for, is
/// answered now that it is not. Back once the answer is under way, or there
/// is none to give, so that the page can follow it.
pub(in super::super) async fn opened(app: &Arc<App>, who: &Who, factory: &str, c: &Chat) {
    let Some(n) = c.ticket.filter(|_| c.kind == ChatKind::Ticket) else {
        return;
    };
    if waiting(app, &who.owner, &c.cid).is_empty() {
        return;
    }
    let app2 = Arc::clone(app);
    let (owner, session) = (who.owner.clone(), who.industry.clone());
    let (factory, cid) = (factory.to_owned(), c.cid.clone());
    let (done, under_way) = oneshot::channel::<()>();
    app.spawn(async move {
        let _done = done;
        // A list that can't be read says nothing of the work: it waits on.
        if app2.frozen_now(&factory, &session, n).await.is_ok() {
            catch_up(&app2, &factory, (&owner, &cid), n).await;
        }
    });
    let _ = tokio::time::timeout(OPENED_WAIT, under_way).await;
}

/// Ticket `n` stayed ready to merge and its preview came up, or moved to a
/// new address: a line in each chat about it that was not told this
/// address since the ticket became ready (A22).
async fn preview_up(
    app: &Arc<App>,
    readers: &mut Readers<'_>,
    n: u64,
    link: &decide::tickets::TryIt,
) {
    let factory = readers.factory;
    let title = app.ticket(factory, n).map(|t| t.title).unwrap_or_default();
    for (owner, cid, direct) in chats_about(app, factory, n) {
        if !readers.has(&owner).await {
            continue;
        }
        // Lines that cannot be read are logged and not told: read as none,
        // the address would be told again.
        let lines = match app.stores.lines(&owner, &cid) {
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
        let at = (&owner, cid.as_str());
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
    let chats: BTreeSet<(String, String)> = tickets
        .iter()
        .flat_map(|n| watchers(app, factory, *n))
        .collect();
    let (app2, factory) = (Arc::clone(app), factory.to_owned());
    app.spawn(async move {
        let mut readers = Readers::of(&app2, &factory);
        for (key, cid) in chats {
            if let Some(owner) = owner_of(&app2, &key)
                && readers.has(&owner).await
            {
                note(&app2, &owner, &factory, &cid, &text);
            }
        }
    });
}
