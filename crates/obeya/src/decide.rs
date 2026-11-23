//! Obeya's pure decisions (AGENTS rule 5): no network, clock or files. The
//! caller reads, this decides, the caller writes. Each has its own tests in
//! `tests/it/decide.rs`.
//!
//! The release rules (Auto release, the refill, epics as one, the cap of
//! ten) are not here: they are industry's, in its `queue` crate.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::answers::Console;
use crate::asks::{Close, CloseReason};
use crate::related;

// ---------------------------------------------------------------- stages

/// Where a ticket stands on the production line, in Obeya's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Not in line yet: the ticket is still being shaped, or waits for its
    /// go-ahead (D22).
    Idea,
    Queue,
    Plan,
    Build,
    Review,
    Stop,
    Ship,
}

impl Stage {
    pub const ALL: [Stage; 7] = [
        Stage::Idea,
        Stage::Queue,
        Stage::Plan,
        Stage::Build,
        Stage::Review,
        Stage::Stop,
        Stage::Ship,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Stage::Idea => "idea",
            Stage::Queue => "queue",
            Stage::Plan => "plan",
            Stage::Build => "build",
            Stage::Review => "review",
            Stage::Stop => "stop",
            Stage::Ship => "ship",
        }
    }

    pub fn parse(s: &str) -> Option<Stage> {
        Stage::ALL.into_iter().find(|st| st.word() == s)
    }
}

/// The stage of industry's `state.kind`, or None for a kind Obeya does not
/// know: that is never guessed. A word is shown as it came
/// ([`other_stage`]); anything else as unreadable.
pub fn stage(kind: &str) -> Option<Stage> {
    Some(match kind {
        "queued" | "waits" | "blocked" | "held" => Stage::Queue,
        "not_ready" => Stage::Idea,
        "in_review" => Stage::Review,
        "planning" => Stage::Plan,
        "running" | "refreshing" => Stage::Build,
        "needs_person" | "question" => Stage::Stop,
        "done" => Stage::Ship,
        _ => return None,
    })
}

/// The longest state word shown as a stage's name.
pub const OTHER_MAX: usize = 40;

/// The word a ticket's stage is named by when Obeya has no stage for its
/// kind (D28): a phase a plugin adds, as industry sent it. None for a kind
/// Obeya knows, and for one that is not a short word: that is unreadable.
pub fn other_stage(kind: &str) -> Option<&str> {
    if let Some(name) = phase_name(kind) {
        return Some(name);
    }
    (is_word(kind) && stage(kind).is_none()).then_some(kind)
}

/// Whether `s` is a short word, as a stage is named by: 1 to
/// [`OTHER_MAX`] letters, digits, spaces and `-_:.`, starting with a letter
/// or a digit.
fn is_word(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_alphanumeric)
        && s.chars().count() <= OTHER_MAX
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | ':' | '.'))
}

/// How tehas labels a plugin's phase: `tehas:p-<name>`.
pub const PHASE_PREFIX: &str = "tehas:p-";

/// Obeya's kind for industry's `state` (D32): a plugin's phase, kind
/// `phase`, is its label in `state.phase` when that is `tehas:p-<name>` with
/// a readable name; a phase with no readable label stays `phase`, never
/// guessed. Every other kind is as it came.
pub fn kind_of(kind: &str, phase: Option<&str>) -> String {
    match phase {
        Some(label) if kind == "phase" && phase_name(label).is_some() => label.to_owned(),
        _ => kind.to_owned(),
    }
}

/// The name of a plugin's phase, its label without tehas's prefix
/// ("audit-review" of `tehas:p-audit-review`), when that is a short word.
pub fn phase_name(kind: &str) -> Option<&str> {
    kind.strip_prefix(PHASE_PREFIX).filter(|n| is_word(n))
}

/// Whether the work on the ticket itself is under way: being planned or
/// built, or in a plugin's phase, which is the factory working on it (D32).
/// Nothing pulls such a ticket from the production line.
pub fn own_frozen(kind: &str) -> bool {
    matches!(kind, "planning" | "running" | "refreshing") || phase_name(kind).is_some()
}

/// Whether a ticket is frozen now, from the state its fresh view reads and
/// what the ticket list says of it, when the list has it: its own work by
/// the view, never by a list read before the view; its epic's work by the
/// list. A label taken off by hand thaws it at once.
pub fn frozen_now(view_kind: &str, listed: Option<(bool, &str)>) -> bool {
    own_frozen(view_kind) || listed.is_some_and(|(frozen, kind)| frozen && !own_frozen(kind))
}

/// The stage's name as a status line shows it: a state word Obeya does not
/// know is its own name (D28).
pub fn stage_name(kind: &str) -> Cow<'_, str> {
    Cow::Borrowed(match kind {
        "question" | "not_ready" => "Waits on you",
        _ => match stage(kind) {
            Some(Stage::Idea) => "Idea",
            Some(Stage::Queue) => "In line",
            Some(Stage::Plan) => "Blueprint",
            Some(Stage::Build) => "Production",
            Some(Stage::Review) => "Review",
            Some(Stage::Stop) => "Paused",
            Some(Stage::Ship) => "Shipped",
            None => other_stage(kind).unwrap_or("Unreadable"),
        },
    })
}

/// How a ticket stands, in a few words, for a sentence.
pub fn state_words(kind: &str) -> Cow<'static, str> {
    if let Some(word) = other_stage(kind) {
        return Cow::Owned(format!("at {word}"));
    }
    Cow::Borrowed(match kind {
        "done" => "finished",
        "running" | "refreshing" => "in progress",
        "planning" => "being blueprinted",
        "in_review" => "being reviewed",
        "needs_person" => "paused",
        "question" => "waiting on an answer",
        "not_ready" => "waiting for a go-ahead",
        "queued" | "waits" | "blocked" | "held" => "waiting its turn",
        _ => "in a state that could not be read",
    })
}

/// What a status line says when ticket `n` reaches `kind`.
pub fn said(kind: &str, n: u64, login: &str) -> String {
    match kind {
        "planning" => {
            format!("#{n}'s blueprint is being drawn. It will show here when it is ready.")
        }
        "running" | "refreshing" => {
            format!("The blueprint for #{n} is agreed, and building has started.")
        }
        "in_review" => format!("#{n} is ready to merge."),
        "done" => format!("#{n} is finished and merged."),
        "needs_person" => format!("#{n} has paused. Nothing is broken; ask for details."),
        "question" => format!("#{n} has a question for @{login}."),
        "not_ready" => format!("#{n} is ready for a go-ahead."),
        "queued" | "waits" | "blocked" | "held" => {
            format!("#{n} is in line and starts as soon as a lane is free.")
        }
        _ => match other_stage(kind) {
            Some(word) => format!("#{n} is now at {word}."),
            None => format!("#{n} changed, and its state could not be read."),
        },
    }
}

// --------------------------------------------------------------- tickets

/// A ticket as Obeya's pages see it: industry's N3 row in Obeya's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ticket {
    pub n: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    /// None: the kind could not be read.
    pub stage: Option<Stage>,
    pub kind: String,
    pub says: String,
    pub urgent: bool,
    pub frozen: bool,
    pub pinned: bool,
    pub epic: Option<u64>,
    pub is_epic: bool,
    pub parts: Vec<u64>,
    pub release: Option<String>,
    pub hold: Option<Hold>,
    pub asked: bool,
    /// Where to try the change, while its pull request's preview is up.
    pub try_it: Option<TryIt>,
    /// The issue's labels, as the tracker has them, for its logbook.
    #[serde(default)]
    pub labels: Vec<String>,
    /// Its open pull requests, so a search by one's number finds it.
    #[serde(default)]
    pub pulls: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub reason: String,
}

/// Whether an answer speaks of a button for the person to press: the word
/// "button", or "press", "tap" or "click" before a capitalised name or a
/// quoted one, as in `Press "Lift the hold"` or `press Refine`. An answer
/// that does so must come with the button, or the person looks for one that
/// is not there.
pub fn speaks_of_press(text: &str) -> bool {
    if text.to_lowercase().contains("button") {
        return true;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    words.windows(2).any(|w| {
        let verb = w[0]
            .trim_matches(|c: char| !c.is_alphabetic())
            .to_lowercase();
        let next = w[1].trim_start_matches(['"', '\u{201c}', '\u{2018}', '\'', '*', '`']);
        ["press", "tap", "click"].contains(&verb.as_str())
            && (next.starts_with(char::is_uppercase) || w[1].starts_with(['"', '\u{201c}']))
    })
}

/// Urgent (A11): a problem, a paused or stopped run, a wait on a person
/// other than an approval, or the label `urgent`. A ticket that only waits
/// for its go-ahead is not urgent.
pub fn urgent(kind: &str, labels: &[String]) -> bool {
    let problem = labels
        .iter()
        .any(|l| l.eq_ignore_ascii_case("bug") || l.eq_ignore_ascii_case("urgent"));
    problem || matches!(kind, "needs_person" | "question")
}

/// `X.Y` of a version `X.Y` or `X.Y.Z`: how a milestone's version is
/// matched with a ticket's.
fn minor_of(version: &str) -> Option<(u64, u64)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// Where each ticket is, in Obeya's words, from industry's releases (R1):
/// every ticket and epic on the board by its slot, and the version of each
/// slot, for a ticket the board does not hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    on_board: BTreeMap<u64, String>,
    versions: Vec<((u64, u64), String)>,
}

impl Places {
    /// The places in industry's R1 answer; none when it is not made yet.
    pub fn from_releases(answer: &crate::answers::ReleasesAnswer) -> Places {
        let crate::answers::ReleasesAnswer::Board(r) = answer else {
            return Places::default();
        };
        let mut out = Places::default();
        for slot in &r.slots {
            if !matches!(slot.slot.as_str(), "current" | "next" | "backlog") {
                continue;
            }
            if let Some(v) = slot.version.as_deref().and_then(minor_of) {
                out.versions.push((v, slot.slot.clone()));
            }
            for u in &slot.units {
                if let crate::answers::Pin::Epic(e) = u.pin {
                    out.on_board.insert(e, slot.slot.clone());
                }
                for t in &u.tickets {
                    out.on_board.insert(t.issue, slot.slot.clone());
                }
            }
        }
        out
    }

    /// Ticket `n`'s release in Obeya's words, given the version of its
    /// milestone as N3 names it. None: in none, or unreadable.
    pub fn of(&self, n: u64, version: Option<&str>) -> Option<String> {
        if let Some(slot) = self.on_board.get(&n) {
            return Some(slot.clone());
        }
        let v = minor_of(version?)?;
        self.versions
            .iter()
            .find(|(at, _)| *at == v)
            .map(|(_, slot)| slot.clone())
    }
}

/// Obeya's tickets from industry's N3 answer, and when industry read them,
/// with each one's release from `places` (R1). An answer that is not N3's
/// shape does not read as `Tickets`, so it is unreadable as a whole, never
/// read in part.
pub fn tickets_from(
    read: &crate::answers::Tickets,
    places: &Places,
) -> (Vec<Ticket>, Option<String>) {
    let mut out: Vec<Ticket> = read
        .tickets
        .iter()
        .filter(|r| r.issue > 0)
        .cloned()
        .map(|r| Ticket {
            n: r.issue,
            stage: stage(&r.state.kind),
            says: crate::plain::says(&r.state.kind, &r.state.says),
            kind: kind_of(&r.state.kind, r.state.phase.as_deref()),
            urgent: r.urgent,
            frozen: false,
            pinned: r.pinned,
            epic: r.epic.map(|p| p.epic),
            is_epic: r.is_epic,
            parts: r.parts,
            release: places.of(r.issue, r.release.as_deref()),
            hold: r.hold.map(|h| Hold { reason: h.reason }),
            asked: r.asked,
            try_it: try_it(r.preview.as_ref()),
            labels: r.labels,
            pulls: r.pulls,
            title: r.title,
            url: r.url.unwrap_or_default(),
            author: r.author.unwrap_or_default().to_lowercase(),
        })
        .collect();
    mark_frozen(&mut out);
    (out, read.generated_at.clone())
}

/// Frozen (A13): a ticket being planned or built, and every ticket of its
/// epic, and the epic itself.
pub fn mark_frozen(tickets: &mut [Ticket]) {
    let mut busy_epics = BTreeSet::new();
    for t in tickets.iter() {
        if own_frozen(&t.kind) {
            if let Some(e) = t.epic {
                busy_epics.insert(e);
            }
            if t.is_epic {
                busy_epics.insert(t.n);
            }
        }
    }
    for t in tickets.iter() {
        if t.is_epic
            && t.parts
                .iter()
                .any(|p| tickets.iter().any(|x| x.n == *p && own_frozen(&x.kind)))
        {
            busy_epics.insert(t.n);
        }
    }
    for t in tickets.iter_mut() {
        t.frozen = own_frozen(&t.kind)
            || t.epic.is_some_and(|e| busy_epics.contains(&e))
            || (t.is_epic && busy_epics.contains(&t.n));
    }
}

/// Tickets whose stage changed between two reads: (number, kind before,
/// kind now). The first read changes nothing.
pub fn changes(before: &[Ticket], now: &[Ticket]) -> Vec<(u64, String, String)> {
    let was: BTreeMap<u64, &str> = before.iter().map(|t| (t.n, t.kind.as_str())).collect();
    now.iter()
        .filter_map(|t| {
            let old = *was.get(&t.n)?;
            (old != t.kind && stage_name(old) != stage_name(&t.kind))
                .then(|| (t.n, old.to_owned(), t.kind.clone()))
        })
        .collect()
}

// ---------------------------------------------------------- ready to try

/// The factory's word for a preview that is up and serving.
pub const PREVIEW_UP: &str = "serving";

/// Where to try a ticket's change (A22): the address the factory reported
/// for its pull request's preview, and its host, which the line shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TryIt {
    pub url: String,
    pub host: String,
}

/// The link to try a change, from the preview the factory reports: only
/// while the preview is up, and only an absolute `http` or `https` address
/// with a plain host. Anything else is no link (rule 4); an address is never
/// made from a pattern.
pub fn try_it(preview: Option<&crate::answers::Preview>) -> Option<TryIt> {
    let p = preview?;
    if p.state != PREVIEW_UP {
        return None;
    }
    let url = p.url.as_deref()?;
    let host = web_host(url)?;
    Some(TryIt {
        url: url.to_owned(),
        host,
    })
}

/// The host (with its port, if any) of an absolute `http` or `https`
/// address, lowercased; None for any other address. No user part, no space,
/// quote, angle bracket, backslash or backtick anywhere, and a host of
/// letters, digits, dots and dashes, or an address in brackets.
pub fn web_host(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || "\"'<>\\`".contains(c))
    {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let (host, port) = if let Some(after) = authority.strip_prefix('[') {
        let close = after.find(']')?;
        let inner = &after[..close];
        if inner.is_empty()
            || !inner
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
        {
            return None;
        }
        (&authority[..close + 2], &after[close + 1..])
    } else {
        match authority.find(':') {
            Some(i) => (&authority[..i], &authority[i..]),
            None => (authority, ""),
        }
    };
    let plain = |h: &str| {
        !h.is_empty()
            && h.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
    };
    if !host.starts_with('[') && !plain(host) {
        return None;
    }
    if !port.is_empty() {
        let digits = port.strip_prefix(':')?;
        if digits.is_empty() || digits.len() > 5 || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
    }
    Some(authority.to_owned())
}

/// What a chat is told when ticket `n` is ready to merge: the stage line,
/// and where to try it when its preview is up.
pub fn ready_said(n: u64, try_it: Option<&TryIt>) -> String {
    match try_it {
        Some(t) => format!("#{n} is ready to merge. Try it: {}", t.host),
        None => format!("#{n} is ready to merge."),
    }
}

/// Whether `kind` is the ready stage: built, its pull request waiting for
/// review and merge ("Ready to merge" on the board).
pub fn is_ready(kind: &str) -> bool {
    kind == "in_review"
}

/// Tickets that stayed ready between two reads and now have a place to try
/// them they did not have before: a preview that came up, or a new address.
/// The first read tells nothing; a ticket that has just reached the ready
/// stage is told by its stage line ([`changes`]).
pub fn previews_up(before: &[Ticket], now: &[Ticket]) -> Vec<(u64, TryIt)> {
    let was: BTreeMap<u64, &Ticket> = before.iter().map(|t| (t.n, t)).collect();
    now.iter()
        .filter_map(|t| {
            let old = was.get(&t.n)?;
            let link = t.try_it.as_ref()?;
            let fresh = is_ready(&old.kind)
                && is_ready(&t.kind)
                && old.try_it.as_ref().is_none_or(|o| o.url != link.url);
            fresh.then(|| (t.n, link.clone()))
        })
        .collect()
}

/// What a chat's status line told: the ticket it is about, the address to
/// try it at, if any, and whether it told only that a preview came up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told<'a> {
    pub n: u64,
    pub url: Option<&'a str>,
    pub preview_up: bool,
}

/// The addresses a chat was told to try ticket `n` at since the ticket last
/// reached the ready stage, from the chat's status lines in order, newest
/// first. The search goes back over the lines told for a preview that came
/// up and ends at the last stage line about `n`: once a ticket leaves the
/// ready stage and comes back, it is told again.
pub fn told_since_ready(lines: &[Told], n: u64) -> Vec<String> {
    let mut told = Vec::new();
    for s in lines.iter().rev() {
        if s.n != n {
            continue;
        }
        if let Some(url) = s.url {
            told.push(url.to_owned());
        }
        if !s.preview_up {
            break;
        }
    }
    told
}

/// Whether a chat about a ready ticket is told to try it at `link`: once
/// per address, so a preview refreshed at the same address is not told
/// again, and a new pull request at a new address is.
pub fn tell_try(link: &TryIt, told: &[String]) -> bool {
    !told.contains(&link.url)
}

// ------------------------------------------------------------- chat ids

/// The letters and digits of a chat id: no i, l, o, 0 or 1, which read
/// alike.
pub const CHAT_ID_CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
pub const CHAT_ID_LEN: usize = 9;

/// A new chat id from a source of random numbers: nine of
/// [`CHAT_ID_CHARS`], at least one a letter, so it never reads as a ticket.
pub fn chat_id(mut next: impl FnMut() -> u32) -> String {
    loop {
        let id: String = (0..CHAT_ID_LEN)
            .map(|_| {
                let i = usize::try_from(next()).unwrap_or(0) % CHAT_ID_CHARS.len();
                char::from(CHAT_ID_CHARS[i])
            })
            .collect();
        if is_chat_id(&id) {
            return id;
        }
    }
}

pub fn is_chat_id(s: &str) -> bool {
    s.len() == CHAT_ID_LEN
        && s.bytes().all(|b| CHAT_ID_CHARS.contains(&b))
        && s.bytes().any(|b| b.is_ascii_lowercase())
}

/// A ticket number in a path: 1 to 999999999, no leading zero.
pub fn ticket_number(s: &str) -> Option<u64> {
    (!s.is_empty() && s.len() <= 9 && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// The chat ids a message mentions as `#k7m2q9x4a` or `Name#k7m2q9x4a`,
/// each once, in order. Any nine letters and digits with a letter, so a
/// mention of someone else's chat is seen too, and refused.
pub fn chat_refs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (at, _) in text.match_indices('#') {
        let rest = &text[at + 1..];
        let word: String = rest
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        if word.len() == CHAT_ID_LEN
            && word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && word.bytes().any(|b| b.is_ascii_lowercase())
            && !out.contains(&word)
        {
            out.push(word);
        }
    }
    out
}

/// The ticket numbers a message mentions as `#123`, each once, in order.
pub fn ticket_refs(text: &str) -> Vec<u64> {
    let mut out = Vec::new();
    for (at, _) in text.match_indices('#') {
        let rest = &text[at + 1..];
        let word: String = rest
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        if (2..=9).contains(&word.len())
            && word.bytes().all(|b| b.is_ascii_digit())
            && let Ok(n) = word.parse::<u64>()
            && !out.contains(&n)
        {
            out.push(n);
        }
    }
    out
}

// --------------------------------------------------------- helper names

/// Finnish flora, one word in the basic form, none a first name or a
/// surname, nothing poisonous or unpleasant to say. A stand-in until the
/// list is checked against the name registers by hand (spec, "Left open").
pub const FLORA: [&str; 15] = [
    "Puolukka",
    "Mustikka",
    "Juolukka",
    "Karpalo",
    "Lillukka",
    "Mesimarja",
    "Vadelma",
    "Horsma",
    "Apila",
    "Voikukka",
    "Kissankello",
    "Käenkaali",
    "Sananjalka",
    "Mesiangervo",
    "Harakankello",
];

/// The helper's name for chat `cid`: a pure function of the id, avoiding a
/// name already used by one of the person's chats while any is free.
pub fn helper_name(cid: &str, used: &[&str]) -> &'static str {
    let free: Vec<&'static str> = FLORA.into_iter().filter(|w| !used.contains(w)).collect();
    let from: &[&'static str] = if free.is_empty() { &FLORA } else { &free };
    let h = cid
        .chars()
        .fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
    from[usize::try_from(h).unwrap_or(0) % from.len()]
}

// ------------------------------------------------------------ cross-chat

const STOP: [&str; 20] = [
    "the", "and", "for", "with", "that", "this", "what", "when", "will", "from", "have", "about",
    "into", "there", "should", "could", "would", "does", "chat", "ticket",
];

/// The words of a text that say what it is about: four letters or more,
/// stop words left out, related words added.
pub fn keywords(text: &str) -> BTreeSet<String> {
    let lower = text.to_lowercase();
    let mut out = BTreeSet::new();
    for word in lower.split(|c: char| !(c.is_ascii_lowercase() || c == 'ä' || c == 'ö')) {
        if word.chars().count() < 4 || STOP.contains(&word) {
            continue;
        }
        out.insert(word.to_owned());
        out.extend(related::expand(word));
    }
    out
}

fn prefix(word: &str, chars: usize) -> &str {
    word.char_indices()
        .nth(chars)
        .map_or(word, |(at, _)| &word[..at])
}

fn fit(words: &BTreeSet<String>, subject: &BTreeSet<String>) -> usize {
    words
        .iter()
        .filter(|w| subject.iter().any(|s| s.starts_with(prefix(w, 5))))
        .count()
}

/// One of the person's chats, as `better_chat` weighs it.
pub struct Subject<'a> {
    pub cid: &'a str,
    /// The ticket's or epic's title (and an epic's parts), or the chat's.
    pub text: String,
}

/// A chat whose subject fits `text` better than the chat `here`: a score
/// of at least 2 and more than here's.
pub fn better_chat<'a>(here: &str, text: &str, chats: &[Subject<'a>]) -> Option<&'a str> {
    let words = keywords(text);
    if words.is_empty() {
        return None;
    }
    let mine = chats
        .iter()
        .find(|c| c.cid == here)
        .map_or(0, |c| fit(&words, &keywords(&c.text)));
    let mut best = None;
    let mut score = 0;
    for c in chats.iter().filter(|c| c.cid != here) {
        let n = fit(&words, &keywords(&c.text));
        if n > score {
            best = Some(c.cid);
            score = n;
        }
    }
    best.filter(|_| score >= 2 && score > mine)
}

// ---------------------------------------------------------------- needs

/// One row under "Needs you".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Need {
    Ticket {
        kind: &'static str,
        n: u64,
        text: String,
    },
    Chat {
        kind: &'static str,
        cid: String,
        text: String,
        at: i64,
    },
}

/// A chat as the needs see it.
pub struct ChatFacts<'a> {
    pub cid: &'a str,
    pub title: &'a str,
    /// A question of the helper's is open in it.
    pub open_choice: bool,
    /// The helper answered while the person was elsewhere.
    pub unread: bool,
    pub at: i64,
}

/// What needs the person: a ticket they filed or have a chat about that
/// waits on an answer or a person, a ticket of theirs ready for its
/// go-ahead, and a reminder for each of their chats left with a choice
/// open or a decision waiting.
pub fn needs(
    login: &str,
    tickets: &[Ticket],
    watched: &BTreeSet<u64>,
    chats: &[ChatFacts],
) -> Vec<Need> {
    let mut out = Vec::new();
    for t in tickets.iter().filter(|t| !t.is_epic) {
        let theirs = t.author == login;
        let near = theirs || watched.contains(&t.n);
        let (kind, text) = match t.kind.as_str() {
            "question" if near => ("ask", "A question waits for an answer"),
            "needs_person" if near => ("stop", "Stopped, waiting for a person"),
            "not_ready" if theirs => ("approve", "Ready for your go-ahead"),
            _ => continue,
        };
        out.push(Need::Ticket {
            kind,
            n: t.n,
            text: text.to_owned(),
        });
    }
    for c in chats.iter().filter(|c| c.open_choice) {
        let (kind, text) = if c.unread {
            ("decision", "A decision is waiting for you")
        } else {
            ("left", "You left a choice open")
        };
        out.push(Need::Chat {
            kind,
            cid: c.cid.to_owned(),
            text: format!("{text}: {}", c.title),
            at: c.at,
        });
    }
    out
}

// --------------------------------------------------------------- choices

/// A line of a chat as a press on a choice sees it.
pub struct LineFacts {
    pub seq: u64,
    /// The person said it.
    pub person: bool,
    /// It offers choices.
    pub choices: bool,
    /// One of them is chosen.
    pub chosen: bool,
}

/// Where a choice stands in the chat as it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceNow {
    /// Not chosen, and nothing came after it but the same turn's lines.
    Open,
    /// One of the line's choices is chosen already.
    Answered,
    /// The person spoke after it, or the helper asked again.
    Replaced,
    /// No such line, or it offers no choices.
    Missing,
}

/// Where the choices in line `seq` stand among `lines`.
pub fn choice_now(lines: &[LineFacts], seq: u64) -> ChoiceNow {
    let Some(at) = lines.iter().position(|l| l.seq == seq) else {
        return ChoiceNow::Missing;
    };
    let line = &lines[at];
    if !line.choices {
        return ChoiceNow::Missing;
    }
    if line.chosen {
        return ChoiceNow::Answered;
    }
    if lines[at + 1..].iter().any(|l| l.person || l.choices) {
        return ChoiceNow::Replaced;
    }
    ChoiceNow::Open
}

/// What a press on a choice meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoicePress {
    /// It goes ahead.
    Go,
    /// The page saw the chat as it is, and the choice is not open.
    Closed,
    /// The chat changed since the page saw it, in a way that touches the
    /// choice: the page is told so and shows the chat as it is now.
    Stale,
}

/// Whether a press on a choice goes ahead, given the chat's version the
/// page saw, the version now, and where the choice stands now.
///
/// A chat's version goes up for things a choice does not depend on: the
/// line that brought the choice, the chat marked unread or read, the turn
/// ending. The page can hear of these a moment after it draws the choice,
/// so a press on a choice that is still open goes ahead whatever version
/// the page saw. A choice answered in another window, or replaced by a
/// newer turn, is refused as stale when the page had not seen that.
pub fn choice_press(seen: u32, now: u32, at: ChoiceNow) -> ChoicePress {
    match at {
        ChoiceNow::Open => ChoicePress::Go,
        ChoiceNow::Replaced if seen == now => ChoicePress::Go,
        _ if seen == now => ChoicePress::Closed,
        _ => ChoicePress::Stale,
    }
}

// --------------------------------------------------------------- limits

pub const MESSAGE_CHARS: usize = 4000;
pub const WINDOW_MS: i64 = 600_000;
pub const DAY_MS: i64 = 86_400_000;
pub const PINS_MAX: usize = 5;
pub const FILE_BYTES: usize = 10 << 20;
pub const FILES_PER_MESSAGE: usize = 5;
pub const CHATS_LISTED: usize = 200;
pub const RECENT_MAX: usize = 50;

/// The most one comment on a ticket may take, counted as its bytes once
/// written as a JSON string. Industry takes a comment of 60000 characters
/// in a request of 64 KiB; a text within this fits both, whatever its
/// characters.
pub const COMMENT_BYTES: usize = 60_000;

/// What `text` takes of [`COMMENT_BYTES`]: its length as a JSON string,
/// without the quotes. Escapes are per character, so the parts of a text
/// add up.
fn json_bytes(text: &str) -> usize {
    serde_json::to_string(text).map_or(usize::MAX, |s| s.len().saturating_sub(2))
}

/// Whether `text` fits in one comment on a ticket.
pub fn comment_fits(text: &str) -> bool {
    json_bytes(text) <= COMMENT_BYTES
}

/// A chat as one logbook comment, added by `login`: each `(name, text)` as
/// a paragraph. A chat too long for one comment keeps its newest lines and
/// says the earlier ones are left out, so posting it never fails on its
/// length.
pub fn logbook(login: &str, said: &[(String, String)]) -> String {
    let head = format!("A chat about this ticket, added by @{login}:\n");
    let cut = "\n(The earlier lines are left out.)\n";
    let parts: Vec<String> = said
        .iter()
        .filter(|(_, t)| !t.trim().is_empty())
        .map(|(who, t)| format!("\n**{who}**: {}\n", t.trim()))
        .collect();
    let whole = json_bytes(&head) + parts.iter().map(|p| json_bytes(p)).sum::<usize>();
    if whole <= COMMENT_BYTES {
        return head + &parts.concat();
    }
    let end = "\u{2026}\n";
    let mut room = COMMENT_BYTES.saturating_sub(json_bytes(&head) + json_bytes(cut));
    let mut kept: Vec<String> = Vec::new();
    for p in parts.iter().rev() {
        let b = json_bytes(p);
        if b <= room {
            room -= b;
            kept.push(p.clone());
            continue;
        }
        if kept.is_empty() {
            // The newest line alone is too long: its start is kept.
            room = room.saturating_sub(json_bytes(end));
            let mut part = String::new();
            for ch in p.chars() {
                let c = json_bytes(ch.encode_utf8(&mut [0; 4]));
                if c > room {
                    break;
                }
                room -= c;
                part.push(ch);
            }
            part.push_str(end);
            kept.push(part);
        }
        break;
    }
    kept.reverse();
    head + cut + &kept.concat()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Empty,
    TooLong,
    Rate,
    Tokens,
    Files,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::Empty => "Write something first.",
            Refusal::TooLong => "That message is too long. Keep it under 4000 characters.",
            Refusal::Rate => {
                "That is a lot of messages in a short time. Wait a while, then send it."
            }
            Refusal::Tokens => "The helper has done all it can for you today. It is back tomorrow.",
            Refusal::Files => "At most five files go with one message.",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Refusal::Empty => "empty",
            Refusal::TooLong => "message_chars",
            Refusal::Rate => "messages_per_10_minutes",
            Refusal::Tokens => "tokens_per_person_per_day",
            Refusal::Files => "files_per_message",
        }
    }
}

/// Whether a message of `chars` characters with `files` files may be sent
/// by a person who sent `recent` messages in the last ten minutes.
pub fn may_send(limit: u32, recent: u64, chars: usize, files: usize) -> Result<(), Refusal> {
    if chars == 0 && files == 0 {
        return Err(Refusal::Empty);
    }
    if chars > MESSAGE_CHARS {
        return Err(Refusal::TooLong);
    }
    if files > FILES_PER_MESSAGE {
        return Err(Refusal::Files);
    }
    if recent >= u64::from(limit) {
        return Err(Refusal::Rate);
    }
    Ok(())
}

/// Whether a model call may start for a person who used `used` tokens
/// today.
pub fn may_call(limit: u64, used: u64) -> Result<(), Refusal> {
    if used >= limit {
        Err(Refusal::Tokens)
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------- words

/// A new chat's title from its first words.
pub fn title_from(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 40 {
        format!("{}...", one.chars().take(38).collect::<String>())
    } else {
        one
    }
}

/// A ticket's title from what a person said.
pub fn short_title(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 60 {
        format!("{}...", one.chars().take(57).collect::<String>())
    } else {
        one
    }
}

// ---------------------------------------------------------------- drafts

/// The most sub-tickets one draft holds.
pub const SUBS_MAX: usize = 10;

/// How a draft is filed: one ticket, or an epic of its parts (D11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    One,
    Epic(usize),
}

/// A draft's shape from its kind and its sub-tickets, each a title and a
/// body, or why the draft is refused. A problem is one ticket. An idea of
/// two or more separable parts is an epic of them; one part alone is the
/// ticket itself. Each part says what it is and when it is done, so it can
/// be built and reviewed on its own.
pub fn draft_shape(kind: &str, subs: &[(&str, &str)]) -> Result<Shape, &'static str> {
    match subs.len() {
        0 => Ok(Shape::One),
        _ if kind == "problem" => Err("a problem is one ticket, with no sub-tickets"),
        1 => Err("one part is one ticket: draft it with no sub-tickets"),
        n if n > SUBS_MAX => Err("at most ten sub-tickets: join the smaller ones"),
        n if subs
            .iter()
            .all(|(_, body)| names_part(body, "what") && names_part(body, "done when")) =>
        {
            Ok(Shape::Epic(n))
        }
        _ => Err("give each sub-ticket a What and a Done when"),
    }
}

/// Whether some line of a text starts with a part's name, as a heading, in
/// bold or before a colon: "## What", "**Done when:**", "What: ...".
fn names_part(text: &str, name: &str) -> bool {
    text.lines().any(|l| {
        let l = l
            .trim_start_matches(|c: char| c == '#' || c == '*' || c == '_' || c.is_whitespace())
            .to_lowercase();
        l.strip_prefix(name)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()))
    })
}

/// How a note names a press: "@alice pressed try again on #431".
pub fn press_words(kind: &str) -> &'static str {
    match kind {
        "start" => "approve",
        "retry" => "try again",
        "top" => "move to the front",
        "hold" => "hold",
        "release" => "release",
        "plan" => "ask for a blueprint",
        "refine" => "refine",
        "answer" => "answer",
        "reply" => "reply to the planner",
        _ => "a press",
    }
}

/// The label of a press on its button. `said` is what the press posts
/// on the ticket: an answer's choice or a hold's reason. A hold's reason
/// is on the button, so the person sees every word that goes out before
/// they press (AGENTS rule 3; the helper may have been led by ticket text).
pub fn press_label(kind: &str, said: Option<&str>) -> String {
    match (kind, said) {
        ("answer", Some(c)) => c.to_owned(),
        ("hold", Some(r)) => format!("Hold, saying: {r}"),
        ("reply", Some(w)) => format!("{REPLY}: {w}"),
        ("reply", None) => REPLY.to_owned(),
        ("start", _) => "Approve".to_owned(),
        ("retry", _) => "Try again".to_owned(),
        ("top", _) => "Move to the front".to_owned(),
        ("hold", _) => "Hold".to_owned(),
        ("release", _) => "Lift the hold".to_owned(),
        ("plan", _) => "Ask for a blueprint".to_owned(),
        ("refine", _) => "Refine".to_owned(),
        _ => "Answer".to_owned(),
    }
}

pub const PRESS_KINDS: [&str; 9] = [
    "start", "hold", "release", "top", "retry", "plan", "refine", "answer", "reply",
];

// ---------------------------------------------------------------- closing

/// The ways a person closes a ticket (D15), as the tracker names them.
/// Closing is not among [`PRESS_KINDS`]: the helper never offers it, and
/// only the page's own dialog sends it, after asking first.
pub const CLOSE_REASONS: [&str; 3] = ["completed", "not_planned", "duplicate"];
/// The most characters a closing's note has, as industry takes it.
pub const CLOSE_NOTE_CHARS: usize = 2000;

/// A close of ticket `n` as the page sent it, held to industry's shape
/// before it goes out: a known reason, the ticket a duplicate duplicates
/// (required for one, and no other), and a note of at most
/// [`CLOSE_NOTE_CHARS`] characters, none when empty. Nothing else of the
/// page's goes to industry. Err is why, as the person reads it.
pub fn close_request(n: u64, act: &Value) -> Result<Close, String> {
    let Some(reason) = act["reason"].as_str().and_then(CloseReason::of) else {
        return Err("Choose how it is closed: done, not planned or a duplicate.".to_owned());
    };
    let note = match &act["note"] {
        Value::Null => "",
        Value::String(t) => t.trim(),
        _ => return Err("A note is text.".to_owned()),
    };
    if note.chars().count() > CLOSE_NOTE_CHARS {
        return Err(format!("A note is at most {CLOSE_NOTE_CHARS} characters."));
    }
    let of = &act["of"];
    let of = if reason == CloseReason::Duplicate {
        let Some(m) = of.as_u64().filter(|m| *m > 0) else {
            return Err("Name the ticket it duplicates.".to_owned());
        };
        if m == n {
            return Err(format!("#{n} cannot duplicate itself."));
        }
        Some(m)
    } else if !of.is_null() {
        return Err("Only a duplicate names another ticket.".to_owned());
    } else {
        None
    };
    Ok(Close {
        reason,
        of,
        note: (!note.is_empty()).then(|| note.to_owned()),
    })
}

/// How a closing reads after "closed as": "done", "not planned", "a
/// duplicate of #m". `reason` is one of [`CLOSE_REASONS`].
pub fn close_words(reason: &str, of: Option<u64>) -> String {
    match (reason, of) {
        ("duplicate", Some(m)) => format!("a duplicate of #{m}"),
        ("duplicate", None) => "a duplicate".to_owned(),
        ("not_planned", _) => "not planned".to_owned(),
        _ => "done".to_owned(),
    }
}

/// Industry's sentence after a close, in Obeya's words: it says
/// "completed" where the person chose Done.
pub fn close_said(theirs: &str) -> String {
    theirs.replacen(" is closed as completed", " is closed as done", 1)
}

// ------------------------------------------- the blueprint's question (D16)

/// The press that sends the person's own words to the planner while its
/// question waits.
pub const REPLY: &str = "Reply to the planner";
/// The most characters a reply to the planner has, as industry takes it.
pub const REPLY_MAX: usize = 4000;
/// The answer of a blueprint's question that makes its drafted blueprint
/// the ticket's text, as the sample labels it.
pub const UPDATE_ISSUE: &str = "Update this issue";
/// The last answer of a blueprint's question, as the sample labels it: it
/// ends the session, with no turn.
pub const END_SESSION: &str = "End this planning session";
/// What a press the factory has not acted on yet reads on its own button.
pub const SENT_WAITING: &str = "Sent, waiting for the factory";
/// Industry's refusal of the same press again while it waits.
pub const SENT_ALREADY: &str = "That is sent already. The factory acts on it at its next look.";
/// What the helper says when the person's own press started the turn of
/// the blueprint that runs now.
pub const OWN_TURN: &str =
    "Your answer started a new turn of the blueprint; it ends when that turn ends.";

/// The person's words as a reply to the planner: trimmed, 1 to
/// [`REPLY_MAX`] characters, or None.
pub fn reply_of(text: &str) -> Option<String> {
    let t = text.trim();
    (!t.is_empty() && t.chars().count() <= REPLY_MAX).then(|| t.to_owned())
}

/// `text` with its white space made single spaces.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The sentences of a line made one: each runs to a full stop, question
/// or exclamation mark followed by a space, or to the end.
fn sentences(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    let b = line.as_bytes();
    for (i, c) in line.char_indices() {
        if matches!(c, '.' | '?' | '!') && b.get(i + 1) == Some(&b' ') {
            out.push(&line[from..=i]);
            from = i + 2;
        }
    }
    if from < line.len() {
        out.push(&line[from..]);
    }
    out
}

/// Whether `words` are the person's own: one of the lines they wrote, or
/// one or more whole sentences of it in a row, white space aside. Never a
/// part of a sentence, which could say the opposite of what they meant
/// ("drop the cache" out of "Do not drop the cache"). The helper offers a
/// reply to the planner only in the person's words, never its own.
pub fn own_words(words: &str, said: &[&str]) -> bool {
    let w = one_line(words);
    !w.is_empty()
        && said.iter().any(|s| {
            let line = one_line(s);
            let parts = sentences(&line);
            (0..parts.len()).any(|i| (i + 1..=parts.len()).any(|j| parts[i..j].join(" ") == w))
        })
}

/// A press the factory has not acted on yet (D16), in the words a person
/// sees: its kind, an answer's label (none when the question no longer
/// offers its word, D26), and whether it has waited long enough to be
/// made again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting<'a> {
    pub kind: &'a str,
    pub label: Option<&'a str>,
    pub stale: bool,
}

/// Whether `waiting` is the press `kind` with `choice`, an answer's label:
/// the same kind, and for an answer the same label. Another answer is not
/// the same press: it replaces the one that waits. A second reply is the
/// same press, since the factory reads only the newest one.
pub fn same_press(waiting: &Waiting<'_>, kind: &str, choice: Option<&str>) -> bool {
    waiting.kind == kind
        && (kind != "answer" || (waiting.label.is_some() && waiting.label == choice))
}

/// Whether the press `kind` with `choice` waits for the factory now, so it
/// is not offered or made again. A stale one may be made again.
pub fn waits_already(waiting: Option<&Waiting<'_>>, kind: &str, choice: Option<&str>) -> bool {
    waiting.is_some_and(|w| !w.stale && same_press(w, kind, choice))
}

/// What a press names when it says what was sent: an answer's label, the
/// reply, or the press by its button.
fn sent_what(kind: &str, choice: Option<&str>) -> String {
    match (kind, choice) {
        ("answer", Some(c)) => format!("the answer \u{201c}{c}\u{201d}"),
        ("answer", None) => "your answer".to_owned(),
        ("reply", _) => "your reply to the planner".to_owned(),
        _ => press_label(kind, None),
    }
}

/// The quiet line a press leaves once it is sent and waits for the factory.
pub fn pending_said(kind: &str, choice: Option<&str>) -> String {
    let what = sent_what(kind, choice);
    let mut c = what.chars();
    let what = c
        .next()
        .map(|f| f.to_uppercase().chain(c).collect::<String>())
        .unwrap_or_default();
    format!("{what} is sent. The factory acts on it at its next look.")
}

/// What a press that waited long says: the factory has not acted on it
/// yet, and it may be made again.
pub fn stale_said(kind: &str, choice: Option<&str>) -> String {
    format!(
        "The factory has not acted on {} yet. It can be sent again.",
        sent_what(kind, choice)
    )
}

/// Whether a blueprint session is open on a ticket of state `kind`: its
/// blueprint is being drawn, or its question waits. The planner read the
/// ticket's text when the session began and does not read it again.
pub fn blueprint_open(kind: &str) -> bool {
    matches!(kind, "planning" | "question")
}

/// Why a point or a change is not written to ticket `n`'s text while its
/// blueprint session is open, and what reaches the planner instead.
pub fn session_text(n: u64) -> String {
    format!(
        "#{n}'s blueprint session is open, and the planner does not read the ticket's text again until it ends, so a change to the text reaches only a later refine or build. {REPLY} sends it your words instead."
    )
}

/// Whether the turn of the blueprint running on a ticket of state `kind`
/// was started by the person's own press: `newest` is the newest press
/// they made on it from their chats, its kind, an answer's choice and when
/// (ms), `since` when the turn began (s), and `others` when anyone else
/// pressed on the ticket (s), as industry's view lists them. A reply runs
/// a new turn, and so does an answer other than the end of the session.
/// The factory takes a press up at its next look, so the turn began after
/// the press, a minute's difference in clocks aside, and within
/// [`PENDING_STALE_MS`] of it. When the turn's start is not known, or
/// someone else pressed between the press and the turn, it is not said to
/// be the person's.
pub fn own_turn(
    kind: &str,
    newest: Option<(&str, Option<&str>, i64)>,
    since: Option<i64>,
    others: &[i64],
) -> bool {
    let (Some((press, choice, at)), Some(s)) = (newest, since) else {
        return false;
    };
    let starts = press == "reply" || (press == "answer" && choice != Some(END_SESSION));
    let began = s.saturating_mul(1000);
    let near = at <= began + 60_000 && began - at <= PENDING_STALE_MS;
    // A press in the same second as the person's counts as between.
    let between = others
        .iter()
        .any(|o| o.saturating_mul(1000) > at - 1000 && o.saturating_mul(1000) <= began + 60_000);
    kind == "planning" && starts && near && !between
}

/// When anyone other than `login` pressed on a ticket (s), from the chat
/// of its view: industry lists everyone's presses there.
pub fn others_pressed(view: &Value, login: &str) -> Vec<i64> {
    view["chat"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter(|r| r["kind"] == "press" && r["who"].as_str() != Some(login))
                .filter_map(|r| r["at"].as_i64())
                .collect()
        })
        .unwrap_or_default()
}

/// How long industry keeps a press pending before it is stale: 30 minutes.
pub const PENDING_STALE_MS: i64 = 30 * 60_000;

/// The words a helper's answer must not use, with the button's own name
/// for them: the press that has a blueprint drawn is "Ask for a blueprint".
pub fn own_names(text: &str) -> String {
    text.replace("Ask for a plan", "Ask for a blueprint")
        .replace("ask for a plan", "ask for a blueprint")
}

/// Why a frozen ticket is frozen, as a sentence ends: its own work is being
/// planned or built, or, when it is frozen as a part, its epic's is.
pub fn frozen_while(kind: &str) -> &'static str {
    match kind {
        "planning" => "its blueprint is drawn",
        "running" | "refreshing" => "it is being built",
        _ => "its epic is being worked on",
    }
}

/// Presses Obeya never offers on a frozen ticket: a hold and its lifting.
/// Its place in line stays the person's to change (D5).
pub fn frozen_refuses(kind: &str) -> bool {
    matches!(kind, "hold" | "release")
}

/// Why a move to release slot `to` is refused, in industry's words, or
/// None (D8): an epic never goes into the current release, which takes
/// patches only. `epic` is the epic that moves, a ticket of an epic moving
/// it whole, and `from` the slot it is in now: one already in current may
/// still move within it or out.
pub fn epic_refused(epic: Option<u64>, from: Option<&str>, to: &str) -> Option<String> {
    let e = epic?;
    (to == "current" && from != Some("current")).then(|| {
        format!(
            "Epic #{e} goes to the next release or later: the current release takes bugs and chores only."
        )
    })
}

// ------------------------------------------------- a point in the text

/// The press that adds a point agreed in a chat to a ticket's text.
pub const ADD_TO_TICKET: &str = "Add to the ticket";
/// The heading the points go under, in the ticket's text.
pub const AGREED: &str = "Agreed in the chat";
/// The most characters a point has, as industry takes it.
pub const POINT_CHARS: usize = 500;
/// What the helper says when it offers the press: a text change ends a
/// go-ahead, as the factory treats one.
pub const ENDS_GO_AHEAD: &str =
    "Adding it changes the ticket's text, which ends any earlier go-ahead.";

/// The helper's words on a line that offers "Add to the ticket", with
/// [`ENDS_GO_AHEAD`] after them when they do not say it already: the
/// person is told of the go-ahead whatever the model wrote.
pub fn says_go_ahead(text: &str) -> String {
    says_go_ahead_for(text, ENDS_GO_AHEAD)
}

/// The helper's words with `sentence` after them when they do not speak of
/// the go-ahead already.
pub fn says_go_ahead_for(text: &str, sentence: &str) -> String {
    if text.contains("go-ahead") {
        return text.to_owned();
    }
    let said = text.trim_end();
    if said.is_empty() {
        sentence.to_owned()
    } else {
        format!("{said} {sentence}")
    }
}

/// A point for a ticket's text as one line, its white space made single
/// spaces. None when it is empty or longer than [`POINT_CHARS`].
pub fn point_of(text: &str) -> Option<String> {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!one.is_empty() && one.chars().count() <= POINT_CHARS).then_some(one)
}

/// Why a frozen ticket's text is not changed now (A13): its own work, or
/// its epic's, is under way. `kind` is the ticket's own state kind.
pub fn text_frozen(n: u64, kind: &str) -> String {
    format!(
        "#{n} is frozen while {}, so its text stays as it is until that ends.",
        frozen_while(kind)
    )
}

/// A ticket's text with `point` added as a bullet under "## Agreed in the
/// chat": at the end of that section when the heading is there, outside
/// code blocks, else under a new heading at the end. Nothing else changes.
/// Industry does this for a real ticket; the fixture does it with this.
pub fn append_agreed(body: &str, point: &str) -> String {
    let heading = format!("## {AGREED}");
    let bullet = format!("- {point}");
    let lines: Vec<&str> = body.lines().collect();
    let mut fence = false;
    let mut at = None;
    for (i, l) in lines.iter().enumerate() {
        if l.trim_start().starts_with("```") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        match at {
            None if l.trim_end() == heading => at = Some((i, lines.len())),
            Some((h, _)) if l.starts_with("# ") || l.starts_with("## ") => {
                at = Some((h, i));
                break;
            }
            _ => {}
        }
    }
    let Some((h, end)) = at else {
        let kept = body.trim_end();
        return if kept.is_empty() {
            format!("{heading}\n\n{bullet}\n")
        } else {
            format!("{kept}\n\n{heading}\n\n{bullet}\n")
        };
    };
    // After the section's last line with words, before any blank lines.
    let last = (h + 1..end)
        .rev()
        .find(|i| !lines[*i].trim().is_empty())
        .unwrap_or(h);
    let mut out: Vec<String> = lines[..=last].iter().map(|l| (*l).to_owned()).collect();
    if last == h {
        out.push(String::new());
    }
    out.push(bullet);
    out.extend(lines[last + 1..].iter().map(|l| (*l).to_owned()));
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// The millwright's actions in a ticket view (A16) that a chat has not told
/// yet, oldest first, as (key, line). `told` holds the keys of the lines
/// already there. Industry words each action ("The millwright put a hold on
/// this.") and tells it by marker, never by login; Obeya only passes it on,
/// and never hides one.
pub fn millwright_news(view: &Value, told: &BTreeSet<String>) -> Vec<(String, String)> {
    let mut seen = BTreeSet::new();
    view["millwright"]["acts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let what = a["what"].as_str()?.trim();
            if what.is_empty() {
                return None;
            }
            let at = match &a["at"] {
                Value::Null => String::new(),
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            let key = format!("{at} {what}");
            (!told.contains(&key) && seen.insert(key.clone())).then(|| (key, what.to_owned()))
        })
        .collect()
}

/// Names as a sentence lists them: "#1", "#1 and #2", "#1, #2 and #3".
pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What was filed, as industry answers it: `number` is the new ticket, or
/// the epic its sub-tickets joined (then no parent is filed), and `subs`
/// the new sub-tickets in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filing<'a> {
    pub number: u64,
    pub subs: &'a [u64],
    pub epic: Option<u64>,
}

impl Filing<'_> {
    /// Sub-tickets that joined an existing epic, with no parent of their own.
    pub fn joined(&self) -> bool {
        !self.subs.is_empty() && self.epic == Some(self.number)
    }

    /// The ticket a blueprint is asked for: the new ticket, or the first of the
    /// sub-tickets that joined an epic.
    pub fn first(&self) -> u64 {
        if self.joined() {
            self.subs[0]
        } else {
            self.number
        }
    }

    fn sub_list(&self) -> String {
        self.subs
            .iter()
            .map(|s| format!("#{s}"))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The note in the chat that the person filed it.
    pub fn note(&self, login: &str) -> String {
        let (n, k) = (self.number, self.subs.len());
        if self.joined() {
            let s = if k == 1 { "" } else { "s" };
            format!(
                "@{login} filed {k} sub-ticket{s} of epic #{n} ({})",
                self.sub_list()
            )
        } else if k == 0 {
            format!("@{login} filed #{n}")
        } else {
            format!(
                "@{login} filed #{n} and {k} sub-tickets ({})",
                self.sub_list()
            )
        }
    }

    /// The helper's first word once it is filed.
    pub fn said(&self) -> String {
        let (n, k) = (self.number, self.subs.len());
        if self.joined() {
            let names: Vec<String> = self.subs.iter().map(|s| format!("**#{s}**")).collect();
            let next = if k == 1 {
                "The next step is a blueprint. Ask for one?"
            } else {
                "They are taken in order. Ask for a blueprint?"
            };
            format!("Filed as {}. {next}", listed(&names))
        } else if k == 0 {
            format!("Filed as **#{n}**. The next step is a blueprint. Ask for one?")
        } else {
            format!(
                "Filed as **#{n}**, with {k} sub-tickets under it. They are taken in order. Ask for a blueprint?"
            )
        }
    }

    /// Where it went, as the helper says it. `epic_title` is None when the
    /// epic's title cannot be read; the epic is still named.
    pub fn place(&self, slot: &str, release: &str, epic_title: Option<&str>) -> String {
        match (self.epic, slot) {
            (Some(e), _) => {
                let who = if self.subs.len() > 1 {
                    "They are"
                } else {
                    "It is"
                };
                let name = epic_title.map_or(format!("#{e}"), |t| format!("#{e} {t}"));
                format!("{who} part of epic **{name}**, in **{release}**. An epic ships as one.")
            }
            (None, "backlog") => format!(
                "It is in the backlog, **{release}**, at the end. It can be moved in **Milestones**."
            ),
            (None, "current") => {
                format!("It is in the current release, **{release}**, as a patch.")
            }
            (None, "next") => format!("It is in the next release, **{release}**."),
            _ => "It is filed. Its release could not be read.".to_owned(),
        }
    }
}

// --------------------------------------------------------------- commands

pub const BUILTIN: [(&str, &str); 6] = [
    ("new", "Start a new ticket"),
    ("needs", "What needs me"),
    ("status", "How the next release is going"),
    ("find", "Search chats and tickets: /find words"),
    ("define", "Define a command: /define name: what it does"),
    ("commands", "See and manage commands"),
];

/// A command's name: lowercase letters, digits and dashes, a letter first,
/// and not a built-in one.
pub fn is_command_name(s: &str) -> bool {
    let mut b = s.bytes();
    s.len() <= 32
        && b.next().is_some_and(|c| c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !BUILTIN.iter().any(|(n, _)| *n == s)
}

/// `/name rest` as (name, rest), when the text starts with a command.
pub fn command_of(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('/')?;
    let end = rest
        .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
        .unwrap_or(rest.len());
    let name = &rest[..end];
    let first_ok = name.bytes().next().is_some_and(|c| c.is_ascii_lowercase());
    first_ok.then(|| (name, rest[end..].trim()))
}

/// `/define name: text` as (name, text).
pub fn definition(arg: &str) -> Option<(&str, &str)> {
    let (name, text) = arg.split_once(':')?;
    let (name, text) = (name.trim(), text.trim());
    let mut b = name.bytes();
    let ok = b.next().is_some_and(|c| c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    (ok && !text.is_empty()).then_some((name, text))
}

// ---------------------------------------------------------------- search

/// A ticket found by a search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub n: u64,
    pub related: bool,
    /// The pull request whose number was asked, when the ticket was found
    /// by it.
    pub pull: Option<u64>,
}

/// Whether `words` are a ticket number or a chat id, which match exactly
/// only.
pub fn exact_only(words: &str) -> bool {
    let w = words.trim().trim_start_matches('#');
    (!w.is_empty() && w.bytes().all(|b| b.is_ascii_digit())) || is_chat_id(w)
}

fn starts_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric())
    })
}

/// The tickets a search finds: those whose title holds the words, whose
/// number starts with the one asked, or whose pull request is the one
/// asked, then those whose title holds a related word at a word's start,
/// marked related.
pub fn search_tickets(words: &str, tickets: &[Ticket]) -> Vec<Found> {
    let q = words.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let number = q.trim_start_matches('#');
    let asked: Option<u64> = number
        .parse()
        .ok()
        .filter(|_| number.bytes().all(|b| b.is_ascii_digit()));
    let near: Vec<String> = if exact_only(&q) {
        Vec::new()
    } else {
        q.split_whitespace().flat_map(related::expand).collect()
    };
    let mut exact = Vec::new();
    let mut close = Vec::new();
    for t in tickets {
        let title = t.title.to_lowercase();
        let pull = asked.filter(|a| t.pulls.contains(a));
        let hit = title.contains(&q)
            || (asked.is_some() && t.n.to_string().starts_with(number))
            || pull.is_some();
        if hit {
            exact.push(Found {
                n: t.n,
                related: false,
                pull,
            });
        } else if near.iter().any(|w| starts_word(&title, w)) {
            close.push(Found {
                n: t.n,
                related: true,
                pull: None,
            });
        }
    }
    exact.extend(close);
    exact
}

/// A short piece of `text` around `word`: 40 characters before, 70 after.
pub fn snippet(text: &str, word: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = one.chars().collect();
    let lower: Vec<char> = one.to_lowercase().chars().collect();
    let w: Vec<char> = word.to_lowercase().chars().collect();
    let at = if w.is_empty() || lower.len() != chars.len() {
        None
    } else {
        (0..chars.len().saturating_sub(w.len() - 1)).find(|i| lower[*i..].starts_with(&w))
    };
    let Some(at) = at else {
        let cut: String = chars.iter().take(110).collect();
        return if chars.len() > 110 {
            format!("{cut}...")
        } else {
            cut
        };
    };
    let from = at.saturating_sub(40);
    let to = (at + w.len() + 70).min(chars.len());
    let mut out = String::new();
    if from > 0 {
        out.push_str("...");
    }
    out.extend(&chars[from..to]);
    if to < chars.len() {
        out.push_str("...");
    }
    out
}

// ------------------------------------- frozen work: where it is, how long

/// The fewest hours an estimate says (D6).
pub const ESTIMATE_FLOOR_HOURS: u64 = 3;
/// The most finished tickets an estimate goes by.
pub const ESTIMATE_PAST_MAX: usize = 10;
/// What a frozen ticket's chat keeps saying.
pub const FROZEN_CANNOT: &str =
    "It cannot be paused or pulled from the production line until the work is done.";

/// How long the work on a frozen ticket takes yet, at the least (D6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    #[serde(rename = "atLeastHours")]
    pub hours: u64,
    /// How many finished tickets it went by.
    pub from: usize,
    /// The work has run longer than tickets usually take.
    pub longer_than_usual: bool,
}

/// The estimate for work under way, never under [`ESTIMATE_FLOOR_HOURS`].
/// `past` holds the planning plus production seconds of finished tickets,
/// newest last; `elapsed` the seconds this ticket's work has run, None when
/// not known; `steps` the step it is on and how many there are. The
/// typical span is the upper quartile of the last ten, so one slow ticket
/// does not decide it and it still errs long. What is left is the typical
/// span less what has run, or the share of steps left if that is more.
pub fn estimate(past: &[i64], elapsed: Option<i64>, steps: Option<(u32, u32)>) -> Estimate {
    let kept: Vec<i64> = past.iter().copied().filter(|s| *s > 0).collect();
    let mut last = kept[kept.len().saturating_sub(ESTIMATE_PAST_MAX)..].to_vec();
    if last.is_empty() {
        return Estimate {
            hours: ESTIMATE_FLOOR_HOURS,
            from: 0,
            longer_than_usual: false,
        };
    }
    last.sort_unstable();
    let rank = (3 * last.len()).div_ceil(4).max(1);
    let typical = last[rank - 1];
    // Unknown counts as nothing run yet: the longer side.
    let by_time = typical.saturating_sub(elapsed.unwrap_or(0).max(0));
    let by_steps = match steps {
        Some((at, total)) if at >= 1 && at <= total => {
            let left = i64::from(total - at + 1);
            let total = i64::from(total);
            typical.saturating_mul(left).saturating_add(total - 1) / total
        }
        _ => 0,
    };
    let left = by_time.max(by_steps);
    if left <= 0 {
        return Estimate {
            hours: ESTIMATE_FLOOR_HOURS,
            from: last.len(),
            longer_than_usual: true,
        };
    }
    let hours = u64::try_from(left)
        .unwrap_or(u64::MAX)
        .div_ceil(3600)
        .max(ESTIMATE_FLOOR_HOURS);
    Estimate {
        hours,
        from: last.len(),
        longer_than_usual: false,
    }
}

/// The estimate in the product's words: the one timing Obeya says (D6).
pub fn estimate_said(e: &Estimate) -> String {
    let hours = format!("at least {} hours more", e.hours);
    let lead = if e.from == 0 {
        format!("There is no finished ticket to go by yet, so it takes {hours}.")
    } else if e.longer_than_usual {
        format!("It is taking longer than tickets usually do; it takes {hours}.")
    } else if e.from == 1 {
        format!("Going by the last finished ticket, it takes {hours}.")
    } else {
        format!(
            "Going by the last {} finished tickets, it takes {hours}.",
            e.from
        )
    };
    format!("{lead} It may take longer.")
}

/// How long a finished ticket's work took, planning plus production, in
/// seconds, from industry's view of it. None when it is not finished or the
/// view does not say.
pub fn took(view: &Value) -> Option<i64> {
    if view["state"]["kind"] != json!("done") {
        return None;
    }
    let spans: Vec<i64> = view["progress"]["detail"]["rows"]
        .as_array()?
        .iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|p| p["kind"] == json!("took"))
        .filter_map(|p| p["seconds"].as_i64())
        .collect();
    (!spans.is_empty()).then(|| spans.iter().sum())
}

/// Where the work on a ticket stands, as industry's view says it. What
/// cannot be read stays None, never guessed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub doing: Option<String>,
    pub step: Option<(u32, u32)>,
    pub turn: Option<u32>,
    pub round: Option<(u32, Option<u32>)>,
    /// When the step or the turn began, in seconds since the epoch.
    pub since: Option<i64>,
}

impl Progress {
    pub fn json(&self) -> Value {
        json!({
            "doing": self.doing,
            "step": self.step.map(|(at, total)| json!({"at": at, "total": total})),
            "turn": self.turn,
            "round": self.round.map(|(at, limit)| json!({"at": at, "limit": limit})),
        })
    }
}

fn small(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|x| u32::try_from(x).ok())
}

/// The facts of industry's progress box: what it is doing, the step, the
/// turn, the round and since when.
pub fn progress_facts(view: &Value) -> Progress {
    let d = &view["progress"]["detail"];
    let parts: Vec<&Value> = d["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .flatten()
        .collect();
    let first = d["rows"][0].as_array();
    let doing = first
        .into_iter()
        .flatten()
        .find(|p| p["kind"] == json!("what"))
        .and_then(|p| p["text"].as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    let step = match (small(&d["ticks"]["at"]), small(&d["ticks"]["total"])) {
        (Some(at), Some(total)) if at >= 1 && at <= total => Some((at, total)),
        _ => None,
    };
    let turn = parts
        .iter()
        .find(|p| p["kind"] == json!("value") && p["pre"] == json!("turn "))
        .and_then(|p| p["value"].as_str())
        .and_then(|v| v.trim().parse().ok());
    let round = parts
        .iter()
        .find(|p| p["kind"] == json!("round"))
        .and_then(|p| Some((small(&p["at"])?, small(&p["limit"]))));
    let since = parts
        .iter()
        .find(|p| p["kind"] == json!("since"))
        .and_then(|p| p["at"].as_i64());
    Progress {
        doing,
        step,
        turn,
        round,
        since,
    }
}

/// Where frozen ticket `n` stands, in one or two sentences, ending with
/// [`FROZEN_CANNOT`]. `kind` is its own state kind.
pub fn progress_said(n: u64, kind: &str, p: &Progress) -> String {
    let mut s = if kind == "planning" {
        format!("#{n}'s blueprint is being drawn")
    } else {
        format!("#{n} is being built")
    };
    if kind != "planning"
        && let Some(d) = &p.doing
    {
        let mut c = d.chars();
        let first: String = c
            .next()
            .map(|f| f.to_lowercase().collect())
            .unwrap_or_default();
        s.push_str(&format!(": {first}{}", c.as_str()));
    }
    match (p.step, p.turn) {
        (Some((at, total)), _) => s.push_str(&format!(", at step {at} of {total}")),
        (None, Some(t)) => s.push_str(&format!(", on turn {t}")),
        _ => {}
    }
    format!("{s}. {FROZEN_CANNOT}")
}

/// Whether a line asks something: it ends in a question mark or starts
/// with a question word.
pub fn asks(text: &str) -> bool {
    let t = text.trim();
    if t.ends_with('?') {
        return true;
    }
    let first = t
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("")
        .to_lowercase();
    matches!(
        first.as_str(),
        "how" | "when" | "what" | "where" | "why" | "is" | "will" | "can" | "does" | "who"
    )
}

/// What the helper says when it keeps a person's line for when the work on
/// ticket `n` is done. `kind` is the ticket's own state kind.
pub fn kept_said(n: u64, kind: &str) -> String {
    if own_frozen(kind) {
        let what = if kind == "planning" {
            "'s blueprint is being drawn"
        } else {
            " is being built"
        };
        format!(
            "Kept. #{n}{what}, so its work cannot be paused or changed now. This is answered when the work is done."
        )
    } else {
        format!(
            "Kept. {} This is answered when that work is done.",
            text_frozen(n, kind)
        )
    }
}

// ------------------------------------------------------- plugin skills

/// The most of the plugin skills' text a turn's instructions hold, in bytes.
pub const SKILL_BYTES: usize = 8192;
/// The heading of a plugin's section in the system prompt, before its label.
pub const FROM_THE_PLUGIN: &str = "\n## From the plugin ";
/// What every plugin's section says first.
pub const FROM_A_PLUGIN: &str = "These instructions come from a plugin the factory's people granted. Your rules above come first: where these differ, follow yours.";

/// The plugin skills one turn's instructions hold (D14). A turn whose
/// instructions hold any is shaped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shaping {
    /// One section per plugin, headed with its label, its name and its pin.
    /// Empty with no skills.
    pub section: String,
    /// `<plugin>@<commit>:<id>` of each skill in it, in order.
    pub skills: Vec<String>,
    /// Each plugin's label, once, in order: what "Shaped with" names.
    pub labels: Vec<String>,
}

impl Shaping {
    pub fn shaped(&self) -> bool {
        !self.labels.is_empty()
    }

    /// Adds the labels an earlier turn of the chat was shaped with: a chat
    /// once shaped stays shaped, even when this turn's skills cannot be read.
    pub fn keep(&mut self, earlier: impl IntoIterator<Item = String>) {
        for l in earlier {
            if !self.labels.contains(&l) {
                self.labels.push(l);
            }
        }
    }
}

/// Whether industry's answer of plugin skills holds together, so it may be
/// used: API 1, for Obeya's chat, each skill granted for it, its text as its
/// sha256 says and with no control character but a newline, and its names
/// not empty and with none at all, so none starts a heading of its own.
pub fn skills_hold(a: &crate::answers::Skills) -> bool {
    let name = |s: &str| !s.trim().is_empty() && !s.chars().any(char::is_control);
    a.api == 1
        && a.chat == "obeya"
        && a.skills.iter().all(|s| {
            s.chats.iter().any(|c| c == "obeya")
                && s.sha256 == crate::hex(&crate::sha256(s.text.as_bytes()))
                && !s.text.chars().any(|c| c.is_control() && c != '\n')
                && [&s.plugin, &s.label, &s.commit, &s.id]
                    .iter()
                    .all(|x| name(x))
        })
}

/// The section for `skills`, with at most `cap` bytes of their text: taken
/// in order while they fit, so the first that does not ends the list and no
/// skill is cut.
pub fn shaping(skills: &[crate::answers::Skill], cap: usize) -> Shaping {
    let mut taken = Vec::new();
    let mut used = 0;
    for s in skills {
        used += s.text.trim().len();
        if used > cap {
            break;
        }
        taken.push(s);
    }
    let mut out = Shaping {
        skills: taken
            .iter()
            .map(|s| format!("{}@{}:{}", s.plugin, s.commit, s.id))
            .collect(),
        ..Shaping::default()
    };
    let mut plugins: Vec<&str> = Vec::new();
    for s in &taken {
        if !plugins.contains(&s.plugin.as_str()) {
            plugins.push(&s.plugin);
        }
    }
    for p in plugins {
        let mine: Vec<_> = taken.iter().filter(|s| s.plugin == p).collect();
        let texts: Vec<&str> = mine.iter().map(|s| s.text.trim()).collect();
        let pin: String = mine[0].commit.chars().take(12).collect();
        out.section.push_str(&format!(
            "{FROM_THE_PLUGIN}{} ({p} at {pin})\n\n{FROM_A_PLUGIN}\n\n{}\n",
            mine[0].label,
            texts.join("\n\n")
        ));
        out.labels.push(mine[0].label.clone());
    }
    out
}

/// What the logbook says in place of an answer a plugin shaped.
pub const SHAPED_STAYS: &str = "(An answer shaped by a plugin stays in the chat.)";

/// Why a hold on ticket `n` is not offered in a turn shaped with `labels`:
/// it posts its reason in one press, with no label to say what shaped it.
pub fn shaped_refused(n: u64, labels: &[String]) -> String {
    format!(
        "Holding #{n} would post its reason on the ticket in one press, without saying it was shaped with {}, so it is not offered here. Hold it from the actions under the box, with a reason of your own.",
        labels.join(", ")
    )
}

// ------------------------------------------------ a change to the text

/// The press that changes what a ticket does, as shown first.
pub const CHANGE_TICKET: &str = "Change the ticket";
/// What the helper says when it offers that press.
pub const CHANGE_ENDS_GO_AHEAD: &str = "Changing the ticket's text ends any earlier go-ahead.";
/// The most characters a changed text has: a draft's limit, under
/// industry's 60,000 bytes.
pub const CHANGE_CHARS: usize = 20_000;

/// A ticket's title and text as a change would leave them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub title: String,
    pub body: String,
}

/// The change asked for, checked: a title of one line of 1 to 256
/// characters (the one there when none is given), a text of at most
/// [`CHANGE_CHARS`], and something that differs from what is there.
pub fn edit_of(
    title_was: &str,
    was: &str,
    title: Option<&str>,
    body: &str,
) -> Result<Edit, &'static str> {
    let title = title
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(title_was.trim());
    if title.is_empty() || title.chars().count() > 256 || title.contains('\n') {
        return Err("give a title of one line, at most 256 characters");
    }
    let body = body.trim();
    if body.is_empty() {
        return Err("give the ticket's whole text, with the change");
    }
    if body.chars().count() > CHANGE_CHARS {
        return Err("the text is too long");
    }
    if title == title_was.trim() && body == was.trim() {
        return Err("that is the text as it is");
    }
    Ok(Edit {
        title: title.to_owned(),
        body: body.to_owned(),
    })
}

/// What a change was made from, to tell later whether the text changed
/// since: the SHA-256 of the title and the text, in hex.
pub fn text_base(title: &str, text: &str) -> String {
    crate::hex(&crate::sha256(
        format!("{}\n{}", title.trim(), text.trim()).as_bytes(),
    ))
}

/// Why a change proposed earlier is not made now.
pub fn text_stale(n: u64) -> String {
    format!(
        "#{n}'s text changed since this was proposed. Ask again, and the change is made on the text as it is now."
    )
}

/// Why a person may not change ticket `n`'s text.
pub fn not_yours(n: u64) -> String {
    format!("Only the person who filed #{n}, or someone who may triage it, can change its text.")
}

// ---------------------------------------------------------------- session

/// The most of a console piece passed on to a page, in bytes.
pub const SESSION_PIECE_MAX: usize = 64 * 1024;

/// A piece of a ticket's session console as industry answers it, checked and
/// cleaned: `{"run": null}` when nothing has a console, else the run, whether
/// it is live, where the piece starts and where the next one does, and its
/// text with control characters but newline and tab taken out. None when the
/// piece does not hold.
pub fn session_piece(answer: &Console) -> Option<Value> {
    let p = match answer {
        Console::NoRun(_) => return Some(json!({"run": null})),
        Console::Piece(p) => p,
    };
    let run = Some(p.run.as_str()).filter(|r| !r.is_empty() && r.len() <= 100)?;
    let (live, offset, next, text) = (p.live, p.offset, p.next, p.text.as_str());
    if next < offset || text.len() > SESSION_PIECE_MAX {
        return None;
    }
    let size = p.size.unwrap_or(next);
    let clean: String = text
        .chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .collect();
    Some(
        json!({"run": run, "live": live, "offset": offset, "next": next, "size": size.max(next), "text": clean}),
    )
}
