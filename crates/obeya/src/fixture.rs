//! The fixture world (spec section 13): the real program with industry, the
//! model and the person's store replaced by the prototype's sample data, its
//! timings and its canned answers. For the oracle, and for the owner to
//! click through. `tehas-obeya serve --fixture` only; nothing here is
//! reachable in a real Obeya.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc, watch};

use crate::tools::Tool;
use crate::turn;
use crate::web::Fixture;
use obeya_adapters::industry::read::{self, NO_RELEASES};
use obeya_core::answers::{
    self, Access, Answered, Applied, Board, Changed, Comment, Console, Flow, Hint, Me, Placed,
    Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken, TextAdded, Ticket,
    Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CloseReason, CommentAsk, FileAsk, MoveAsk, Place, Press, PressKind,
    ReleaseKind, ReportAsk,
};
use obeya_core::decide;
use obeya_core::decide::releases::Slot;
use obeya_core::decide::state::{BoardStage, Kind};
use obeya_core::outcomes::{Down, Fail};
use obeya_port::Fut;
use obeya_port::industry::{Industry, On};
use obeya_port::memory::Memory;
use obeya_port::model::{Answer, Args, Failure, Message, Model, ToolCall, ToolSpec};
use obeya_port::store::{
    Action, ChatKind, Choice, Choices, Command, Draft, Filed, LineData, Speaker,
};
use obeya_store::Store;

pub const FACTORY: &str = "acme-web";
pub const LOGIN: &str = "alice";
const PRESS: Duration = Duration::from_millis(800);
const FILING: Duration = Duration::from_millis(1100);
const MOVES_AFTER: Duration = Duration::from_millis(1600);
const CHOICE: Duration = Duration::from_millis(350);
/// The prototype proposes a plan at once; a short wait still shows the press
/// is busy, and a reload of a proposed plan shows it within the oracle's look.
const PLAN: Duration = Duration::from_millis(200);
const CAP: usize = 10;
/// The release Auto release fills, the only one with a cap.
const NEXT: usize = 1;
/// The text of the sample chat's line of a kind Obeya does not know, as
/// the prototype draws it (D31).
const CARD: &str = "Open tickets by stage: 3 in line, 2 being built, 2 in review.";
/// The ticket the millwright asks about, and what it did there before. No
/// scenario of the prototype's looks at it; the ask guard (A15) and the
/// millwright's actions (A16) are shown on it.
const ASKED: u64 = 435;
const ASK_QUESTION: &str =
    "The review found the scroll place is lost on a slow phone. Merge as it is, or wait for a fix?";
const ASK_OPTIONS: [&str; 2] = ["Merge as it is", "Wait for a fix"];
const ASK_ACT: &str = "The millwright asked the factory to try again.";

/// How long the sample's finished tickets took, planning and production, in
/// seconds: the prototype's `PAST`, which its estimate goes by (D6).
const TOOK: [(u64, i64, i64); 6] = [
    (409, 1800, 6000),
    (410, 2100, 7800),
    (411, 2460, 8760),
    (416, 2400, 10200),
    (422, 3000, 13800),
    (423, 3600, 15600),
];

/// The seeded answer about #427: where it stands and the estimate, with no
/// hopeful date (D6).
const SEEDED_427: &str = "#427 is being built: writing the code, at step 6 of 11. It cannot be paused or pulled from the production line until the work is done. Going by the last 6 finished tickets, it takes at least 5 hours more. It may take longer.";

/// What industry's sync pass sends when it ends, as its `Change::Queue`
/// does: read the queue, the tickets and the releases again, and no
/// ticket's own hint. A ticket's state changes only there, and every state
/// is in the releases basis.
const SYNC_PASS: [Hint; 3] = [Hint::Queue, Hint::Tickets, Hint::Releases];

/// The prototype's sample news: when, which ticket, its state then.
const NEWS: [(u64, u64, &str); 5] = [
    (8000, 427, "review"),
    (16000, 429, "build"),
    (26000, 424, "ship"),
    (36000, 440, "review"),
    (48000, 427, "ship"),
];

const TICKETS: [(u64, &str, &str); 32] = [
    (406, "Copy keeps the line breaks", "ship"),
    (407, "Newer browser for the checks", "ship"),
    (409, "Wizard reads the repository's labels", "ship"),
    (410, "Scope question in the first step", "ship"),
    (411, "Draft shows what is out of scope", "ship"),
    (427, "Wizard keeps answers across a reload", "build"),
    (428, "Copy for the scope step", "queue"),
    (429, "Wizard test for a private repository", "plan"),
    (416, "Count requests per window", "ship"),
    (418, "Decide what a limit counts", "ask"),
    (419, "429 answer with Retry-After", "queue"),
    (420, "Limit shown on the ticket page", "queue"),
    (422, "Tokens for the dark set", "ship"),
    (423, "Mode button remembers the choice", "ship"),
    (424, "Charts read in dark", "review"),
    (431, "Index ticket titles and bodies", "stop"),
    (432, "Search box in the top bar", "queue"),
    (437, "Collect the week's merged work", "queue"),
    (440, "Footer overlaps the chat on phones", "build"),
    (425, "Remove the old wizard route", "approve"),
    (435, "Theme switch keeps scroll place", "review"),
    (443, "Ticket page shows who asked", "queue"),
    (444, "Friendlier empty states", "queue"),
    (445, "Release notes from merged work", "queue"),
    (446, "Keyboard shortcuts in the chat", "queue"),
    (450, "Export tickets to a spreadsheet", "queue"),
    (451, "Weekly summary in the chat", "queue"),
    (452, "Notify when a ticket is finished", "queue"),
    (453, "Sign in with an email link", "queue"),
    (455, "Undo for a sent message", "queue"),
    (456, "Show who else is viewing a ticket", "queue"),
    (457, "Faster first load of the console", "queue"),
];

const EPICS: [(usize, u64, &str, &[u64]); 9] = [
    (
        1,
        412,
        "Ticket wizard asks about scope",
        &[409, 410, 411, 427, 428, 429],
    ),
    (
        1,
        415,
        "Rate limits on the ticket API",
        &[416, 418, 419, 420],
    ),
    (1, 421, "Dark mode for the dashboard", &[422, 423, 424]),
    (2, 430, "Search across tickets and chats", &[431, 432]),
    (2, 436, "Weekly report by email", &[437, 451]),
    (2, 447, "Exports and reports", &[445, 450]),
    (2, 448, "Nicer first visit", &[443, 444]),
    (2, 449, "Notifications", &[452]),
    (2, 454, "Easier sign-in", &[453, 446]),
];

/// The prototype's releases: current, the latest release, which takes
/// patches; next, the minor the factory works toward; and the backlog.
const RELEASES: [(Slot, &str, &str, u64); 3] = [
    (Slot::Current, "0.8 Hiljainen Hirvi", "0.8", 4),
    (Slot::Next, "0.9 Ripeä Ilves", "0.9", 5),
    (Slot::Backlog, "0.10 Kirkas Kettu", "0.10", 7),
];

/// The patches in the current release: the prototype's `PATCHES`, a bug and
/// a chore finished since it was made, and one a person pulled in.
const PATCHES: [u64; 3] = [406, 407, 440];

const URGENT: [u64; 3] = [440, 435, 455];
/// The tickets whose pull request has a preview up, and its address: the
/// prototype's `PREVIEWS` (A22). The other ticket the news makes ready to
/// merge, #427, has none.
const PREVIEWS: [(u64, &str); 3] = [
    (424, "https://uat-454.acme.tehas/"),
    (435, "https://uat-465.acme.tehas/"),
    (440, "https://uat-470.acme.tehas/"),
];
/// Tickets the fixture's person filed.
const ALICES: [u64; 7] = [418, 431, 425, 427, 412, 421, 436];

/// The phase the sample plugin adds to a ticket's flow (D28, D32), as the
/// prototype names its state, and the ticket in it. Industry sends it as the
/// kind `phase` with its label.
const PHASE: &str = "audit-review";
const PHASE_LABEL: &str = "tehas:p-audit-review";
/// The commit of the sample plugin that answers #418's question (D34).
const PLUGIN_COMMIT: &str = "5a3c1e0d9b8f7a6e5d4c3b2a1f0e9d8c7b6a5f4e";
const PHASED: u64 = 457;

/// Industry's state kind for a prototype state.
fn kind_of(state: &str) -> Kind {
    match state {
        PHASE => Kind::Phase,
        "plan" => Kind::Planning,
        "build" => Kind::Running,
        "review" => Kind::InReview,
        "stop" => Kind::NeedsPerson,
        "ship" => Kind::Done,
        "ask" => Kind::Question,
        "approve" => Kind::NotReady,
        _ => Kind::Queued,
    }
}

/// Urgent (A11): a problem, a paused or stopped run, a wait on a person
/// other than an approval, or the label `urgent`. A ticket that only waits
/// for its go-ahead is not urgent.
pub fn urgent(kind: &str, labels: &[String]) -> bool {
    let problem = labels
        .iter()
        .any(|l| l.eq_ignore_ascii_case("bug") || l.eq_ignore_ascii_case("urgent"));
    problem || matches!(Kind::of(kind), Kind::NeedsPerson | Kind::Question)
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

/// The heading the points go under, in the ticket's text.
const AGREED: &str = "Agreed in the chat";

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

fn says(kind: &str) -> &'static str {
    match Kind::of(kind) {
        Kind::Planning => "Drawing the blueprint",
        Kind::Running => "Being worked on",
        Kind::InReview => "Waiting for a merge",
        Kind::NeedsPerson => "Stopped, needs a person",
        Kind::Question => "Waiting on an answer",
        Kind::NotReady => "Not assigned",
        Kind::Done => "Done",
        Kind::Phase => "In tehas:p-audit-review",
        _ => "Waiting its turn",
    }
}

/// Industry's `state` for a ticket: a phase carries its label (D32).
#[derive(Serialize)]
struct StateOf {
    kind: String,
    says: &'static str,
    tone: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    phase: Option<&'static str>,
}

/// Industry's `state` for `kind`, written by its word.
fn state_of(kind: &Kind) -> StateOf {
    let word = kind.word();
    StateOf {
        kind: word.to_owned(),
        says: says(word),
        tone: tone(word),
        phase: (*kind == Kind::Phase).then_some(PHASE_LABEL),
    }
}

/// Whether the factory is working on a ticket in prototype state `state`:
/// planning, building, or in the plugin's phase (D32). The prototype's
/// `isFrozen`.
fn busy(state: &str) -> bool {
    matches!(state, "plan" | "build" | PHASE)
}

/// Why industry's `/change` refuses a ticket by its own state, in its
/// words (its wizard's `change`).
const OWN_RUNS: &str =
    "a cycle, a blueprint turn or a refresh runs on it. Change it when that stops.";

/// Why ticket `n`'s own text is not changed while it is planned or built,
/// in industry's words.
fn being_built(n: u64) -> String {
    format!("#{n} is being blueprinted or built. Its text can change once that ends.")
}

/// Obeya's kind for a prototype state, as it reads industry's.
fn obeya_kind(state: &str) -> String {
    let kind = kind_of(state);
    decide::state::kind_of(kind.word(), (kind == Kind::Phase).then_some(PHASE_LABEL))
}

fn tone(kind: &str) -> &'static str {
    match Kind::of(kind) {
        Kind::Planning | Kind::Running | Kind::Refreshing | Kind::Phase => "run",
        Kind::Question | Kind::NeedsPerson => "ask",
        Kind::Held | Kind::Waits | Kind::Blocked | Kind::InReview => "wait",
        Kind::Queued => "go",
        _ => "idle",
    }
}

#[derive(Clone)]
struct Item {
    title: String,
    state: String,
    epic: bool,
    parts: Vec<u64>,
    parent: Option<u64>,
}

/// Why industry's queue refuses a plan or a refine on a ticket in prototype
/// state `now`, in its words.
fn refused_why(now: &str) -> &'static str {
    match now {
        "ask" => "A question waits for an answer first.",
        "stop" => "It stopped. Try it again first.",
        "review" => "Its pull request waits for a merge.",
        _ => "This ticket is done.",
    }
}

/// The release presses (D10), in industry's words (`milestones::offers`).
const WAITS: &str = "A version bump waits to be released.";
const OTHER_WAITS: &str = "Another version bump waits to be released.";
const PREPARE_FIRST: &str = "Prepare the release first.";
/// The version bump a press prepares, and its preview.
const BUMP: u64 = 480;
const BUMP_UAT: &str = "https://uat-480.acme.tehas/";
/// What the sample's patch holds once prepared, by its tickets' kinds:
/// current's own finished bug and chore, as a patch takes no features (D8).
const PATCH_CHANGES: [(u64, &str); 2] = [(406, "bug"), (407, "chore")];
/// The sample patch's notes. Industry's bump writes none; the fixture does,
/// so the page's Markdown for them is shown.
const PATCH_NOTES: &str = "Fixes merged since **0.8.0**.";

/// The release roll (D13, tehas-industry#1512), in industry's words.
const ROLL_OFF: &str = "A person prepares each release: rolling forward is off.";
const NOTHING_CLOSED: &str = "Nothing is closed since the latest release.";
const PATCH_FIRST: &str = "The patch release goes first.";
/// How long before the sample's reset its patch was prepared on its own.
const ROLLED_AGO: i64 = 12 * 60_000;
/// The ticket that moved on to the next release before the patch rolled.
const MOVED_ON: u64 = 440;

/// The sample a fresh world plays (`/fixture/reset`). With `unplanned`,
/// the factory plans no releases; without `presses`, its board's answer
/// leaves the release presses out, one that does not read (D24); without
/// `managed`, the factory is kept by labels alone, as industry shows one
/// (D25): its tickets unmanaged, no press on a ticket listed and each one
/// refused, and no releases planned; `rolling` says whether its releases
/// roll on their own; `plugins`, the plugin skills it serves (the sample
/// plugin also adds the phase #457 is in, D28); `blueprint`, the sample of
/// a drafted blueprint whose question waits (D16); without `changes`,
/// industry could not read [`CHANGES_UNREAD`]'s pull requests and its view
/// says so, with none drawn; `left_out`, tickets and releases answers that
/// leave out the tickets of [`LEFT_OUT`] and list them in `left_out` (OB-66).
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub unplanned: bool,
    pub presses: bool,
    pub changes: bool,
    pub managed: bool,
    pub rolling: Rolling,
    pub plugins: Plugins,
    pub blueprint: Blueprint,
    pub left_out: bool,
}

/// The tickets the `left_out` sample's answers leave out, and why, in the
/// words of industry's samples (tickets.left-out.json). In issue order, as
/// industry sends them. The prototype's `LEFT_OUT`.
pub const LEFT_OUT: [(u64, &str); 2] = [
    (455, "more than the read takes"),
    (456, "the code host's answer could not be read"),
];
/// In the same sample, the ticket whose own read failed, so its row and its
/// ticket on the board say `unread` (industry's reservation, written from
/// it). [`CHANGES_UNREAD`]'s pull requests read in part there, on its row
/// and its view (`changes_unread`).
pub const ROW_UNREAD: u64 = 444;

/// One of [`LEFT_OUT`] as industry lists it.
#[derive(Serialize)]
struct LeftOutRow {
    issue: u64,
    why: &'static str,
}

/// The samples of a ticket whose blueprint is drafted and whose question
/// waits (D16): off, on, or on with the person's reply to the planner sent
/// long ago and not acted on yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blueprint {
    #[default]
    Off,
    On,
    Stale,
}

/// The blueprint sample's ticket: in an epic none of whose tickets is being
/// worked on, so it is not frozen while its question waits.
pub const BLUEPRINTED: u64 = 443;
/// The ticket in review whose pull requests industry could not read, in
/// the sample without `changes`: the prototype's `changesUnread`.
pub const CHANGES_UNREAD: u64 = 424;
/// The reply the stale sample sent long ago.
const STALE_REPLY: &str = "Show nothing for the factory.";
/// How long ago the stale sample's reply was sent (ms).
const STALE_AGO: i64 = 40 * 60_000;
/// How long the sample factory takes to start a turn on a reply.
const REPLY_TAKEN: Duration = Duration::from_millis(8000);

/// The blueprint question's comment, as tehas writes it, its answers as
/// plain text (D26). The prototype's `bpQuestion`.
pub fn bp_question() -> String {
    format!(
        "Blueprint, turn 1: show who opened each ticket.\n\n1. Show the login of the person who opened the ticket under its title.\n2. Link the login to that person's page on the tracker.\n\nOpen point: should a ticket the factory opened itself show the factory's name, or nothing?\n\n- {}\n- {}\n\nAnswer with one of these, or reply in a comment.",
        decide::blueprint::UPDATE_ISSUE,
        decide::blueprint::END_SESSION
    )
}

/// Industry's sentence beside the view once it has an answer.
const ANSWER_SENT: &str = "Your answer is sent to the factory. It acts on it at its next look.";
/// Industry's no to an answer no question waits for.
const NOTHING_WAITS: &str =
    "No question waits on this ticket for that answer, or it does not offer that choice.";

/// What industry's act reads a body as, from its `kind` and whether it
/// says who it is `by`: an answer is `{issue, choice, by}` (D26), and may
/// say its kind; any other press says it, and so does a close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Acted<'a> {
    Press(PressKind),
    Close,
    /// A kind that is neither, as it came; empty when none is said.
    Other(&'a str),
}

impl<'a> Acted<'a> {
    fn of(kind: Option<&'a str>, by: bool) -> Acted<'a> {
        match kind {
            Some(Close::WORD) => Acted::Close,
            Some(k) => PressKind::of(k).map_or(Acted::Other(k), Acted::Press),
            None if by => Acted::Press(PressKind::Answer),
            None => Acted::Other(""),
        }
    }

    /// The press, when it is one.
    fn press(self) -> Option<PressKind> {
        match self {
            Acted::Press(k) => Some(k),
            Acted::Close | Acted::Other(_) => None,
        }
    }

    fn word(self) -> &'a str {
        match self {
            Acted::Press(k) => k.word(),
            Acted::Close => Close::WORD,
            Acted::Other(w) => w,
        }
    }
}

/// The blueprint sample's question as industry gives it: each answer's
/// label and the word it sends (D26).
const BP_ANSWERS: [(&str, &str); 2] = [
    (decide::blueprint::UPDATE_ISSUE, "update"),
    (decide::blueprint::END_SESSION, "end"),
];

/// Where the blueprint sample's question stands: the person's replies, the
/// press the factory has not acted on yet (its kind, an answer's word and
/// when, in ms), and when the turn a reply started began (s).
#[derive(Default)]
struct Asked {
    replies: Vec<String>,
    pending: Option<(PressKind, Option<String>, i64)>,
    turn_at: Option<i64>,
}

/// The samples of a factory whose releases roll forward on their own (D13).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rolling {
    /// A person prepares each release.
    #[default]
    Off,
    /// `[release] roll = "prepare"`.
    On,
    /// Rolls, and the patch was prepared on its own a while ago, once #440
    /// moved on to the next release and 0.8 was done.
    Rolled,
}

/// Industry's refusal of an automatic bump whose release gained `n` tickets
/// since it was prepared: the bump is closed.
fn gained_said(release: &str, n: usize) -> String {
    let what = if n == 1 {
        "a ticket".to_owned()
    } else {
        format!("{n} tickets")
    };
    format!("{release} gained {what} since the bump was prepared. The bump is closed.")
}

/// Industry's sentence for a minor while next has open tickets.
fn open_said(n: usize, release: &str) -> String {
    if n == 1 {
        format!("1 ticket in {release} is still open.")
    } else {
        format!("{n} tickets in {release} are still open.")
    }
}

struct State {
    items: BTreeMap<u64, Item>,
    /// Each release's tickets in work order (epics' parts, not epics).
    order: [Vec<u64>; 3],
    news: bool,
    generation: u64,
    /// Whether the millwright's ask on [`ASKED`] still waits for an answer.
    asking: bool,
    /// The points people added to a ticket's text, in order.
    points: BTreeMap<u64, Vec<String>>,
    /// A ticket's text as a person changed it, the points before it in it.
    bodies: BTreeMap<u64, String>,
    /// A factory that plans no releases: industry answers its release
    /// routes with a 404 that says so.
    unplanned: bool,
    /// A board answer that leaves the release presses out (D24).
    presses_left_out: bool,
    /// Answers that leave out [`LEFT_OUT`] and list it in `left_out` (OB-66).
    left_out: bool,
    /// The kind of release whose version bump is open: "minor" or "patch".
    pending: Option<&'static str>,
    /// The patches released since the sample's 0.8.0.
    patches: u64,
    /// Whether the releases roll forward on their own.
    rolls: bool,
    /// Whether the bump pending was prepared on its own, and when (ms).
    auto: bool,
    prepared_at: Option<i64>,
    /// The tickets on hold, and why: the prototype's `HELD`.
    held: BTreeMap<u64, String>,
    /// The plugin skills the factory serves.
    plugins: Plugins,
    /// The blueprint sample's question, when that sample is on (D16).
    asked: Option<Asked>,
    /// Whether the debug output is on (D17), and whether the person may file
    /// it as an issue.
    experimental: bool,
    reporter: bool,
    /// Each press made, as industry's flow keeps it: (ticket, event).
    presses: Vec<(u64, SentEvent)>,
    /// The debug outputs filed, as they were asked.
    filed: Vec<ReportAsk>,
    /// A factory kept by labels alone, whose tickets industry does not
    /// manage (D25): no actions and no question in a ticket's view, and
    /// every press but a log refused.
    labels_only: bool,
    /// Whether industry could not read [`CHANGES_UNREAD`]'s pull requests.
    changes_unread: bool,
    /// The tickets a person closed: the prototype's `CLOSED`.
    closed: BTreeMap<u64, Closed>,
    /// Each ticket's state as its own cache holds it after a press, ahead
    /// of the sync pass that moves the list and the releases. Industry's
    /// act answers with the ticket after it, and its view shows that at
    /// once (tehas-industry #1799).
    acted: BTreeMap<u64, String>,
}

/// A ticket a person closed (D15): as what, the ticket a duplicate names,
/// the note posted with it, by whom and when, in seconds.
#[derive(Clone)]
struct Closed {
    reason: &'static str,
    of: Option<u64>,
    note: String,
    at: i64,
}

// Industry's answers as the fixture writes them. Each type writes its
// fields in industry's order, so the bytes the port's decoders read are
// those industry sends. A field written as `()` is always null here, and
// `[(); 0]` always an empty list.

/// A refusal: industry's sentence, and the millwright's ask when a comment
/// would answer it (A15).
#[derive(Serialize)]
struct SentRefusal {
    error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    ask: Option<SentAsk>,
}

/// The millwright's ask, in a refusal and in a ticket's view.
#[derive(Serialize)]
struct SentAsk {
    question: &'static str,
    options: [&'static str; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    answers: Option<bool>,
}

/// A ticket's view (`/ticket/<n>`), and a press's or a close's answer
/// with industry's sentence after it.
#[derive(Serialize)]
struct SentView {
    factory: &'static str,
    issue: u64,
    title: String,
    url: String,
    you: &'static str,
    managed: bool,
    state: StateOf,
    lock: Option<&'static str>,
    waits: (),
    question: Option<SentQuestion>,
    stop: (),
    actions: Vec<SentAction>,
    chat: [(); 0],
    logbook: Vec<SentEntry>,
    assistant: SentAssistant,
    progress: Option<SentProgress>,
    text: String,
    walk: SentWalk,
    millwright: SentMillwright,
    preview: Option<SentPreview>,
    pending: Option<SentPending>,
    changes_unread: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    said: Option<String>,
}

/// An answer with only industry's sentence, or nothing: what a press
/// answers when its ticket's view cannot be made.
#[derive(Serialize)]
struct SentSaid {
    #[serde(skip_serializing_if = "Option::is_none")]
    said: Option<String>,
}

#[derive(Serialize)]
struct SentAction {
    kind: &'static str,
    text: &'static str,
    enabled: bool,
    why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasons: Option<[&'static str; 3]>,
}

#[derive(Serialize)]
struct SentQuestion {
    answers: Vec<SentChoice>,
    why: (),
}

#[derive(Serialize)]
struct SentChoice {
    label: &'static str,
    choice: &'static str,
}

/// An entry of a ticket's logbook: the issue as opened, a comment, a
/// plugin's answer, the closing. Written by hand so the keys come in the
/// order the untyped `json!` literals wrote them: `Serialize` puts
/// flattened fields last, and the sample's bytes must not move (D34's
/// fields exist to be unread; a reader could not tell the difference,
/// but the byte snapshot holds the fixture's answers key for key).
struct SentEntry {
    id: String,
    at: i64,
    who: &'static str,
    kind: &'static str,
    answered: Option<SentAnswered>,
    text: String,
    more: u64,
    closing: Option<SentClosing>,
    url: String,
}

impl Serialize for SentEntry {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap as _;
        let n =
            7 + usize::from(self.answered.is_some()) * 3 + usize::from(self.closing.is_some()) * 2;
        let mut m = s.serialize_map(Some(n))?;
        m.serialize_entry("id", &self.id)?;
        m.serialize_entry("at", &self.at)?;
        m.serialize_entry("who", &self.who)?;
        m.serialize_entry("kind", &self.kind)?;
        if let Some(a) = &self.answered {
            m.serialize_entry("how", &a.how)?;
            m.serialize_entry("by", &a.by)?;
            m.serialize_entry("plugin", &a.plugin)?;
        }
        m.serialize_entry("text", &self.text)?;
        m.serialize_entry("more", &self.more)?;
        if let Some(c) = &self.closing {
            m.serialize_entry("reason", &c.reason)?;
            m.serialize_entry("of", &c.of)?;
        }
        m.serialize_entry("url", &self.url)?;
        m.end()
    }
}

/// How a plugin's answer came (D34): fields Obeya does not read.
#[derive(Serialize)]
struct SentAnswered {
    how: &'static str,
    by: &'static str,
    plugin: SentPlugin,
}

#[derive(Serialize)]
struct SentPlugin {
    name: &'static str,
    commit: &'static str,
}

/// The closing, as industry is asked to send it (D15).
#[derive(Serialize)]
struct SentClosing {
    reason: &'static str,
    of: Option<u64>,
}

#[derive(Serialize)]
struct SentAssistant {
    on: bool,
    thinking: bool,
}

#[derive(Serialize)]
struct SentWalk {
    may_withdraw: bool,
    may_change: bool,
}

/// Where the work stands: its stages, and the detail of the one it is at.
#[derive(Serialize)]
struct SentProgress {
    stages: Vec<SentStage>,
    detail: SentDetail,
}

#[derive(Serialize)]
struct SentStage {
    key: &'static str,
    name: &'static str,
    mark: &'static str,
    fact: SentFact,
}

#[derive(Serialize)]
struct SentFact {
    text: String,
}

#[derive(Serialize)]
struct SentDetail {
    at: u64,
    tone: &'static str,
    ask: bool,
    ticks: Option<SentTicks>,
    rows: Vec<Vec<SentCell>>,
}

#[derive(Serialize)]
struct SentTicks {
    at: u64,
    total: u64,
}

/// A cell of the detail's rows, by its kind.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum SentCell {
    What {
        text: String,
    },
    Since {
        pre: &'static str,
        at: i64,
    },
    #[serde(rename = "value")]
    Count {
        pre: &'static str,
        value: &'static str,
        post: &'static str,
    },
    Took {
        pre: &'static str,
        seconds: i64,
    },
    Link {
        pre: &'static str,
        href: String,
        text: String,
        post: &'static str,
    },
    Text {
        text: String,
    },
}

#[derive(Serialize)]
struct SentMillwright {
    ask: Option<SentAsk>,
    acts: Vec<SentAct>,
}

#[derive(Serialize)]
struct SentAct {
    what: &'static str,
    at: (),
}

#[derive(Serialize)]
struct SentPreview {
    url: &'static str,
    state: &'static str,
}

/// The press the factory has not acted on yet (D26).
#[derive(Serialize)]
struct SentPending {
    kind: &'static str,
    choice: Option<String>,
    by: &'static str,
    at: i64,
    stale: bool,
}

/// The open tickets (`/tickets`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SentTickets {
    factory: &'static str,
    managed: bool,
    generated_at: &'static str,
    age: u64,
    tickets: Vec<SentRow>,
    #[serde(rename = "left_out", skip_serializing_if = "Option::is_none")]
    left_out: Option<Vec<LeftOutRow>>,
}

/// A ticket's row in the open list.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SentRow {
    issue: u64,
    title: String,
    url: String,
    author: &'static str,
    created_at: i64,
    state: StateOf,
    hold: Option<SentHold>,
    waits: [(); 0],
    epic: Option<SentPart>,
    is_epic: bool,
    parts: Vec<u64>,
    release: Option<String>,
    queue: (),
    place: (),
    labels: Vec<&'static str>,
    urgent: bool,
    pinned: bool,
    asked: bool,
    pulls: Vec<u64>,
    preview: Option<SentPreview>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unread: bool,
    #[serde(rename = "changes_unread", skip_serializing_if = "std::ops::Not::not")]
    changes_unread: bool,
}

#[derive(Serialize)]
struct SentHold {
    reason: String,
}

/// The epic a ticket is a part of, and which part.
#[derive(Serialize)]
struct SentPart {
    epic: u64,
    part: usize,
}

/// A release's unit: a loose ticket or an epic.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum SentPin {
    Issue(u64),
    Epic(u64),
}

/// The releases (`/releases`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SentBoard {
    slots: Vec<SentSlot>,
    basis: String,
    generated_at: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    release: Option<SentOffers>,
    #[serde(rename = "left_out", skip_serializing_if = "Option::is_none")]
    left_out: Option<Vec<LeftOutRow>>,
}

/// The releases refused with the board beside industry's sentence
/// (`{"board": "refused"}`, OB-107): a shape industry never sends.
#[derive(Serialize)]
struct SentRefusedBoard {
    #[serde(flatten)]
    board: SentBoard,
    error: &'static str,
}

#[derive(Serialize)]
struct SentSlot {
    slot: &'static str,
    number: u64,
    title: &'static str,
    version: &'static str,
    open: usize,
    cap: Option<usize>,
    units: Vec<SentUnit>,
}

#[derive(Serialize)]
struct SentUnit {
    pin: SentPin,
    title: Option<String>,
    fixed: bool,
    frozen: bool,
    urgent: bool,
    pinned: bool,
    tickets: Vec<SentUnitTicket>,
}

#[derive(Serialize)]
struct SentUnitTicket {
    issue: u64,
    title: Option<String>,
    stage: &'static str,
    urgent: bool,
    chosen: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unread: bool,
}

/// The release presses on the board (D24).
#[derive(Serialize)]
struct SentOffers {
    minor: SentOffer,
    patch: SentOffer,
}

#[derive(Serialize)]
struct SentOffer {
    version: String,
    state: &'static str,
    prepare: SentCan,
    release: SentCan,
    pull: Option<SentBump>,
    changes: Vec<SentChange>,
    notes: Option<&'static str>,
    uat: Option<SentUat>,
    roll: SentRoll,
}

#[derive(Serialize)]
struct SentCan {
    can: bool,
    why: Option<String>,
}

/// The version bump's pull request.
#[derive(Serialize)]
struct SentBump {
    number: u64,
    url: String,
}

#[derive(Serialize)]
struct SentChange {
    issue: u64,
    title: Option<String>,
    kind: &'static str,
}

#[derive(Serialize)]
struct SentUat {
    url: &'static str,
    state: &'static str,
}

/// A release's roll (`milestones::offers`).
#[derive(Serialize)]
struct SentRoll {
    mode: &'static str,
    state: &'static str,
    at: Option<String>,
    why: Option<String>,
    auto: bool,
}

/// An Auto release plan (`/releases/plan`).
#[derive(Serialize)]
struct SentPlanned {
    plan: SentPlan,
    moved: usize,
    urgent: usize,
}

#[derive(Serialize)]
struct SentPlan {
    board: SentPlanBoard,
    moves: Vec<SentMove>,
    basis: String,
}

#[derive(Serialize)]
struct SentPlanBoard {
    current: Vec<SentPlanUnit>,
    next: Vec<SentPlanUnit>,
    backlog: Vec<SentPlanUnit>,
}

/// A unit as a plan's board has it: the pin and each ticket's stage and
/// urgency, nothing more.
#[derive(Serialize)]
struct SentPlanUnit {
    pin: SentPin,
    tickets: Vec<SentPlanTicket>,
}

#[derive(Serialize)]
struct SentPlanTicket {
    issue: u64,
    stage: &'static str,
    urgent: bool,
}

#[derive(Serialize)]
struct SentMove {
    pin: SentPin,
    from: &'static str,
    to: &'static str,
    tickets: usize,
    urgent: bool,
}

/// A ticket's flow (`/ticket/<n>/debug`, D17).
#[derive(Serialize)]
struct SentFlow {
    api: u64,
    issue: u64,
    events: Vec<SentEvent>,
    capped: bool,
    unread: [(); 0],
}

/// An event of the flow: when, who, and what by its kind.
#[derive(Clone, Serialize)]
struct SentEvent {
    at: String,
    who: Option<&'static str>,
    #[serde(flatten)]
    what: SentWhat,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum SentWhat {
    Label {
        action: &'static str,
        label: &'static str,
    },
    Comment {
        id: String,
        url: String,
        body: String,
        by_bot: bool,
    },
    Press {
        press_kind: (),
        choice: (),
        words: String,
        wrote: Option<SentWrote>,
        refused: Option<String>,
    },
    Factory {
        from: &'static str,
        plan_line: SentPlanLine,
        turn: u64,
        started: String,
        ended: (),
        input: (),
    },
    StateNow {
        state: &'static str,
    },
}

/// What a press wrote on the tracker.
#[derive(Clone, Serialize)]
struct SentWrote {
    what: &'static str,
    url: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SentPlanLine {
    id: String,
    issue: u64,
    kind: &'static str,
    turn: u64,
    started_at: String,
}

/// A console of the work on a ticket (`/ticket/<n>/session`).
#[derive(Serialize)]
struct SentRun {
    run: String,
    live: bool,
    offset: usize,
    next: usize,
    size: usize,
    text: String,
}

/// No work running on the ticket.
#[derive(Serialize)]
struct SentNoRun {
    run: (),
}

/// The plugin skills (`/skills`, D14).
#[derive(Serialize)]
struct SentSkills {
    api: u64,
    chat: &'static str,
    skills: Vec<SentSkill>,
}

#[derive(Serialize)]
struct SentSkill {
    plugin: &'static str,
    label: &'static str,
    commit: &'static str,
    id: &'static str,
    about: &'static str,
    chats: [&'static str; 1],
    text: &'static str,
    sha256: String,
}

#[derive(Serialize)]
struct SentSession {
    session: &'static str,
}

#[derive(Serialize)]
struct SentLogin {
    login: &'static str,
}

#[derive(Serialize)]
struct SentSignedOut {
    signed_out: bool,
}

#[derive(Serialize)]
struct SentAccess {
    login: &'static str,
    can_read: bool,
    can_file: bool,
    visibility: &'static str,
    allowed: bool,
}

/// Whether the person may file a debug output, and where (D17).
#[derive(Serialize)]
struct SentMayReport {
    can: bool,
    repo: &'static str,
    private: bool,
}

/// A debug output filed as an issue.
#[derive(Serialize)]
struct SentReported {
    url: String,
    number: u64,
    repo: &'static str,
    private: bool,
}

/// A release prepared or released.
#[derive(Serialize)]
struct SentStepped {
    ok: bool,
    said: String,
    version: String,
    pull: SentBump,
}

/// A plan applied.
#[derive(Serialize)]
struct SentApplied {
    ok: bool,
    said: String,
    moved: usize,
}

/// A unit moved.
#[derive(Serialize)]
struct SentPlaced {
    ok: bool,
    said: String,
}

/// A point added to a ticket's text.
#[derive(Serialize)]
struct SentAdded {
    ok: bool,
    url: String,
}

/// A ticket's text changed.
#[derive(Serialize)]
struct SentChanged {
    number: u64,
    changed: bool,
}

/// A comment posted.
#[derive(Serialize)]
struct SentUrl {
    url: String,
}

/// A ticket filed, its sub-tickets, its epic and its release.
#[derive(Serialize)]
struct SentFiled {
    number: u64,
    url: String,
    subs: Vec<SentIssue>,
    epic: Option<u64>,
    release: SentRelease,
}

#[derive(Serialize)]
struct SentIssue {
    number: u64,
    url: String,
}

#[derive(Serialize)]
struct SentRelease {
    slot: &'static str,
    title: &'static str,
}

/// A field of an act's body as industry reads it: left out, of the type it
/// takes, null, or anything else.
#[derive(Default, Deserialize)]
#[serde(untagged)]
enum Came<T> {
    #[default]
    #[serde(skip)]
    Missing,
    Is(T),
    Null(()),
    Other(IgnoredAny),
}

impl<T> Came<T> {
    fn is(&self) -> Option<&T> {
        match self {
            Came::Is(v) => Some(v),
            _ => None,
        }
    }

    /// Whether the body says it at all, null among what it says.
    fn said(&self) -> bool {
        !matches!(self, Came::Missing)
    }

    /// Left out or null.
    fn none(&self) -> bool {
        matches!(self, Came::Missing | Came::Null(()))
    }
}

/// What industry's act reads of a press's or a close's body.
#[derive(Default, Deserialize)]
#[serde(default)]
struct ActBody {
    kind: Came<String>,
    by: Came<String>,
    issue: Came<u64>,
    choice: Came<String>,
    text: Came<String>,
    reason: Came<String>,
    note: Came<String>,
    of: Came<u64>,
}

impl ActBody {
    /// The body of `act` on ticket `n`, as the adapter writes it.
    fn of(n: u64, act: &Act<'_>) -> ActBody {
        let text = |s: &str| Came::Is(s.to_owned());
        match act {
            Act::Press(Press::Reply { text: t }) => ActBody {
                kind: text(PressKind::Reply.word()),
                text: text(t),
                ..ActBody::default()
            },
            Act::Press(Press::Answer(a)) => ActBody {
                issue: Came::Is(n),
                choice: Came::Is(a.choice.word()),
                by: text(&a.by),
                ..ActBody::default()
            },
            // A body that is not an object says nothing.
            Act::Press(Press::AsCame { act, .. }) => wire::<ActBody>(act).unwrap_or_default(),
            Act::Close(close) => ActBody {
                kind: text(Close::WORD),
                reason: text(close.reason.word()),
                of: close.of.map_or(Came::Missing, Came::Is),
                note: close.note.as_deref().map_or(Came::Missing, text),
                ..ActBody::default()
            },
        }
    }

    fn acted(&self) -> Acted<'_> {
        Acted::of(self.kind.is().map(String::as_str), self.by.said())
    }
}

/// The one repository a debug output is filed in, as industry names it.
const REPORT_REPO: &str = "tehas-app/tehas-obeya";

/// The plugin skills the sample factory serves (D14): none, the sample
/// plugin, or an industry that cannot read them, which answers 503.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Plugins {
    #[default]
    None,
    Sample,
    Down,
}

/// The sample plugin's skills, as industry serves them: the prototype's
/// "Spec interview".
fn sample_skills() -> SentSkills {
    let skill = |id: &'static str, about: &'static str, text: &'static str| SentSkill {
        plugin: "specs",
        label: "Spec interview",
        commit: "0123456789abcdef0123456789abcdef01234567",
        id,
        about,
        chats: ["obeya"],
        text,
        sha256: obeya_core::digest::hex(&obeya_core::digest::sha256(text.as_bytes())),
    };
    SentSkills {
        api: 1,
        chat: "obeya",
        skills: vec![
            skill(
                "grill",
                "Interview the person until the ticket has no open decision",
                "## Interview until nothing is assumed\n\nAsk one question at a time, with your recommended answer first.\n",
            ),
            skill(
                "spec",
                "Write the agreed ticket as a specification",
                "## Write the ticket as a specification\n\nProblem, solution, who it is for, decisions, out of scope, acceptance criteria.\n",
            ),
        ],
    }
}

/// What the sample helper adds to a draft's words in a turn the sample
/// plugin shapes: a link, which the page shows as text.
const SHAPED_SAID: &str =
    " It is written as a specification, as [the spec guide](https://example.org/spec-guide) asks.";

/// How industry says a closing after "closed": "as completed", "as not
/// planned", "as a duplicate of #m".
fn industry_how(reason: &str, of: Option<u64>) -> String {
    match (reason, of) {
        ("duplicate", Some(m)) => format!("as a duplicate of #{m}"),
        ("not_planned", _) => "as not planned".to_owned(),
        _ => "as completed".to_owned(),
    }
}

/// The sample's ticket on hold, and why.
const HELD: (u64, &str) = (450, "Waits on the export format");
/// Industry's refusal of a plan or a refine on a held ticket.
const HELD_REFUSED: &str = "It is on hold. Lift the hold first.";
/// Industry's refusal of a press on a ticket of a factory kept by labels
/// alone (D25), as its `ticket_chat::LABELS_ONLY` says it.
const LABELS_ONLY: &str = "This factory's tickets are kept on GitHub alone. Change it there.";

/// A logbook entry with nothing but its id, time, author, kind, text and
/// address.
fn entry(
    id: String,
    at: i64,
    who: &'static str,
    kind: &'static str,
    text: String,
    url: String,
) -> SentEntry {
    SentEntry {
        id,
        at,
        who,
        kind,
        answered: None,
        text,
        more: 0,
        closing: None,
        url,
    }
}

/// A press a ticket's view lists: its kind, its words, and why it is off.
fn rule(kind: PressKind, text: &'static str, enabled: bool, why: Option<&str>) -> SentAction {
    SentAction {
        kind: kind.word(),
        text,
        enabled,
        why: why.map(str::to_owned),
        reasons: None,
    }
}

/// The six stages of a ticket's progress, each with its mark and its fact.
fn stages(marks: [&'static str; 6], facts: [&str; 6]) -> Vec<SentStage> {
    [
        ("idea", "Idea"),
        ("line", "In line"),
        ("plan", "Blueprint"),
        ("prod", "Production"),
        ("review", "Review"),
        ("ship", "Shipped"),
    ]
    .into_iter()
    .zip(marks.into_iter().zip(facts))
    .map(|((key, name), (mark, fact))| SentStage {
        key,
        name,
        mark,
        fact: SentFact {
            text: fact.to_owned(),
        },
    })
    .collect()
}

impl State {
    fn new() -> State {
        let mut items = BTreeMap::new();
        for (n, title, state) in TICKETS {
            items.insert(
                n,
                Item {
                    title: title.to_owned(),
                    state: state.to_owned(),
                    epic: false,
                    parts: Vec::new(),
                    parent: None,
                },
            );
        }
        let mut order: [Vec<u64>; 3] = [PATCHES.to_vec(), Vec::new(), Vec::new()];
        for (rel, n, title, parts) in EPICS {
            items.insert(
                n,
                Item {
                    title: title.to_owned(),
                    state: "queue".to_owned(),
                    epic: true,
                    parts: parts.to_vec(),
                    parent: None,
                },
            );
            for p in parts {
                if let Some(i) = items.get_mut(p) {
                    i.parent = Some(n);
                }
            }
            order[rel].extend_from_slice(parts);
        }
        let placed: BTreeSet<u64> = order.iter().flatten().copied().collect();
        let mut loose: Vec<u64> = TICKETS
            .iter()
            .map(|t| t.0)
            .filter(|n| !placed.contains(n))
            .collect();
        loose.sort_unstable();
        order[2].extend(loose);
        State {
            items,
            order,
            news: false,
            generation: 0,
            asking: true,
            points: BTreeMap::new(),
            bodies: BTreeMap::new(),
            unplanned: false,
            presses_left_out: false,
            left_out: false,
            pending: None,
            patches: 0,
            rolls: false,
            auto: false,
            prepared_at: None,
            held: BTreeMap::from([(HELD.0, HELD.1.to_owned())]),
            plugins: Plugins::None,
            asked: None,
            experimental: false,
            reporter: true,
            presses: Vec::new(),
            filed: Vec::new(),
            labels_only: false,
            changes_unread: false,
            closed: BTreeMap::new(),
            acted: BTreeMap::new(),
        }
    }

    /// Ticket `n` as its own cache holds it: the state a press moved it to
    /// before the sync pass, or the state the list has.
    fn own(&self, n: u64) -> Option<Cow<'_, Item>> {
        let i = self.items.get(&n)?;
        Some(match self.acted.get(&n) {
            Some(state) => Cow::Owned(Item {
                state: state.clone(),
                ..i.clone()
            }),
            None => Cow::Borrowed(i),
        })
    }

    /// Why industry lists Close off on ticket `n`, or refuses it, in its
    /// words, or None: work under way is closed once it ends, an epic once
    /// its tickets are. The prototype's `closeRefused`.
    fn close_refused(&self, n: u64) -> Option<String> {
        let i = self.own(n)?;
        if self.closed.contains_key(&n) || (!i.epic && i.state == "ship") {
            return Some("It is closed already.".to_owned());
        }
        if !i.epic && busy(&i.state) {
            return Some(format!(
                "#{n} is being worked on. It can be closed once that ends."
            ));
        }
        let open = i
            .parts
            .iter()
            .filter(|k| {
                self.items.get(k).is_some_and(|p| p.state != "ship") && !self.closed.contains_key(k)
            })
            .count();
        match open {
            0 => None,
            1 => Some(format!("Epic #{n} has 1 open ticket. Close it first.")),
            k => Some(format!("Epic #{n} has {k} open tickets. Close them first.")),
        }
    }

    /// Ticket `n`'s flow, as industry's debug route answers it (D17): the
    /// label that made it ready, its comments whole, the presses made, the
    /// factory's turn while it plans or builds, and the state it is in now.
    /// Oldest first.
    fn flow(&self, n: u64, now_ms: i64) -> Option<SentFlow> {
        let i = self.own(n)?;
        let i = &*i;
        let v = self.view(n, now_ms)?;
        let secs = |at: i64| obeya_core::bridge::rfc3339(at * 1000);
        let now = now_ms / 1000;
        let mut events = vec![SentEvent {
            at: secs(now - 40 * 3600),
            who: Some(Self::author(n)),
            what: SentWhat::Label {
                action: "added",
                label: "tehas:ready",
            },
        }];
        for e in v.logbook {
            if e.kind == answers::EntryKind::Opened.word() {
                continue;
            }
            events.push(SentEvent {
                at: secs(e.at),
                who: Some(e.who),
                what: SentWhat::Comment {
                    id: e.id,
                    url: e.url,
                    body: e.text,
                    by_bot: e.who == "tehas",
                },
            });
        }
        events.extend(
            self.presses
                .iter()
                .filter(|(k, _)| *k == n)
                .map(|(_, e)| e.clone()),
        );
        if matches!(i.state.as_str(), "plan" | "build") {
            let what = if i.state == "plan" { "plan" } else { "work" };
            let started = secs(now - 3600);
            events.push(SentEvent {
                at: started.clone(),
                who: None,
                what: SentWhat::Factory {
                    from: "factory_sessions",
                    plan_line: SentPlanLine {
                        id: format!("{what}-{n}-1"),
                        issue: n,
                        kind: what,
                        turn: 1,
                        started_at: started.clone(),
                    },
                    turn: 1,
                    started,
                    ended: (),
                    input: (),
                },
            });
        }
        events.push(SentEvent {
            at: secs(now),
            who: None,
            what: SentWhat::StateNow {
                state: says(kind_of(&i.state).word()),
            },
        });
        events.sort_by(|a, b| a.at.cmp(&b.at));
        Some(SentFlow {
            api: 1,
            issue: n,
            events,
            capped: false,
            unread: [],
        })
    }

    fn slot_of(&self, n: u64) -> Option<usize> {
        let key = self.items.get(&n).and_then(|i| {
            if i.epic {
                i.parts.first().copied()
            } else {
                Some(n)
            }
        })?;
        self.order.iter().position(|l| l.contains(&key))
    }

    fn group(&self, n: u64) -> u64 {
        self.items.get(&n).and_then(|i| i.parent).unwrap_or(n)
    }

    /// Why ticket `n`'s text stays as it is (A13), in industry's words, or
    /// None. Industry's `/change` and `/text` both read the synced list
    /// first, with one sentence: it is being planned or built, or a part of
    /// its epic is. Then the ticket's own state, which a press or a cycle's
    /// end moves ahead of the list; there each route has its own sentence,
    /// `own`.
    fn text_frozen(&self, n: u64, own: impl FnOnce() -> String) -> Option<String> {
        if self.items.get(&n).is_some_and(|i| busy(&i.state)) {
            return Some(being_built(n));
        }
        // Industry looks among the epic's parts, never at the epic itself.
        let g = self.group(n);
        if let Some((k, _)) = self
            .items
            .iter()
            .find(|(_, i)| i.parent == Some(g) && busy(&i.state))
        {
            return Some(format!(
                "#{k}, a part of epic #{g}, is being blueprinted or built. \
                 The epic's tickets keep their text until that ends."
            ));
        }
        self.own(n).is_some_and(|i| busy(&i.state)).then(own)
    }

    /// Industry's refusal of a change to ticket `n`'s text: no such ticket,
    /// or its text stays as it is (A13). Each route names its own sentence
    /// for a refusal by the ticket's own state, `own`.
    fn text_refused(&self, n: u64, own: impl FnOnce() -> String) -> Option<Said> {
        if !self.items.contains_key(&n) {
            return Some(refused(404, "There is nothing here by that name."));
        }
        self.text_frozen(n, own).map(|why| refused(409, why))
    }

    fn author(n: u64) -> &'static str {
        if ALICES.contains(&n) || n >= 458 || n == 442 {
            LOGIN
        } else if n % 2 == 1 {
            "bea"
        } else {
            "alice"
        }
    }

    /// The preview of the ticket's pull request, as industry reports it:
    /// none once it is merged.
    fn preview(n: u64, i: &Item) -> Option<SentPreview> {
        PREVIEWS
            .iter()
            .find(|(k, _)| *k == n && i.state != "ship")
            .map(|(_, url)| SentPreview {
                url,
                state: decide::tickets::PREVIEW_UP,
            })
    }

    /// Ticket `n`'s pull request, as the prototype numbers it.
    fn pull(n: u64) -> String {
        format!("https://example.com/acme/acme-web/pull/{}", n + 30)
    }

    /// Where the work stands, as industry's view has it, for a ticket ready
    /// to merge: its stages and the link to its pull request. Other stages
    /// leave it to the page.
    fn progress(n: u64, i: &Item, now: i64) -> Option<SentProgress> {
        let what = |text: &str| SentCell::What {
            text: text.to_owned(),
        };
        // As industry's production() and planning() build them: the step's
        // or the turn's start, which the page counts up from.
        let (stages, at, tone, ask, ticks, rows) = match i.state.as_str() {
            "build" if !i.epic => (
                stages(
                    ["done", "done", "done", "now", "todo", "todo"],
                    ["", "", "", "step 6 of 11", "", ""],
                ),
                3,
                "prod",
                false,
                Some(SentTicks { at: 6, total: 11 }),
                vec![vec![
                    what("Writing the code"),
                    SentCell::Since {
                        pre: "this step ",
                        at: now - 1080,
                    },
                ]],
            ),
            "plan" if !i.epic => (
                stages(
                    ["done", "done", "now", "todo", "todo", "todo"],
                    ["", "", "turn 2", "", "", ""],
                ),
                2,
                "plan",
                false,
                None,
                vec![vec![
                    what("Drawing the blueprint"),
                    SentCell::Count {
                        pre: "turn ",
                        value: "2",
                        post: "",
                    },
                    SentCell::Since {
                        pre: "this turn ",
                        at: now - 720,
                    },
                ]],
            ),
            "ship" if !i.epic => {
                let (_, plan, prod) = TOOK.iter().find(|(k, _, _)| *k == n)?;
                (
                    stages(["done"; 6], ["", "", "", "", "merged", ""]),
                    5,
                    "ship",
                    false,
                    None,
                    vec![
                        vec![what("Shipped")],
                        vec![
                            SentCell::Took {
                                pre: "blueprint ",
                                seconds: *plan,
                            },
                            SentCell::Took {
                                pre: "production ",
                                seconds: *prod,
                            },
                        ],
                    ],
                )
            }
            "review" => (
                stages(
                    ["done", "done", "done", "done", "wait", "todo"],
                    ["", "", "", "", "waits on a person", ""],
                ),
                4,
                "review",
                true,
                None,
                vec![
                    vec![what("Waiting for a person to merge")],
                    vec![SentCell::Link {
                        pre: "",
                        href: Self::pull(n),
                        text: format!("Pull request #{}", n + 30),
                        post: "",
                    }],
                ],
            ),
            _ => return None,
        };
        Some(SentProgress {
            stages,
            detail: SentDetail {
                at,
                tone,
                ask,
                ticks,
                rows,
            },
        })
    }

    fn row(&self, n: u64, i: &Item) -> SentRow {
        let kind = kind_of(&i.state);
        let mut labels: Vec<&str> = if URGENT.contains(&n) {
            vec!["urgent"]
        } else {
            vec![]
        };
        let labels_owned: Vec<String> = labels.iter().map(|l| (*l).to_owned()).collect();
        // Sample labels a tracker might carry, so the logbook shows some.
        // Added after `urgent` is decided from the real rule's labels.
        labels.extend(match n % 3 {
            0 => &["enhancement", "frontend"][..],
            1 => &["enhancement"][..],
            _ => &["search", "backend"][..],
        });
        // Industry names the version of the ticket's milestone, X.Y.Z.
        let release = self.slot_of(n).map(|s| format!("{}.0", RELEASES[s].2));
        let epic = i.parent.map(|e| {
            let part = self
                .items
                .get(&e)
                .and_then(|p| p.parts.iter().position(|x| *x == n))
                .map_or(1, |k| k + 1);
            SentPart { epic: e, part }
        });
        SentRow {
            issue: n,
            title: i.title.clone(),
            url: format!("https://example.com/acme/acme-web/issues/{n}"),
            author: Self::author(n),
            created_at: 1_793_523_600,
            state: state_of(&kind),
            hold: self.held.get(&n).map(|r| SentHold { reason: r.clone() }),
            waits: [],
            epic,
            is_epic: i.epic,
            parts: i.parts.clone(),
            release,
            queue: (),
            place: (),
            labels,
            urgent: urgent(kind.word(), &labels_owned),
            pinned: false,
            asked: n == ASKED && self.asking,
            pulls: Self::pulls(n, i),
            preview: Self::preview(n, i),
            unread: self.row_unread(n),
            changes_unread: self.left_out && n == CHANGES_UNREAD,
        }
    }

    /// Whether ticket `n`'s row says `unread`, in the `left_out` sample.
    fn row_unread(&self, n: u64) -> bool {
        self.left_out && n == ROW_UNREAD
    }

    /// The open pull requests of ticket `n`: those with a preview, as the
    /// prototype's `PULLS` numbers them.
    fn pulls(n: u64, i: &Item) -> Vec<u64> {
        if PREVIEWS.iter().any(|(k, _)| *k == n) && i.state != "ship" {
            vec![n + 30]
        } else {
            Vec::new()
        }
    }

    fn tickets(&self) -> SentTickets {
        // A closed ticket leaves the open list (D15).
        let tickets = self
            .items
            .iter()
            .filter(|(n, _)| !self.closed.contains_key(n) && !self.leaves_out(**n))
            .map(|(n, i)| self.row(*n, i))
            .collect();
        SentTickets {
            factory: FACTORY,
            managed: !self.labels_only,
            generated_at: "2026-11-18T12:00:00Z",
            age: 0,
            tickets,
            left_out: self.left_out_list(),
        }
    }

    /// Whether the answers leave ticket `n` out, as one industry could not read.
    fn leaves_out(&self, n: u64) -> bool {
        self.left_out && LEFT_OUT.iter().any(|(k, _)| *k == n)
    }

    /// An answer's `left_out` list, when the sample leaves tickets out: the
    /// key is absent otherwise, as industry sends it.
    fn left_out_list(&self) -> Option<Vec<LeftOutRow>> {
        self.left_out.then(|| {
            LEFT_OUT
                .iter()
                .map(|&(issue, why)| LeftOutRow { issue, why })
                .collect()
        })
    }

    /// The stage as industry's releases name it.
    fn stage_of(&self, n: u64) -> BoardStage {
        match self.items.get(&n).map(|i| i.state.as_str()) {
            Some("ship") => BoardStage::Finished,
            Some(s) if busy(s) => BoardStage::Underway,
            Some("review") => BoardStage::Review,
            _ => BoardStage::Open,
        }
    }

    fn urgent(&self, n: u64) -> bool {
        let Some(i) = self.items.get(&n) else {
            return false;
        };
        let labels: Vec<String> = if URGENT.contains(&n) {
            vec!["urgent".into()]
        } else {
            vec![]
        };
        urgent(kind_of(&i.state).word(), &labels)
    }

    /// Each release's units as a plan's board has them: the pin and each
    /// ticket's stage and urgency, nothing more.
    fn plan_units(&self, order: &[Vec<u64>; 3]) -> [Vec<SentPlanUnit>; 3] {
        self.units(order).map(|list| {
            list.into_iter()
                .map(|u| SentPlanUnit {
                    pin: u.pin,
                    tickets: u
                        .tickets
                        .into_iter()
                        .map(|t| SentPlanTicket {
                            issue: t.issue,
                            stage: t.stage,
                            urgent: t.urgent,
                        })
                        .collect(),
                })
                .collect()
        })
    }

    /// Each release's units: an epic with its parts, or a loose ticket.
    fn units(&self, order: &[Vec<u64>; 3]) -> [Vec<SentUnit>; 3] {
        order.each_ref().map(|list| {
            let mut seen = BTreeSet::new();
            let mut units = Vec::new();
            for n in list {
                let g = self.group(*n);
                if !seen.insert(g) {
                    continue;
                }
                let members: Vec<u64> = list
                    .iter()
                    .copied()
                    .filter(|m| self.group(*m) == g)
                    .collect();
                let tickets = members
                    .iter()
                    .map(|m| SentUnitTicket {
                        issue: *m,
                        title: self.items.get(m).map(|i| i.title.clone()),
                        stage: self.stage_of(*m).word(),
                        urgent: self.urgent(*m),
                        chosen: false,
                        unread: self.row_unread(*m),
                    })
                    .collect();
                let pin = if g == *n && self.items.get(n).is_some_and(|i| i.parent.is_none()) {
                    SentPin::Issue(*n)
                } else {
                    SentPin::Epic(g)
                };
                units.push(SentUnit {
                    pin,
                    title: self.items.get(&g).map(|i| i.title.clone()),
                    fixed: members
                        .iter()
                        .any(|m| self.stage_of(*m) != BoardStage::Open),
                    frozen: members
                        .iter()
                        .any(|m| self.stage_of(*m) == BoardStage::Underway),
                    urgent: members.iter().any(|m| self.urgent(*m)),
                    pinned: false,
                    tickets,
                });
            }
            units
        })
    }

    fn basis(&self) -> String {
        let text = format!(
            "{:?}{:?}",
            self.order,
            self.items
                .iter()
                .map(|(n, i)| (n, i.state.clone()))
                .collect::<Vec<_>>()
        );
        obeya_core::digest::hex(&obeya_core::digest::sha256(text.as_bytes()))[..16].to_owned()
    }

    fn board(&self) -> SentBoard {
        let order = self
            .order
            .clone()
            .map(|list| list.into_iter().filter(|n| !self.leaves_out(*n)).collect());
        let slots = RELEASES
            .iter()
            .zip(self.units(&order))
            .enumerate()
            .map(|(k, ((slot, title, version, number), units))| {
                let open = order[k]
                    .iter()
                    .filter(|n| self.stage_of(**n) != BoardStage::Finished)
                    .count();
                SentSlot {
                    slot: slot.word(),
                    number: *number,
                    title,
                    version,
                    open,
                    cap: (k == NEXT).then_some(CAP),
                    units,
                }
            })
            .collect();
        SentBoard {
            slots,
            basis: self.basis(),
            generated_at: "2026-11-18T12:00:00Z",
            release: (!self.presses_left_out).then(|| SentOffers {
                minor: self.offer("minor"),
                patch: self.offer("patch"),
            }),
            left_out: self.left_out_list(),
        }
    }

    /// What release `kind` makes now: `X.Y.Z`.
    fn version(&self, kind: &str) -> String {
        if kind == "patch" {
            format!("{}.{}", RELEASES[0].2, self.patches + 1)
        } else {
            format!("{}.0", RELEASES[NEXT].2)
        }
    }

    /// Whether release `kind` can be prepared now, as industry's
    /// `milestones::offers` says: no bump pending, and for a minor no open
    /// ticket in next.
    fn can_prepare(&self, kind: &str) -> Result<(), String> {
        if self.pending.is_some() {
            return Err(WAITS.to_owned());
        }
        let open = self.order[NEXT]
            .iter()
            .filter(|n| self.stage_of(**n) != BoardStage::Finished)
            .count();
        if kind == "minor" && open > 0 {
            return Err(open_said(open, RELEASES[NEXT].2));
        }
        Ok(())
    }

    /// Whether release `kind` can be released now: its bump is the one
    /// pending, and its checks pass.
    fn can_release(&self, kind: &str) -> Result<(), &'static str> {
        match self.pending {
            Some(k) if k == kind => Ok(()),
            Some(_) => Err(OTHER_WAITS),
            None => Err(PREPARE_FIRST),
        }
    }

    /// The changelog of a prepared `kind`: for a patch the sample's, for a
    /// minor next's finished tickets.
    fn changes(&self, kind: &str) -> Vec<SentChange> {
        let change = |issue: u64, kind| SentChange {
            issue,
            title: self.items.get(&issue).map(|i| i.title.clone()),
            kind,
        };
        if kind == "patch" {
            return PATCH_CHANGES.iter().map(|(n, k)| change(*n, k)).collect();
        }
        self.order[NEXT]
            .iter()
            .filter(|n| self.stage_of(**n) == BoardStage::Finished)
            .map(|n| change(*n, "feature"))
            .collect()
    }

    /// The release of `kind`: current for a patch, next for a minor.
    fn slot_for(kind: &str) -> usize {
        if kind == "patch" { 0 } else { NEXT }
    }

    /// The open tickets of release `k`.
    fn open_in(&self, k: usize) -> usize {
        self.order[k]
            .iter()
            .filter(|n| self.stage_of(**n) != BoardStage::Finished)
            .count()
    }

    /// What keeps release `kind` from being done, as industry's
    /// `release::NotYet` says it, or None when it is done.
    fn not_yet(&self, kind: &str) -> Option<String> {
        let k = Self::slot_for(kind);
        let (open, all) = (self.open_in(k), self.order[k].len());
        if open > 0 {
            return Some(open_said(open, RELEASES[k].2));
        }
        if kind == "patch" {
            return (self.patches > 0 || all == 0).then(|| NOTHING_CLOSED.to_owned());
        }
        (all == 0).then(|| format!("{} holds no finished ticket yet.", RELEASES[k].2))
    }

    /// Release `kind`'s roll as industry sends it (`milestones::offers`).
    fn roll(&self, kind: &str) -> SentRoll {
        let roll = |state, at, why, auto| SentRoll {
            mode: "prepare",
            state,
            at,
            why,
            auto,
        };
        if !self.rolls {
            return SentRoll {
                mode: "off",
                ..roll("off", None, Some(ROLL_OFF.to_owned()), false)
            };
        }
        if self.pending == Some(kind) {
            let at = self.prepared_at.map(obeya_core::bridge::rfc3339);
            return roll("prepared", at, None, self.auto);
        }
        let why = if self.pending.is_some() {
            Some(OTHER_WAITS.to_owned())
        } else {
            self.can_prepare(kind)
                .err()
                .or_else(|| self.not_yet(kind))
                .or_else(|| {
                    (kind == "minor" && self.not_yet("patch").is_none())
                        .then(|| PATCH_FIRST.to_owned())
                })
        };
        match why {
            Some(why) => roll("waiting", None, Some(why), false),
            None => roll("due", None, None, false),
        }
    }

    /// Release `kind` as industry offers it on the board.
    fn offer(&self, kind: &str) -> SentOffer {
        let can = |r: Result<(), String>| SentCan {
            can: r.is_ok(),
            why: r.err(),
        };
        let prepared = self.pending == Some(kind);
        SentOffer {
            version: self.version(kind),
            state: if prepared { "prepared" } else { "none" },
            prepare: can(self.can_prepare(kind)),
            release: can(self.can_release(kind).map_err(str::to_owned)),
            pull: prepared.then(Self::bump),
            changes: if prepared {
                self.changes(kind)
            } else {
                Vec::new()
            },
            notes: (prepared && kind == "patch").then_some(PATCH_NOTES),
            uat: prepared.then_some(SentUat {
                url: BUMP_UAT,
                state: "serving",
            }),
            roll: self.roll(kind),
        }
    }

    fn bump() -> SentBump {
        SentBump {
            number: BUMP,
            url: format!("https://example.com/acme/acme-web/pull/{BUMP}"),
        }
    }

    /// Auto release, the prototype's rules (the same as industry's
    /// `queue::release::auto`): it deals into next only. What is in current
    /// stays, and nothing is put there. In next and the backlog, work under
    /// way and finished stays; the rest move as units, urgent ones first,
    /// to next while it has room for ten open tickets, else to the backlog.
    fn auto(&self) -> [Vec<u64>; 3] {
        let state = |n: u64| {
            self.items
                .get(&n)
                .map_or("queue".to_owned(), |i| i.state.clone())
        };
        let movable: Vec<u64> = self.order[NEXT..].iter().flatten().copied().collect();
        let fixed_group: BTreeSet<u64> = movable
            .iter()
            .filter(|n| busy(&state(**n)) || matches!(state(**n).as_str(), "review" | "ship"))
            .map(|n| self.group(*n))
            .collect();
        let fixed: Vec<Vec<u64>> = self
            .order
            .iter()
            .map(|l| {
                l.iter()
                    .copied()
                    .filter(|n| fixed_group.contains(&self.group(*n)))
                    .collect()
            })
            .collect();
        let mut units: Vec<Vec<u64>> = Vec::new();
        let mut keys: Vec<u64> = Vec::new();
        for n in &movable {
            let g = self.group(*n);
            if fixed_group.contains(&g) {
                continue;
            }
            match keys.iter().position(|k| *k == g) {
                Some(i) => units[i].push(*n),
                None => {
                    keys.push(g);
                    units.push(vec![*n]);
                }
            }
        }
        let load = fixed[NEXT].iter().filter(|n| state(**n) != "ship").count();
        let mut next: Vec<u64> = Vec::new();
        let fits = |next: &[u64], u: &[u64]| {
            let used = load + next.len();
            used + u.len() <= CAP || used == 0
        };
        let (mut front, mut back): (Vec<u64>, Vec<u64>) = (Vec::new(), Vec::new());
        for u in units.iter().filter(|u| u.iter().any(|n| self.urgent(*n))) {
            if fits(&next, u) {
                next.extend(u);
            } else {
                front.extend(u);
            }
        }
        for u in units.iter().filter(|u| !u.iter().any(|n| self.urgent(*n))) {
            if fits(&next, u) {
                next.extend(u);
            } else {
                back.extend(u);
            }
        }
        let dealt: [Vec<u64>; 3] = [Vec::new(), next, front.into_iter().chain(back).collect()];
        let mut result: [Vec<u64>; 3] = [self.order[0].clone(), Vec::new(), Vec::new()];
        for k in NEXT..3 {
            let busy = fixed[k].iter().copied().filter(|n| state(*n) != "ship");
            let done: Vec<u64> = fixed[k]
                .iter()
                .copied()
                .filter(|n| state(*n) == "ship")
                .collect();
            result[k] = busy.chain(dealt[k].iter().copied()).chain(done).collect();
        }
        result
    }

    fn moves(&self, to: &[Vec<u64>; 3]) -> (Vec<SentMove>, usize, usize) {
        let mut moves = Vec::new();
        let mut seen = BTreeSet::new();
        let (mut moved, mut urgent) = (0, 0);
        for (k, list) in to.iter().enumerate() {
            for n in list {
                let from = self.order.iter().position(|l| l.contains(n)).unwrap_or(k);
                if from == k {
                    continue;
                }
                moved += 1;
                if self.urgent(*n) {
                    urgent += 1;
                }
                let g = self.group(*n);
                if seen.insert(g) {
                    let count = list.iter().filter(|m| self.group(**m) == g).count();
                    let pin = if g == *n {
                        SentPin::Issue(*n)
                    } else {
                        SentPin::Epic(g)
                    };
                    moves.push(SentMove {
                        pin,
                        from: RELEASES[from].0.word(),
                        to: RELEASES[k].0.word(),
                        tickets: count,
                        urgent: list.iter().any(|m| self.group(*m) == g && self.urgent(*m)),
                    });
                }
            }
        }
        (moves, moved, urgent)
    }

    fn body_of(&self, n: u64, i: &Item) -> String {
        let base = self
            .bodies
            .get(&n)
            .cloned()
            .unwrap_or_else(|| self.base_body(n, i));
        self.points
            .get(&n)
            .into_iter()
            .flatten()
            .fold(base, |b, p| append_agreed(&b, p))
    }

    fn base_body(&self, n: u64, i: &Item) -> String {
        match n {
            427 => "## What\n\nThe ticket wizard forgets every answer when the page reloads. Someone halfway through filing a ticket who reloads, or whose laptop sleeps and the tab is reloaded, has to start again from the first question.\n\nKeep the answers given so far, so a reload lands on the same question with the earlier answers in place.\n\n## Why\n\nSupport counted 14 people last month who started a ticket twice. Three of them gave up and wrote an email instead, which then had to be filed by hand. Long answers, such as steps to reproduce a problem, are the ones lost most often, and the ones that take longest to write again.\n\n## How it should work\n\n- Each answer is kept as soon as it is given, in the browser only.\n- A reload, or opening the wizard again in the same browser, offers to continue: “Continue where you left off” or “Start again”.\n- Filing the ticket, or pressing “Start again”, clears what was kept.\n- Answers are kept for one day at most, then cleared without asking.\n- Nothing is sent anywhere until the ticket is filed.\n\n## Done when\n\n- A reload in the middle of the wizard lands on the same question, with the earlier answers in place.\n- A filed ticket leaves nothing behind in the browser.\n- Answers older than a day are gone.\n- A second tab of the wizard does not overwrite the first one's answers.\n\n## Out of scope\n\nKeeping answers across devices, and drafts that last longer than a day. Both need an account to keep them in, which is a ticket of its own.\n\n## Notes\n\nAttachments are not kept: a file chosen before the reload has to be chosen again, and the wizard says so on the question it belongs to.".to_owned(),
            418 => "## What\n\nRate limits need to know what they count: requests per account, or per internet address.\n\n## Why\n\n#419 and #420 build on the answer.\n\n## Done when\n\nThe choice is written down and the limit uses it.".to_owned(),
            431 => "## What\n\nIndex the titles and text of tickets so search can find them by any word.\n\n## Done when\n\n- A search for a word in a ticket's text finds it.\n- The index stays up to date when a ticket changes.".to_owned(),
            425 => "## What\n\nRemove the old version of the ticket wizard. Nobody has opened it since 0.8.\n\n## Done when\n\nThe old wizard is gone and the new one works as before.".to_owned(),
            _ if i.epic => format!("## What\n\n{}, in {} pieces. Each piece is a ticket of its own.", i.title, i.parts.len()),
            _ => format!("## What\n\n{}.\n\n## Done when\n\nIt works the way it is described here.", i.title),
        }
    }

    fn view(&self, n: u64, now_ms: i64) -> Option<SentView> {
        let i = self.own(n)?;
        let i = &*i;
        let kind = kind_of(&i.state);
        let frozen = decide::state::own_frozen(&obeya_kind(&i.state));
        let mut actions = Vec::new();
        let closed = self.closed.get(&n);
        match if closed.is_some() {
            "closed"
        } else {
            i.state.as_str()
        } {
            "stop" => actions.push(rule(PressKind::Retry, "Try again", true, None)),
            "approve" => actions.push(rule(PressKind::Start, "Approve", true, None)),
            "queue" => actions.push(rule(PressKind::Top, "Move to the front", true, None)),
            _ => {}
        }
        if !i.epic && i.state != "ship" && closed.is_none() {
            let why =
                frozen.then_some("Work in progress is never pulled from the production line.");
            if self.held.contains_key(&n) {
                actions.push(rule(PressKind::Release, "Lift the hold", !frozen, why));
            } else {
                actions.push(rule(PressKind::Hold, "Hold", !frozen, why));
            }
        }
        // Close, last, unless closed already (D15).
        if closed.is_none() && (i.epic || i.state != "ship") {
            let why = self.close_refused(n);
            actions.push(SentAction {
                kind: Close::WORD,
                text: "Close",
                enabled: why.is_none(),
                why,
                reasons: Some(CloseReason::WORDS),
            });
        }
        // A factory kept by labels alone lists no press and asks nothing
        // (D25), as industry's `ticket_chat::view` does.
        if self.labels_only {
            actions.clear();
        }
        let question =
            (i.state == "ask" && closed.is_none() && !self.labels_only).then(|| SentQuestion {
                answers: vec![
                    SentChoice {
                        label: "Per account",
                        choice: "option:1",
                    },
                    SentChoice {
                        label: "Per internet address",
                        choice: "option:2",
                    },
                ],
                why: (),
            });
        let comments: Vec<(&'static str, i64, &'static str)> = match n {
            418 => vec![(
                "tehas",
                30,
                "The plan has one open question: should a limit count per account or per internet address? Work on #419 and #420 waits for the answer.",
            )],
            431 => vec![
                ("tehas", 26, "Plan agreed. Building in 11 steps."),
                (
                    "tehas",
                    1,
                    "Paused at step 10: one check took longer than allowed. The change itself passed review.",
                ),
            ],
            425 => vec![
                (
                    "bea",
                    76,
                    "Checked the numbers: no visits to the old wizard in two months. Good to remove.",
                ),
                ("tehas", 70, "Ready to start. Waiting for a go-ahead."),
            ],
            427 => vec![
                ("tehas", 20, "Plan agreed. Building in 11 steps."),
                (
                    "alice",
                    18,
                    "Thanks. Please keep the answers for a day at most.",
                ),
            ],
            _ => vec![],
        };
        let now = now_ms / 1000;
        let issue = format!("https://example.com/acme/acme-web/issues/{n}");
        // Industry's logbook starts with the issue as it was opened, by whom.
        let opened = entry(
            "opened".to_owned(),
            now - 40 * 3600,
            Self::author(n),
            answers::EntryKind::Opened.word(),
            i.title.clone(),
            issue.clone(),
        );
        let mut logbook: Vec<SentEntry> = std::iter::once(opened)
            .chain(comments.iter().enumerate().map(|(k, (who, hours, text))| {
                entry(
                    format!("c{k}"),
                    now - hours * 3600,
                    who,
                    "",
                    (*text).to_owned(),
                    format!("{issue}#c{k}"),
                )
            }))
            .collect();
        // The sample plugin answered #418's question as the factory's bot
        // (D34): its answer has a `how` and a `plugin` Obeya does not read,
        // and the question stays open to the person.
        if self.plugins == Plugins::Sample && n == 418 {
            logbook.push(SentEntry {
                answered: Some(SentAnswered {
                    how: "plugin",
                    by: "tehas",
                    plugin: SentPlugin {
                        name: "spec-interview",
                        commit: PLUGIN_COMMIT,
                    },
                }),
                ..entry(
                    "c-plugin".to_owned(),
                    now - 10 * 3600,
                    "tehas",
                    "answer",
                    "Per account.".to_owned(),
                    format!("{issue}#c-plugin"),
                )
            });
        }
        // The closing (D15): the one comment industry posts as the person,
        // "Duplicate of #m." first for a duplicate, then the note, then who
        // closed it and how; then the closing itself, as industry is asked
        // to send it: who, as what, and the ticket a duplicate duplicates.
        if let Some(c) = closed {
            let dup = c.of.map(|m| format!("Duplicate of #{m}."));
            let by = format!("{LOGIN} closed this {}.", industry_how(c.reason, c.of));
            let text: Vec<&str> = [dup.as_deref(), Some(c.note.as_str()), Some(by.as_str())]
                .into_iter()
                .flatten()
                .filter(|t| !t.is_empty())
                .collect();
            logbook.push(entry(
                "closing".to_owned(),
                c.at,
                LOGIN,
                "",
                text.join("\n\n"),
                format!("{issue}#closing"),
            ));
            logbook.push(SentEntry {
                closing: Some(SentClosing {
                    reason: c.reason,
                    of: c.of,
                }),
                ..entry(
                    "closed".to_owned(),
                    c.at,
                    LOGIN,
                    answers::EntryKind::Closed.word(),
                    String::new(),
                    issue.clone(),
                )
            });
        }
        let mut v = SentView {
            factory: FACTORY,
            issue: n,
            title: i.title.clone(),
            url: issue,
            you: LOGIN,
            managed: !self.labels_only,
            state: state_of(if closed.is_some() { &Kind::Done } else { &kind }),
            lock: (frozen && closed.is_none())
                .then_some("The factory is working on it. Comments wait until it stops."),
            waits: (),
            question,
            stop: (),
            actions,
            chat: [],
            logbook,
            assistant: SentAssistant {
                on: false,
                thinking: false,
            },
            progress: Self::progress(n, i, now),
            text: self.body_of(n, i),
            walk: SentWalk {
                may_withdraw: false,
                may_change: true,
            },
            millwright: self.millwright(n),
            preview: Self::preview(n, i),
            pending: None,
            // Industry 2.0 (#1715): true only when a ticket's closing pull
            // requests could not be read whole; the fixture reads them all,
            // unless the sample says industry could not (OB-80), and then
            // none is drawn.
            changes_unread: self.changes_unread && n == CHANGES_UNREAD,
            said: None,
        };
        if v.changes_unread
            && let Some(progress) = &mut v.progress
        {
            progress
                .detail
                .rows
                .retain(|cells| !cells.iter().any(|c| matches!(c, SentCell::Link { .. })));
        }
        if n == BLUEPRINTED
            && let Some(a) = &self.asked
        {
            Self::blueprinted(&mut v, a, &i.state, now_ms);
        }
        Some(v)
    }

    /// The blueprint sample's ticket as industry shows it (D16, D26): its
    /// question's answers while it waits, an answer waiting among them;
    /// Reply to the planner while it waits; the question and the person's
    /// replies among its comments; the press the factory has not acted on
    /// yet.
    fn blueprinted(v: &mut SentView, a: &Asked, state: &str, now_ms: i64) {
        let now = now_ms / 1000;
        let asks = state == "ask";
        v.question = asks.then(|| SentQuestion {
            answers: BP_ANSWERS
                .iter()
                .map(|&(label, choice)| SentChoice { label, choice })
                .collect(),
            why: (),
        });
        // The oracle's row: industry's disabled start is left out, so Reply
        // to the planner keeps its place beside the answers.
        if asks {
            v.actions
                .push(rule(PressKind::Reply, decide::presses::REPLY, true, None));
        }
        // While the question waits, the blueprint stage waits on the person,
        // as the prototype's strip has it, and the box says what it waits for.
        if asks {
            v.progress = Some(SentProgress {
                stages: stages(
                    ["done", "done", "wait", "todo", "todo", "todo"],
                    ["", "", &format!("waits on @{LOGIN}"), "", "", ""],
                ),
                detail: SentDetail {
                    at: 2,
                    tone: "review",
                    ask: true,
                    ticks: None,
                    rows: vec![vec![
                        SentCell::What {
                            text: "Waiting on an answer".to_owned(),
                        },
                        SentCell::Text {
                            text: format!(
                                "the blueprint has one question for @{LOGIN}, in the chat below"
                            ),
                        },
                    ]],
                },
            });
        }
        let url = format!("https://example.com/acme/acme-web/issues/{BLUEPRINTED}");
        let entry = |id: String, at, who, kind, text| {
            let at_url = format!("{url}#{id}");
            entry(id, at, who, kind, text, at_url)
        };
        v.logbook.push(entry(
            "q1".to_owned(),
            now - 2 * 3600,
            "tehas",
            answers::EntryKind::Question.word(),
            bp_question(),
        ));
        for (k, r) in a.replies.iter().enumerate() {
            v.logbook
                .push(entry(format!("r{k}"), now - 60, LOGIN, "", r.clone()));
        }
        if let Some((kind, choice, at)) = &a.pending {
            let stale = now_ms - at >= decide::presses::PENDING_STALE_MS;
            v.pending = Some(SentPending {
                kind: kind.word(),
                choice: choice.clone(),
                by: LOGIN,
                at: at / 1000,
                stale,
            });
        }
        // The turn a reply started began when the factory took it up.
        if state == "plan"
            && let Some(at) = a.turn_at
            && let Some(SentCell::Since { at: since, .. }) = v
                .progress
                .as_mut()
                .and_then(|p| p.detail.rows.first_mut())
                .and_then(|row| row.get_mut(2))
        {
            *since = at;
        }
    }

    fn millwright(&self, n: u64) -> SentMillwright {
        if n != ASKED {
            return SentMillwright {
                ask: None,
                acts: Vec::new(),
            };
        }
        let ask = self.asking.then_some(SentAsk {
            question: ASK_QUESTION,
            options: ASK_OPTIONS,
            answers: Some(true),
        });
        SentMillwright {
            ask,
            acts: vec![SentAct {
                what: ASK_ACT,
                at: (),
            }],
        }
    }

    fn free_number(&self, from: u64) -> u64 {
        (from..)
            .find(|n| !self.items.contains_key(n))
            .unwrap_or(from)
    }
}

pub struct World {
    state: Mutex<State>,
    events: broadcast::Sender<Hint>,
    generation: AtomicU64,
    /// The last answer given to the port: its status and its body's bytes,
    /// as industry would send them.
    last: Mutex<Option<(u16, Vec<u8>)>>,
    /// Whether the person's chats cannot be searched in this world, as when
    /// memory fails (`{"search": "unread"}`).
    search_down: AtomicBool,
    /// Whether industry refuses the releases with a 409 whose body is the
    /// board beside its error (`{"board": "refused"}`, OB-107): a refusal
    /// that must not be read as a board (A10). For `/status` only: the
    /// built board then reads as unreadable and the tickets have no places,
    /// which the prototype does not show, so no scenario opens the board
    /// under it.
    board_refused: AtomicBool,
    /// Until when, in the world's milliseconds, industry's stream cannot be
    /// reached (`{"lost": ms}`); and what ends the stream open at the time.
    lost_until: AtomicI64,
    /// Whether, until then, each ask opens the stream, sends the queue as
    /// industry does on each open, and drops it at once (`"flap": true`,
    /// OB-98), rather than being refused.
    flap: AtomicBool,
    cut: watch::Sender<u64>,
    /// Whether industry's releases cannot be read in this world, though its
    /// tickets can (`{"releases": "unread"}`, OB-57).
    releases_down: AtomicBool,
    /// The world's time in milliseconds: the wall clock, or the one
    /// `with_clock` hands it, so tests can set it beside App's.
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
}

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

impl World {
    pub fn new() -> World {
        World {
            state: Mutex::new(State::new()),
            events: broadcast::channel(64).0,
            generation: AtomicU64::new(0),
            last: Mutex::new(None),
            search_down: AtomicBool::new(false),
            board_refused: AtomicBool::new(false),
            lost_until: AtomicI64::new(0),
            flap: AtomicBool::new(false),
            cut: watch::Sender::new(0),
            releases_down: AtomicBool::new(false),
            clock: Box::new(crate::clock::now_ms),
        }
    }

    /// The world with `f` as its clock, as `App::with_clock`.
    pub fn with_clock(mut self, f: impl Fn() -> i64 + Send + Sync + 'static) -> World {
        self.clock = Box::new(f);
        self
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Whether a search of the person's chats fails in this world.
    pub fn set_search_down(&self, down: bool) {
        self.search_down.store(down, Ordering::Relaxed);
    }

    /// Whether industry refuses the releases with the board in its no.
    pub fn set_board_refused(&self, refused: bool) {
        self.board_refused.store(refused, Ordering::Relaxed);
    }

    /// Whether industry's releases cannot be read in this world.
    pub fn set_releases_down(&self, down: bool) {
        self.releases_down.store(down, Ordering::Relaxed);
    }

    /// Industry's stream out of reach for `ms` from now, by the world's
    /// clock: the stream open now ends, and every ask of it until then is
    /// refused, or, with `flap`, opened and dropped at once. Zero is never.
    fn lose_stream(&self, ms: i64, flap: bool) {
        let until = if ms > 0 { self.now() + ms } else { 0 };
        self.lost_until.store(until, Ordering::Relaxed);
        self.flap.store(flap, Ordering::Relaxed);
        if ms > 0 {
            self.cut.send_modify(|n| *n += 1);
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Turns the debug output on or off, and whether the person may file it.
    pub fn set_debug(&self, on: bool, reporter: bool) {
        let mut s = self.lock();
        s.experimental = on;
        s.reporter = reporter;
    }

    /// The status and the body of the last answer the port read, as
    /// industry would have sent them. For tests that hold them to
    /// industry's samples.
    pub fn last_answer(&self) -> Option<(u16, Vec<u8>)> {
        self.last.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The debug outputs filed so far, as they were asked. For tests.
    pub fn filed(&self) -> Vec<ReportAsk> {
        self.lock().filed.clone()
    }

    /// A press on ticket `n` that industry answered, kept for its flow.
    fn pressed(&self, n: u64, press: &ActBody, answer: &Said) {
        let at = obeya_core::bridge::rfc3339(self.now());
        let kind = press.acted();
        let words = match (kind.press(), press.choice.is()) {
            (Some(PressKind::Answer), Some(c)) => format!("{LOGIN} answered: {c}"),
            (Some(PressKind::Reply), _) => press.text.is().cloned().unwrap_or_default(),
            _ => format!("{LOGIN} pressed {}", kind.word()),
        };
        let url = format!("https://example.com/acme/acme-web/issues/{n}");
        // An answer writes nothing on the tracker (D26).
        let wrote = (answer.ok() && kind.press() != Some(PressKind::Answer)).then_some(SentWrote {
            what: "comment",
            url,
        });
        let refused = answer.error.clone();
        self.lock().presses.push((
            n,
            SentEvent {
                at,
                who: Some(LOGIN),
                what: SentWhat::Press {
                    press_kind: (),
                    choice: (),
                    words,
                    wrote,
                    refused,
                },
            },
        ));
    }

    /// A fresh world: the sample data again, and nothing scheduled, playing
    /// `sample`, `now` (ms) being when it is reset.
    pub fn reset(&self, sample: Sample, now: i64) {
        let Sample {
            unplanned,
            presses,
            changes,
            managed,
            rolling,
            plugins,
            blueprint,
            left_out,
        } = sample;
        let g = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let mut s = self.lock();
        *s = State::new();
        s.generation = g;
        // A factory kept by labels alone keeps no milestones, so it plans
        // no releases (D25).
        s.unplanned = unplanned || !managed;
        s.presses_left_out = !presses;
        s.left_out = left_out;
        // Its view says so too: the row and the view read the same pull
        // requests.
        s.changes_unread = !changes || left_out;
        s.labels_only = !managed;
        s.rolls = rolling != Rolling::Off;
        if rolling == Rolling::Rolled {
            s.order[0].retain(|n| *n != MOVED_ON);
            s.order[NEXT].push(MOVED_ON);
            s.pending = Some("patch");
            s.auto = true;
            s.prepared_at = Some(now - ROLLED_AGO);
        }
        s.plugins = plugins;
        if plugins == Plugins::Sample
            && let Some(i) = s.items.get_mut(&PHASED)
        {
            i.state = PHASE.to_owned();
        }
        if blueprint != Blueprint::Off {
            if let Some(i) = s.items.get_mut(&BLUEPRINTED) {
                i.state = "ask".to_owned();
            }
            let mut a = Asked::default();
            if blueprint == Blueprint::Stale {
                a.replies.push(STALE_REPLY.to_owned());
                a.pending = Some((PressKind::Reply, None, now - STALE_AGO));
            }
            s.asked = Some(a);
        }
    }

    fn tell(&self, h: Hint) {
        let _ = self.events.send(h);
    }

    /// Sets a ticket's state, as a sync pass in industry would, and says
    /// what the pass says, whether the news or a press set it going.
    fn set_state(&self, n: u64, state: &str) {
        let changed = {
            let mut s = self.lock();
            // The pass brings the list up to the ticket's own cache.
            s.acted.remove(&n);
            let changed = match s.items.get_mut(&n) {
                Some(i) if i.state != state => {
                    i.state = state.to_owned();
                    true
                }
                _ => false,
            };
            // The factory acted: the press it took up waits no more, and a
            // reply's turn begins now.
            if changed
                && n == BLUEPRINTED
                && let Some(a) = s.asked.as_mut()
            {
                a.pending = None;
                a.turn_at = (state == "plan").then(|| self.now() / 1000);
            }
            changed
        };
        if changed {
            for h in SYNC_PASS {
                self.tell(h);
            }
        }
    }

    /// A press on the blueprint sample's question, as industry makes it
    /// (D16, D26): an answer is recorded by its word and posts nothing, and
    /// another answer replaces it while it waits; a reply posts the
    /// person's words, and the factory starts a turn on it a little later.
    /// Either waits as pending until the factory acts, and the same press
    /// again meanwhile is refused. None when the sample is off.
    fn blueprint_act(self: &Arc<Self>, kind: PressKind, body: &ActBody) -> Option<Said> {
        let now = self.now();
        let refuse = |why: &str| Some(refused(409, why));
        {
            let mut s = self.lock();
            let asks = s.items.get(&BLUEPRINTED).is_some_and(|i| i.state == "ask");
            let a = s.asked.as_mut()?;
            if !asks {
                return refuse(if kind == PressKind::Reply {
                    "No question of the planner waits for a reply."
                } else {
                    "The question is answered already."
                });
            }
            let choice = body.choice.is().map(String::as_str);
            if let Some((k, c, at)) = &a.pending
                && now - at < decide::presses::PENDING_STALE_MS
                && *k == kind
                && (kind != PressKind::Answer || c.as_deref() == choice)
            {
                return refuse(decide::presses::SENT_ALREADY);
            }
            if kind == PressKind::Answer {
                let c = choice.unwrap_or("");
                if !BP_ANSWERS.iter().any(|(_, word)| *word == c) {
                    return refuse(NOTHING_WAITS);
                }
                a.pending = Some((PressKind::Answer, Some(c.to_owned()), now));
            } else {
                let Some(text) = body.text.is().and_then(|t| decide::blueprint::reply_of(t)) else {
                    return Some(refused(400, "A reply is 1 to 4000 characters."));
                };
                a.replies.push(text);
                a.pending = Some((PressKind::Reply, None, now));
            }
        }
        if kind == PressKind::Reply {
            let g = self.lock().generation;
            let world = Arc::clone(self);
            tokio::spawn(async move {
                tokio::time::sleep(REPLY_TAKEN).await;
                if world.lock().generation == g {
                    world.set_state(BLUEPRINTED, "plan");
                }
            });
        }
        let said = if kind == PressKind::Reply {
            "Your reply is sent to the planner. It reads it on its next turn."
        } else {
            ANSWER_SENT
        };
        Some(self.viewed(BLUEPRINTED, Some(said.to_owned())))
    }

    /// Industry's answer to an act on ticket `n`: its view, with `said`
    /// after it.
    fn viewed(&self, n: u64, said: Option<String>) -> Said {
        match self.lock().view(n, self.now()) {
            Some(v) => reply(200, &SentView { said, ..v }),
            None => reply(200, &SentSaid { said }),
        }
    }

    /// Ticket `n` moves to prototype state `state` as industry moves it
    /// after a press or at the end of a cycle: its own cache at once, the
    /// list and the releases at the next sync pass. Public for the tests
    /// that end a cycle; `State::moves` is a release move, not this.
    pub fn moves(self: &Arc<Self>, n: u64, state: &'static str) {
        let g = {
            let mut s = self.lock();
            s.acted.insert(n, state.to_owned());
            s.generation
        };
        let world = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep(MOVES_AFTER).await;
            if world.lock().generation == g {
                world.set_state(n, state);
            }
        });
    }

    /// Closes ticket `n`, now in prototype state `state`, as industry's act
    /// takes `{"kind": "close", ...}` (D15): its rules and refusals, then
    /// the ticket leaves its release and the open list, and the answer is
    /// industry's sentence with the view after it.
    fn closing(&self, n: u64, state: &str, body: &ActBody) -> Said {
        let Some(reason) = body
            .reason
            .is()
            .and_then(|r| CloseReason::WORDS.into_iter().find(|k| k == r))
        else {
            return refused(400, "Choose how it is closed.");
        };
        let note = body.note.is().map_or("", |t| t.trim()).to_owned();
        let said = {
            let mut s = self.lock();
            if let Some(why) = s.close_refused(n) {
                return refused(409, why);
            }
            if note.chars().count() > decide::closing::CLOSE_NOTE_CHARS {
                return refused(409, "A note is at most 2000 characters.");
            }
            let of = if reason == "duplicate" {
                let Some(&m) = body.of.is() else {
                    return refused(409, "Name the ticket it duplicates.");
                };
                if m == n {
                    return refused(409, format!("#{n} cannot duplicate itself."));
                }
                if !s.items.contains_key(&m) {
                    return refused(409, format!("There is no ticket #{m} here."));
                }
                Some(m)
            } else if body.of.none() {
                None
            } else {
                return refused(409, "Only a duplicate names another ticket.");
            };
            let at = self.now() / 1000;
            s.closed.insert(
                n,
                Closed {
                    reason,
                    of,
                    note,
                    at,
                },
            );
            for l in &mut s.order {
                l.retain(|k| *k != n);
            }
            let how = industry_how(reason, of);
            if state == "review" {
                format!(
                    "#{n} is closed {how}. Its pull request #{} stays open.",
                    n + 30
                )
            } else {
                format!("#{n} is closed {how}.")
            }
        };
        self.tell(Hint::Ticket(n));
        self.tell(Hint::Tickets);
        self.tell(Hint::Releases);
        // Industry's answer is the view, with its sentence beside it.
        self.viewed(n, Some(said))
    }

    fn title(&self, n: u64) -> Option<String> {
        self.lock().items.get(&n).map(|i| i.title.clone())
    }

    fn state_of(&self, n: u64) -> Option<String> {
        self.lock().own(n).map(|i| i.state.clone())
    }

    fn parts(&self, n: u64) -> Vec<u64> {
        self.lock()
            .items
            .get(&n)
            .map(|i| i.parts.clone())
            .unwrap_or_default()
    }
}

/// The sample as the oracle asks for it in `POST /fixture/reset`'s body:
/// `{"releases": "none"}`, a factory that plans no releases; `{"person":
/// "first-sign-in"}`, a person not yet offered the tour; `{"presses":
/// "unread"}`, a board answer that leaves the release presses out (D24);
/// `{"changes": "unread"}`, a ticket whose pull requests industry could
/// not read; `{"roll": "prepare"}`, releases that roll on their own, and `{"roll":
/// "prepared"}`, one prepared on its own a while ago (D13); `{"skills":
/// "plugin"}`, a factory with the sample plugin, and `"down"`, one whose
/// plugins cannot be read (D14); `{"kept": "labels"}`, a factory kept by
/// labels alone, with no press on a ticket and no releases (D25); `{"blueprint":
/// "on"}` and `"stale"`, the planner's question (D16);
/// `{"tickets": "left-out"}`, answers that leave tickets out, listed (OB-66);
/// `{"experimental": "on"}`, the debug output and its filing (D17), with
/// `"report": "none"` for a person who may not file; `{"search": "unread"}`,
/// a search of the person's chats that cannot be read; `{"lost": ms}`,
/// industry's stream out of reach for that many milliseconds, with
/// `"flap": true` one that opens and drops at once meanwhile; `{"board":
/// "refused"}`, releases refused with the board beside the error (OB-107);
/// `{"releases": "unread"}`, releases that cannot be read beside tickets
/// that can (OB-57). A body that cannot be read is the plain sample.
struct ResetAsk {
    sample: Sample,
    first: bool,
    debug: bool,
    reporter: bool,
    search_down: bool,
    board_refused: bool,
    lost: i64,
    flap: bool,
    releases_down: bool,
}

impl ResetAsk {
    fn of(raw: &[u8]) -> ResetAsk {
        let b = serde_json::from_slice::<Value>(raw).unwrap_or(Value::Null);
        let rolling = match b["roll"].as_str() {
            Some("prepare") => Rolling::On,
            Some("prepared") => Rolling::Rolled,
            _ => Rolling::Off,
        };
        let plugins = match b["skills"].as_str() {
            Some("plugin") => Plugins::Sample,
            Some("down") => Plugins::Down,
            _ => Plugins::None,
        };
        let blueprint = match b["blueprint"].as_str() {
            Some("on") => Blueprint::On,
            Some("stale") => Blueprint::Stale,
            _ => Blueprint::Off,
        };
        ResetAsk {
            sample: Sample {
                unplanned: b["releases"] == "none",
                presses: b["presses"] != "unread",
                changes: b["changes"] != "unread",
                managed: b["kept"] != "labels",
                rolling,
                plugins,
                blueprint,
                left_out: b["tickets"] == "left-out",
            },
            first: b["person"] == "first-sign-in",
            debug: b["experimental"] == "on",
            reporter: b["report"] != "none",
            search_down: b["search"] == "unread",
            board_refused: b["board"] == "refused",
            lost: b["lost"].as_i64().unwrap_or(0),
            flap: b["flap"] == true,
            releases_down: b["releases"] == "unread",
        }
    }
}

impl Fixture for World {
    fn login(&self) -> &str {
        LOGIN
    }

    fn experimental(&self) -> bool {
        self.lock().experimental
    }

    fn choice_time(&self) -> Duration {
        CHOICE
    }

    fn news_start(self: Arc<Self>) {
        let g = {
            let mut s = self.lock();
            if s.news {
                return;
            }
            s.news = true;
            s.generation
        };
        for (at, n, state) in NEWS {
            let world = Arc::clone(&self);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(at)).await;
                if world.lock().generation == g {
                    world.set_state(n, state);
                }
            });
        }
    }

    /// The debug, search, board and releases settings are set ahead of the
    /// seed, which reads none of them.
    fn reset_from(&self, asked: &[u8], now: i64) -> bool {
        let a = ResetAsk::of(asked);
        self.reset(a.sample, now);
        self.set_debug(a.debug, a.reporter);
        self.set_search_down(a.search_down);
        self.set_board_refused(a.board_refused);
        self.lose_stream(a.lost, a.flap);
        self.set_releases_down(a.releases_down);
        a.first
    }

    fn seed(
        &self,
        stores: &dyn Store,
        memory: &dyn Memory,
        first: bool,
        now: i64,
    ) -> Result<(), String> {
        seed(self, stores, memory, first, now)
    }
}

/// Industry, answered in process from the sample data.
pub struct FixtureIndustry(pub Arc<World>);

/// A sample console of the work on ticket `n`, as a factory's agent writes
/// it, read from `offset`, or its last part when none is asked.
fn session_console(n: u64, state: &str, offset: Option<usize>) -> SentRun {
    let what = if state == "plan" { "plan" } else { "work" };
    let mut lines = vec![format!("{what}-{n}-1: started on #{n}")];
    let steps = [
        "reading the issue and its comments",
        "looking at the code around the change",
        "writing the change",
        "running the tests: 214 passed",
        "running the linter: clean",
        "writing the tests for the change",
        "running the tests: 221 passed",
        "checking the page at three widths",
    ];
    let end = if state == "plan" { 3 } else { steps.len() };
    for (i, s) in steps[..end].iter().enumerate() {
        lines.push(format!("[step {} of 11] {s}", i + 1));
    }
    let text = lines.join("\n") + "\n";
    let size = text.len();
    let from = offset.unwrap_or(0).min(size);
    SentRun {
        run: format!("{what}-{n}-1"),
        live: true,
        offset: from,
        next: size,
        size,
        text: text[from..].to_owned(),
    }
}

/// What the fixture's industry answers: a status and its body's bytes,
/// which the port's own decoders read, as they read the real industry's,
/// and a refusal's sentence, which the ticket's flow keeps.
struct Said {
    status: u16,
    bytes: Vec<u8>,
    error: Option<String>,
}

impl Said {
    /// Whether industry did what was asked: every answer but a refusal.
    fn ok(&self) -> bool {
        self.error.is_none()
    }

    /// The answer as the port reads it, by the method's decoder, kept as
    /// `world`'s last.
    fn read<T>(self, world: &World, decode: fn(u16, &[u8]) -> Result<T, Fail>) -> Result<T, Fail> {
        let answer = decode(self.status, &self.bytes);
        *world.last.lock().unwrap_or_else(|e| e.into_inner()) = Some((self.status, self.bytes));
        answer
    }
}

/// The pin of a move: the issue or the epic it names.
#[derive(serde::Deserialize)]
struct PinCame {
    issue: Option<u64>,
    epic: Option<u64>,
}

/// What an `AsCame` holds, read as `T`, the type the stand-in acts on.
/// Obeya keeps only JSON of its own making this way, so what does not read
/// says there was nothing to act on. The stand-in reads a pass-on the way
/// industry would, and this is the one place the fixture names a wire
/// value for one.
fn wire<T: serde::de::DeserializeOwned>(v: &obeya_core::asks::AsCame) -> Option<T> {
    serde_json::from_value(serde_json::to_value(v).ok()?).ok()
}

/// Industry's answer `body`, with `status`.
fn reply(status: u16, body: &impl Serialize) -> Said {
    Said {
        status,
        bytes: serde_json::to_vec(body).unwrap_or_default(),
        error: None,
    }
}

/// Industry's refusal, with `status`: its sentence, and the millwright's
/// ask when there is one.
fn refusal(status: u16, why: String, ask: Option<SentAsk>) -> Said {
    let body = SentRefusal {
        error: why.clone(),
        ask,
    };
    Said {
        error: Some(why),
        ..reply(status, &body)
    }
}

/// Industry's refusal, with `status`, in its words.
fn refused(status: u16, why: impl Into<String>) -> Said {
    refusal(status, why.into(), None)
}

/// Industry's 404 for a factory Obeya is not on for, before anything else
/// of a factory's route; else what `said` answers.
async fn at<F: Future<Output = Said>>(on: On<'_>, said: impl FnOnce() -> F) -> Said {
    if on.factory != FACTORY {
        return refused(404, "Obeya is not on for that factory");
    }
    said().await
}

/// A press or a close on a ticket: both go to industry as one act.
enum Act<'a> {
    Press(&'a Press),
    Close(&'a Close),
}

/// The two presses on a release.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Prepare,
    Release,
}

// What the world answers each ask of the port, as industry would: the
// request's own JSON as industry gets it, and today's statuses and bodies.
impl World {
    async fn take(&self) -> Said {
        reply(200, &SentSession { session: "fixture" })
    }

    async fn me(&self) -> Said {
        reply(200, &SentLogin { login: LOGIN })
    }

    async fn sign_out(&self) -> Said {
        reply(200, &SentSignedOut { signed_out: true })
    }

    async fn access(&self) -> Said {
        let access = SentAccess {
            login: LOGIN,
            can_read: true,
            can_file: true,
            visibility: "private",
            allowed: true,
        };
        reply(200, &access)
    }

    async fn tickets(&self) -> Said {
        reply(200, &self.lock().tickets())
    }

    // D17: industry answers these for anyone; the fixture's world says
    // whether Obeya shows them.
    async fn flow(&self, n: u64) -> Said {
        match self.lock().flow(n, self.now()) {
            Some(v) => reply(200, &v),
            None => refused(404, "There is no such ticket here."),
        }
    }

    async fn may_report(&self) -> Said {
        let can = self.lock().reporter;
        let may = SentMayReport {
            can,
            repo: REPORT_REPO,
            private: true,
        };
        reply(200, &may)
    }

    async fn report(&self, ask: &ReportAsk) -> Said {
        tokio::time::sleep(PRESS).await;
        let mut s = self.lock();
        if !s.reporter {
            return refused(
                403,
                format!("Your account cannot open issues in {REPORT_REPO}."),
            );
        }
        let title = ask.title.trim();
        // Industry's sentences, with the limits ReportAsk holds as industry takes them (OB-85).
        let (most, said) = (ReportAsk::TITLE_MAX, ReportAsk::SAID_MAX);
        if title.is_empty() || title.chars().count() > most || title.contains('\n') {
            return refused(
                400,
                format!("The title must be one line of 1 to {most} characters."),
            );
        }
        let expected = ask.expected.trim();
        if expected.is_empty() || expected.chars().count() > said {
            return refused(
                400,
                format!("Say what you expected, in at most {said} characters."),
            );
        }
        if ask.instead.trim().chars().count() > said {
            return refused(
                400,
                format!("Say what happened instead in at most {said} characters."),
            );
        }
        s.filed.push(ask.clone());
        let number = 900 + s.filed.len() as u64;
        let reported = SentReported {
            url: format!("https://example.com/{REPORT_REPO}/issues/{number}"),
            number,
            repo: REPORT_REPO,
            private: true,
        };
        reply(200, &reported)
    }

    async fn skills(&self) -> Said {
        let plugins = self.lock().plugins;
        match plugins {
            Plugins::None => {
                let none = SentSkills {
                    api: 1,
                    chat: "obeya",
                    skills: Vec::new(),
                };
                reply(200, &none)
            }
            Plugins::Sample => reply(200, &sample_skills()),
            Plugins::Down => refused(503, "The factory's plugins cannot be read just now."),
        }
    }

    /// Industry's 404 for every route of the releases of a factory that
    /// plans none.
    fn unplanned(&self) -> Option<Said> {
        self.lock().unplanned.then(|| refused(404, NO_RELEASES))
    }

    async fn releases(&self) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        if self.releases_down.load(Ordering::Relaxed) {
            return refused(503, "The releases cannot be read just now.");
        }
        // A shape made up to test the reader, never one industry sends: its
        // refusals are `{"error"}` alone, and its read of the releases never
        // answers 409 with a board.
        if self.board_refused.load(Ordering::Relaxed) {
            let why = "The releases changed since you last looked.";
            let no = SentRefusedBoard {
                board: self.lock().board(),
                error: why,
            };
            return Said {
                error: Some(why.into()),
                ..reply(409, &no)
            };
        }
        reply(200, &self.lock().board())
    }

    /// A prepare or a release (`step`) of a release of `kind`.
    async fn release_step(&self, step: Step, kind: ReleaseKind) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        let kind = kind.word();
        tokio::time::sleep(PRESS).await;
        let answer = {
            let mut s = self.lock();
            let version = s.version(kind);
            if step == Step::Prepare {
                if let Err(why) = s.can_prepare(kind) {
                    return refused(409, why);
                }
                s.pending = Some(kind);
                s.auto = false;
                s.prepared_at = Some(self.now());
                SentStepped {
                    ok: true,
                    said: format!("The release of {version} is prepared."),
                    version,
                    pull: State::bump(),
                }
            } else {
                if let Err(why) = s.can_release(kind) {
                    return refused(409, why);
                }
                // An automatic bump whose release gained a ticket
                // since it was prepared is closed, not merged
                // (industry's `milestones::release_bump`).
                let k = State::slot_for(kind);
                let more = if s.auto { s.open_in(k) } else { 0 };
                s.pending = None;
                s.auto = false;
                s.prepared_at = None;
                if more > 0 {
                    drop(s);
                    self.tell(Hint::Releases);
                    return refused(409, gained_said(RELEASES[k].2, more));
                }
                // Merged and tagged. A patch rolls nothing; the
                // sample's next never empties, so no minor rolls.
                if kind == "patch" {
                    s.patches += 1;
                }
                SentStepped {
                    ok: true,
                    said: format!(
                        "The version bump to {version} is merged. The release is tagged next."
                    ),
                    version,
                    pull: State::bump(),
                }
            }
        };
        self.tell(Hint::Releases);
        reply(200, &answer)
    }

    async fn plan(&self) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        tokio::time::sleep(PLAN).await;
        let s = self.lock();
        let to = s.auto();
        let (moves, moved, urgent) = s.moves(&to);
        let [current, next, backlog] = s.plan_units(&to);
        let planned = SentPlanned {
            plan: SentPlan {
                board: SentPlanBoard {
                    current,
                    next,
                    backlog,
                },
                moves,
                basis: s.basis(),
            },
            moved,
            urgent,
        };
        reply(200, &planned)
    }

    async fn apply(&self, ask: &ApplyAsk) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        tokio::time::sleep(PRESS).await;
        let moved = {
            let mut s = self.lock();
            if wire::<String>(&ask.basis).as_deref() != Some(s.basis().as_str()) {
                return refused(
                    409,
                    "The releases changed since the plan was made. Look at the new plan.",
                );
            }
            let to = s.auto();
            let (_, moved, _) = s.moves(&to);
            s.order = to;
            moved
        };
        self.tell(Hint::Releases);
        self.tell(Hint::Tickets);
        let applied = SentApplied {
            ok: true,
            said: format!(
                "The plan is applied: {moved} tickets moved. The factory takes them in this order."
            ),
            moved,
        };
        reply(200, &applied)
    }

    async fn move_unit(&self, ask: &MoveAsk) -> Said {
        if let Some(no) = self.unplanned() {
            return no;
        }
        let said = {
            let mut s = self.lock();
            if let Some(b) = &ask.basis
                && *b != s.basis()
            {
                return refused(
                    409,
                    "The releases changed since you last looked. Look at them again, and move it once more.",
                );
            }
            let n = wire::<PinCame>(&ask.pin).map_or(0, |p| p.issue.or(p.epic).unwrap_or(0));
            let slot = match &ask.to {
                Place::Slot(s) => Some(*s),
                Place::AsCame(v) => wire::<String>(v).and_then(|s| Slot::of(&s)),
            };
            let to = match slot {
                Some(Slot::Current) => 0,
                Some(Slot::Next) => 1,
                Some(Slot::Backlog) => 2,
                None => return refused(400, "a release is current, next or backlog"),
            };
            let g = s.group(n);
            let members: Vec<u64> = s
                .order
                .iter()
                .flatten()
                .copied()
                .filter(|m| s.group(*m) == g)
                .collect();
            if members.is_empty() {
                return refused(404, "There is nothing here by that name.");
            }
            // An epic never joins current (D8), as industry's
            // `queue::release::place` refuses it.
            let epic = s.items.get(&g).filter(|i| i.epic).map(|_| g);
            let from = s.slot_of(members[0]).map(|k| RELEASES[k].0);
            if let Some(why) = decide::releases::epic_refused(epic, from, RELEASES[to].0) {
                return refused(409, why);
            }
            // Frozen work moves too (D5), as industry takes it.
            for l in &mut s.order {
                l.retain(|m| !members.contains(m));
            }
            // No place: the end, as industry reads it.
            let at = ask
                .at
                .and_then(|a| usize::try_from(a).ok())
                .unwrap_or(usize::MAX);
            let list = s.order[to].clone();
            let mut starts = Vec::new();
            let mut seen = BTreeSet::new();
            for (i, m) in list.iter().enumerate() {
                if seen.insert(s.group(*m)) {
                    starts.push(i);
                }
            }
            let pos = starts.get(at).copied().unwrap_or(list.len());
            let mut new = list[..pos].to_vec();
            new.extend(&members);
            new.extend_from_slice(&list[pos..]);
            s.order[to] = new;
            if to == 0 {
                format!("#{n} is in {} now, as a patch.", RELEASES[to].2)
            } else {
                format!("#{n} is in {} now.", RELEASES[to].2)
            }
        };
        self.tell(Hint::Releases);
        self.tell(Hint::Tickets);
        reply(200, &SentPlaced { ok: true, said })
    }

    async fn console(&self, n: u64, offset: Option<u64>) -> Said {
        let offset = offset.and_then(|o| usize::try_from(o).ok());
        match self.state_of(n) {
            None => refused(404, "There is no such open ticket here."),
            Some(st) if st != "build" && st != "plan" => reply(200, &SentNoRun { run: () }),
            Some(st) => reply(200, &session_console(n, &st, offset)),
        }
    }

    async fn ticket(&self, n: u64) -> Said {
        match self.lock().view(n, self.now()) {
            Some(v) => reply(200, &v),
            None => refused(404, "There is nothing here by that name."),
        }
    }

    /// A press or a close on ticket `n`, as industry's act takes it.
    async fn act(self: &Arc<Self>, n: u64, act: Act<'_>) -> Said {
        let closes = matches!(act, Act::Close(_));
        let body = ActBody::of(n, &act);
        let w = self;
        let r = async {
            tokio::time::sleep(PRESS).await;
            let Some(state) = w.state_of(n) else {
                return refused(404, "There is nothing here by that name.");
            };
            let acted = body.acted();
            // Industry refuses every press on a ticket of a factory
            // kept by labels alone, but a log (D25).
            if acted != Acted::Other("log") && w.lock().labels_only {
                return refused(409, LABELS_ONLY);
            }
            if acted == Acted::Close {
                return w.closing(n, &state, &body);
            }
            let kind = acted.press();
            // An answer is {issue, choice, by}, as the person signed
            // in (D26); the old press of a box's label is no press.
            if kind == Some(PressKind::Answer) {
                if body.issue.is() != Some(&n)
                    || body.choice.is().is_none()
                    || body.by.is().is_none()
                {
                    return refused(400, "the body is not a press");
                }
                if body.by.is().map(String::as_str) != Some(LOGIN) {
                    return refused(
                        403,
                        "An answer is given as the account signed in, not as another.",
                    );
                }
            }
            if n == BLUEPRINTED
                && let Some(k @ (PressKind::Answer | PressKind::Reply)) = kind
                && let Some(r) = w.blueprint_act(k, &body)
            {
                return r;
            }
            if kind == Some(PressKind::Reply) {
                return refused(409, "No question of the planner waits for a reply.");
            }
            if kind == Some(PressKind::Answer) && n != BLUEPRINTED {
                let view = w.lock().view(n, w.now());
                let offered = view.and_then(|v| v.question).is_some_and(|q| {
                    q.answers
                        .iter()
                        .any(|x| body.choice.is().map(String::as_str) == Some(x.choice))
                });
                if !offered {
                    return refused(409, NOTHING_WAITS);
                }
            }
            let next = match (kind, state.as_str()) {
                (Some(PressKind::Retry), "stop") => Some("build"),
                (Some(PressKind::Start), "approve") => Some("queue"),
                (Some(PressKind::Answer), "ask") => Some("plan"),
                // A plan or a refine, as industry's queue takes them:
                // only for a ticket not ready or in line, and not held.
                (Some(PressKind::Plan | PressKind::Refine), _)
                    if w.lock().held.contains_key(&n) =>
                {
                    return refused(409, HELD_REFUSED);
                }
                (Some(PressKind::Plan | PressKind::Refine), "queue" | "approve") => None,
                (Some(PressKind::Plan | PressKind::Refine), now) => {
                    return refused(409, refused_why(now));
                }
                (Some(PressKind::Top | PressKind::Hold | PressKind::Release), _) => None,
                _ => return refused(409, "That press does not fit the ticket's state."),
            };
            if kind == Some(PressKind::Hold) && busy(&state) {
                return refused(
                    409,
                    "Work in progress is never pulled from the production line.",
                );
            }
            if kind == Some(PressKind::Hold) {
                let reason = body.reason.is().map_or("", |r| r.trim()).to_owned();
                w.lock().held.insert(n, reason);
            }
            if kind == Some(PressKind::Release) {
                w.lock().held.remove(&n);
            }
            if kind == Some(PressKind::Top) {
                let mut s = w.lock();
                if let Some(k) = s.slot_of(n) {
                    let g = s.group(n);
                    let members: Vec<u64> = s.order[k]
                        .iter()
                        .copied()
                        .filter(|m| s.group(*m) == g)
                        .collect();
                    s.order[k].retain(|m| !members.contains(m));
                    let mut new = members;
                    new.extend(s.order[k].iter().copied());
                    s.order[k] = new;
                }
            }
            if let Some(next) = next {
                w.moves(n, next);
            }
            let said = (kind == Some(PressKind::Answer)).then(|| ANSWER_SENT.to_owned());
            w.viewed(n, said)
        }
        .await;
        // The press as industry keeps it for the ticket's flow (D17).
        w.pressed(n, &body, &r);
        // Industry sends the ticket's hint as it takes a press; a close
        // sends its own with the list's.
        if r.ok() && !closes {
            w.tell(Hint::Ticket(n));
        }
        r
    }

    async fn add_point(&self, n: u64, point: &str) -> Said {
        tokio::time::sleep(PRESS).await;
        let point = point.trim();
        if point.is_empty() || point.chars().count() > decide::text::POINT_CHARS {
            return refused(
                400,
                format!(
                    "A point is one or two sentences, at most {} characters.",
                    decide::text::POINT_CHARS
                ),
            );
        }
        {
            let mut s = self.lock();
            if let Some(no) = s.text_refused(n, || being_built(n)) {
                return no;
            }
            s.points.entry(n).or_default().push(point.to_owned());
        }
        self.tell(Hint::Ticket(n));
        let added = SentAdded {
            ok: true,
            url: format!("https://example.com/acme/acme-web/issues/{n}"),
        };
        reply(200, &added)
    }

    async fn change(&self, n: u64, ask: &ChangeAsk) -> Said {
        tokio::time::sleep(PRESS).await;
        let title = ask.title.trim();
        let text = ask.body.as_str();
        // Industry's rule and sentence; Obeya's own limit is the same (OB-85).
        if !decide::text::is_title(title) {
            return refused(
                400,
                format!(
                    "A title is one line of 1 to {} characters.",
                    decide::text::TITLE_CHARS
                ),
            );
        }
        if text.len() > 60_000 {
            return refused(400, "The text is longer than 60000 bytes.");
        }
        let changed = {
            let mut s = self.lock();
            if let Some(no) = s.text_refused(n, || OWN_RUNS.to_owned()) {
                return no;
            }
            let was = s.items.get(&n).map(|i| (i.title.clone(), s.body_of(n, i)));
            let changed = was.as_ref().is_none_or(|(t, b)| t != title || b != text);
            s.points.remove(&n);
            s.bodies.insert(n, text.to_owned());
            if let Some(i) = s.items.get_mut(&n) {
                i.title = title.to_owned();
            }
            changed
        };
        self.tell(Hint::Ticket(n));
        self.tell(Hint::Tickets);
        reply(200, &SentChanged { number: n, changed })
    }

    async fn comment(&self, n: u64, ask: &CommentAsk) -> Said {
        let url = SentUrl {
            url: format!("https://example.com/acme/acme-web/issues/{n}#new"),
        };
        if n != ASKED {
            return reply(200, &url);
        }
        // A comment on a ticket with an open ask is its answer, so
        // industry wants that said (A15).
        let mut s = self.lock();
        if s.asking && !ask.answers_ask {
            let ask = SentAsk {
                question: ASK_QUESTION,
                options: ASK_OPTIONS,
                answers: None,
            };
            return refusal(
                409,
                "The millwright waits for an answer here. This comment will be taken as your answer."
                    .to_owned(),
                Some(ask),
            );
        }
        s.asking = false;
        reply(200, &url)
    }

    async fn file(&self, ask: &FileAsk) -> Said {
        tokio::time::sleep(FILING).await;
        let (n, subs, epic, slot, title) = {
            let mut s = self.lock();
            let title = ask.title.clone();
            let epic = ask.epic.filter(|e| s.items.get(e).is_some_and(|i| i.epic));
            let subs_in: Vec<String> = ask.subs.iter().map(|x| x.title.clone()).collect();
            // Sub-tickets filed into an epic join it, and no parent is
            // filed: the answer's number is then the epic's.
            let joins = epic.is_some() && !subs_in.is_empty();
            let n = match epic {
                Some(e) if joins => e,
                _ => s.free_number(442),
            };
            let mut subs = Vec::new();
            let mut next = n + 1;
            for _ in &subs_in {
                next = s.free_number(next.max(458));
                subs.push(next);
                next += 1;
            }
            if !joins {
                s.items.insert(
                    n,
                    Item {
                        title: title.clone(),
                        state: "queue".to_owned(),
                        epic: !subs.is_empty(),
                        parts: subs.clone(),
                        parent: epic,
                    },
                );
            }
            for (k, t) in subs.iter().zip(&subs_in) {
                s.items.insert(
                    *k,
                    Item {
                        title: t.clone(),
                        state: "queue".to_owned(),
                        epic: false,
                        parts: Vec::new(),
                        parent: Some(n),
                    },
                );
            }
            let filed: Vec<u64> = if subs.is_empty() {
                vec![n]
            } else {
                subs.clone()
            };
            let slot = match epic {
                Some(e) => {
                    // After the epic's other tickets, in its release.
                    let k = s.slot_of(e).unwrap_or(2);
                    let parts = s.items.get(&e).map(|i| i.parts.clone()).unwrap_or_default();
                    let at = s.order[k]
                        .iter()
                        .rposition(|x| parts.contains(x))
                        .map_or(s.order[k].len(), |i| i + 1);
                    s.order[k].splice(at..at, filed.iter().copied());
                    if let Some(i) = s.items.get_mut(&e) {
                        i.parts.extend(&filed);
                    }
                    k
                }
                None => {
                    s.order[2].extend(&filed);
                    2
                }
            };
            (n, subs, epic, slot, RELEASES[slot].1)
        };
        self.tell(Hint::Tickets);
        let filed = SentFiled {
            number: n,
            url: format!("https://example.com/acme/acme-web/issues/{n}"),
            subs: subs
                .iter()
                .map(|k| SentIssue {
                    number: *k,
                    url: format!("https://example.com/acme/acme-web/issues/{k}"),
                })
                .collect(),
            epic,
            release: SentRelease {
                slot: RELEASES[slot].0.word(),
                title,
            },
        };
        reply(200, &filed)
    }
}

impl Industry for FixtureIndustry {
    // ---- the person

    fn take<'a>(&'a self, _code: &'a str, _verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        Box::pin(async move { self.0.take().await.read(&self.0, read::take) })
    }

    fn me<'a>(&'a self, _session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move { self.0.me().await.read(&self.0, read::me) })
    }

    fn sign_out<'a>(&'a self, _session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        Box::pin(async move { self.0.sign_out().await.read(&self.0, read::sign_out) })
    }

    // Not a factory's route: the person's standing in any factory asked.
    fn access<'a>(&'a self, _on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        Box::pin(async move { self.0.access().await.read(&self.0, read::access) })
    }

    // ---- the factory's records

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move {
            at(on, || self.0.tickets())
                .await
                .read(&self.0, read::tickets)
        })
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move {
            at(on, || self.0.releases())
                .await
                .read(&self.0, read::releases)
        })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>> {
        Box::pin(async move {
            at(on, || self.0.ticket(n))
                .await
                .read(&self.0, read::ticket)
        })
    }

    fn console<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        offset: Option<u64>,
    ) -> Fut<'a, Result<Console, Fail>> {
        Box::pin(async move {
            at(on, || self.0.console(n, offset))
                .await
                .read(&self.0, read::console)
        })
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
        Box::pin(async move { at(on, || self.0.flow(n)).await.read(&self.0, read::flow) })
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
        Box::pin(async move {
            at(on, || self.0.may_report())
                .await
                .read(&self.0, read::may_report)
        })
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>> {
        Box::pin(async move { at(on, || self.0.skills()).await.read(&self.0, read::skills) })
    }

    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            if on.factory != FACTORY {
                return Err(Down::Unreachable);
            }
            if self.0.now() < self.0.lost_until.load(Ordering::Relaxed) {
                if !self.0.flap.load(Ordering::Relaxed) {
                    return Err(Down::Unreachable);
                }
                let (tx, out) = mpsc::channel(1);
                let _ = tx.try_send(Hint::Queue);
                return Ok(out);
            }
            let mut rx = self.0.events.subscribe();
            let mut cut = self.0.cut.subscribe();
            let (tx, out) = mpsc::channel(64);
            tokio::spawn(async move {
                loop {
                    let h = tokio::select! {
                        h = rx.recv() => h,
                        _ = cut.changed() => return,
                    };
                    match h {
                        Ok(h) => {
                            if tx.send(h).await.is_err() {
                                return;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => return,
                    }
                }
            });
            Ok(out)
        })
    }

    // ---- the releases

    fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
        Box::pin(async move { at(on, || self.0.plan()).await.read(&self.0, read::plan) })
    }

    fn apply<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a ApplyAsk,
    ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.apply(ask))
                .await
                .read(&self.0, read::apply)
        })
    }

    fn move_unit<'a>(
        &'a self,
        on: On<'a>,
        ask: &'a MoveAsk,
    ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.move_unit(ask))
                .await
                .read(&self.0, read::move_unit)
        })
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.release_step(Step::Prepare, kind))
                .await
                .read(&self.0, read::release_pressed)
        })
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: ReleaseKind,
    ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.release_step(Step::Release, kind))
                .await
                .read(&self.0, read::release_pressed)
        })
    }

    // ---- a ticket

    fn press<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        press: &'a Press,
    ) -> Fut<'a, Result<Answered<View>, Fail>> {
        Box::pin(async move {
            at(on, || self.0.act(n, Act::Press(press)))
                .await
                .read(&self.0, read::press)
        })
    }

    fn close<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        close: &'a Close,
    ) -> Fut<'a, Result<answers::Closed, Fail>> {
        Box::pin(async move {
            at(on, || self.0.act(n, Act::Close(close)))
                .await
                .read(&self.0, read::close)
        })
    }

    fn add_point<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        point: &'a str,
    ) -> Fut<'a, Result<TextAdded, Fail>> {
        Box::pin(async move {
            at(on, || self.0.add_point(n, point))
                .await
                .read(&self.0, read::add_point)
        })
    }

    fn change<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a ChangeAsk,
    ) -> Fut<'a, Result<Changed, Fail>> {
        Box::pin(async move {
            at(on, || self.0.change(n, ask))
                .await
                .read(&self.0, read::change)
        })
    }

    fn comment<'a>(
        &'a self,
        on: On<'a>,
        n: u64,
        ask: &'a CommentAsk,
    ) -> Fut<'a, Result<Comment, Fail>> {
        Box::pin(async move {
            at(on, || self.0.comment(n, ask))
                .await
                .read(&self.0, read::comment)
        })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<answers::Filed, Fail>> {
        Box::pin(async move { at(on, || self.0.file(ask)).await.read(&self.0, read::file) })
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
        Box::pin(async move {
            at(on, || self.0.report(ask))
                .await
                .read(&self.0, read::report)
        })
    }
}

/// Canned helper turns, by the prototype's rules.
pub struct FixtureModel(pub Arc<World>);

const NEEDS_ME: &str = "Three things need you:\n\n- **#418** needs a decision on how rate limits count.\n- **#431** paused on a check.\n- **#425** is ready to start once approved.\n\nPick one under **Needs you** to go through it.";
const RELEASE: &str = "**0.9 Ripeä Ilves**: 7 of 13 tickets finished.\n\n- Dark mode needs a final review.\n- The ticket wizard has 3 pieces left.\n- Rate limits wait on one decision from you.";

fn split_of(text: &str, problem: bool) -> Vec<String> {
    if problem {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    if lower.contains("search") {
        return vec![
            "Search box in the top bar".into(),
            "Find tickets by the words in their text".into(),
            "Show the best matches first".into(),
        ];
    }
    if lower.contains("email") || lower.contains("report") || lower.contains("weekly") {
        return vec![
            "Collect the week's finished work".into(),
            "Write the email".into(),
            "Send it every Friday".into(),
        ];
    }
    let short = decide::naming::title_from(text);
    vec![
        format!("{short}, a first version"),
        "Help text and friendly empty states".into(),
        "Checks that show it works".into(),
    ]
}

/// The line of a sample ticket's text a sample change replaces.
const DONE_LINE: &str = "It works the way it is described here.";

/// A sample change asked for: a line that starts with "change", without its
/// lead, as a sentence. None for any other line.
fn change_asked(u: &str) -> Option<String> {
    let t = u.trim();
    if !t.to_lowercase().starts_with("change") {
        return None;
    }
    let lower = t.to_lowercase();
    let rest = [
        "change it so that ",
        "change it so ",
        "change the ticket: ",
        "change the ticket so ",
        "change it: ",
        "change ",
    ]
    .iter()
    .find(|p| lower.starts_with(*p))
    .map_or(t, |p| &t[p.len()..])
    .trim();
    let mut c = rest.chars();
    let first: String = c.next()?.to_uppercase().collect();
    let s = format!("{first}{}", c.as_str());
    Some(if s.ends_with(['.', '?', '!']) {
        s
    } else {
        format!("{s}.")
    })
}

/// The ticket's text in the brief the helper is given.
fn brief_text(system: &str) -> String {
    system
        .lines()
        .find_map(|l| l.strip_prefix(turn::TICKET_DATA))
        .and_then(|b| serde_json::from_str::<Value>(b).ok())
        .and_then(|v| v["text"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The first line under a heading of a ticket's text.
fn under(text: &str, heading: &str) -> Option<String> {
    let mut lines = text
        .lines()
        .skip_while(|l| l.trim() != format!("## {heading}"));
    lines.next()?;
    lines
        .map(str::trim)
        .find(|l| !l.is_empty())
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.trim_start_matches("- ").to_owned())
}

/// A sample answer to a question about a ticket, from its text.
fn text_answer(n: u64, text: &str) -> String {
    match (under(text, "What"), under(text, "Done when")) {
        (Some(w), Some(d)) => {
            format!("#{n}'s text says: \u{201c}{w}\u{201d} It is done when \u{201c}{d}\u{201d}")
        }
        (Some(w), None) => {
            format!("#{n}'s text says: \u{201c}{w}\u{201d} It does not say when it is done.")
        }
        _ => format!("#{n}'s text does not say what it does."),
    }
}

/// When a sample draft is done, in the prototype's words.
const DRAFT_DONE: &str = "Done when: it works the way you described.";

/// A sample sub-ticket's text: what it is, and when it is done (D11).
fn sub_body(title: &str) -> String {
    format!(
        "## What\n\n{title}.\n\n## Done when\n\n- It can be tried on its own, and what was built before it still works."
    )
}

/// A sub-ticket as the helper drafts it.
#[derive(Serialize)]
struct SubArg {
    title: String,
    body: String,
}

fn subs_json(titles: &[String]) -> Vec<SubArg> {
    titles
        .iter()
        .map(|t| SubArg {
            title: t.clone(),
            body: sub_body(t),
        })
        .collect()
}

/// A sample rule, as the prototype's: a new chat's first words that ask for
/// something to be built are drafted at once (D11). The words after a colon,
/// split at commas and "and", are its parts: two or more make an epic of
/// them, at most ten, and one stays one ticket. With no colon it stays one
/// ticket, and a fix is a problem, never split. The real helper judges the
/// size itself. Gives the kind, the title and the parts.
fn first_draft(text: &str) -> Option<(&'static str, String, Vec<String>)> {
    let lower = text.to_lowercase();
    let wants = [
        "add ",
        "build ",
        "make ",
        "fix ",
        "we need ",
        "i want ",
        "i would like ",
        "let people ",
    ];
    if !wants.iter().any(|w| lower.starts_with(w)) {
        return None;
    }
    let problem = lower.starts_with("fix ");
    let (head, rest) = text.split_once(':').unwrap_or((text, ""));
    let parts: Vec<String> = rest
        .replace(", and ", ",")
        .replace(" and ", ",")
        .replace(';', ",")
        .split(',')
        .map(|p| p.trim().trim_end_matches('.'))
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        })
        .collect();
    let parts = if problem || parts.len() < 2 {
        Vec::new()
    } else {
        parts.into_iter().take(decide::filing::SUBS_MAX).collect()
    };
    let kind = if problem { "problem" } else { "idea" };
    Some((kind, head.trim().trim_end_matches('.').to_owned(), parts))
}

/// A call of `tool`, with an id the fixture knows again in its result,
/// and `args` written as a model writes them.
fn call(tool: Tool, args: impl Serialize) -> ToolCall {
    ToolCall {
        id: call_id(tool),
        name: tool.name().to_owned(),
        args: Args::parse(&serde_json::to_string(&args).unwrap_or_default()),
    }
}

fn call_id(tool: Tool) -> String {
    format!("fx-{}", tool.name())
}

impl FixtureModel {
    fn answer(&self, messages: &[Message]) -> Answer {
        let done = |text: String, calls: Vec<ToolCall>| Answer {
            text: Some(text),
            calls,
            tokens: 100,
            cut: false,
        };
        let system = messages.first().map(Message::text).unwrap_or("");
        // A turn the sample plugin shapes (D14).
        let shaped = system.contains(decide::skills::FROM_THE_PLUGIN);
        // A second round, after the tools ran: the same words again, or,
        // when the point for the text was refused, why; in a shaped turn,
        // also why a press was refused.
        if matches!(messages.last(), Some(Message::Tool { .. })) {
            let results: Vec<(String, Value)> = messages
                .iter()
                .rev()
                .map_while(|m| match m {
                    Message::Tool { call, result } => Some((call, result)),
                    _ => None,
                })
                .filter_map(|(call, result)| {
                    let v: Value = serde_json::from_str(result.as_str()).ok()?;
                    Some((call.clone(), v))
                })
                .collect();
            // A press refused as sent already: what was sent, and that the
            // factory acts on it at its next look (D16).
            if let Some(say) = results
                .iter()
                .find(|(id, v)| *id == call_id(Tool::ProposePress) && v["error"].is_string())
                .and_then(|(_, v)| v["say"].as_str())
            {
                return done(say.to_owned(), vec![]);
            }
            let refused = results.iter().find_map(|(id, v)| {
                ([Tool::ProposeText, Tool::ProposeChange, Tool::ReadProgress]
                    .into_iter()
                    .any(|t| *id == call_id(t))
                    || shaped && *id == call_id(Tool::ProposePress))
                .then(|| v["error"].as_str().map(str::to_owned))
                .flatten()
            });
            if let Some(why) = refused {
                return done(why, vec![]);
            }
            let said = messages
                .iter()
                .rev()
                .find(|m| matches!(m, Message::Assistant { .. }))
                .map(|m| m.text().to_owned())
                .unwrap_or_default();
            if said.trim().is_empty()
                && let Some(say) = results.iter().find_map(|(_, v)| v["say"].as_str())
            {
                return done(say.to_owned(), vec![]);
            }
            return done(said, vec![]);
        }
        let wizard = system.contains("help them file a good ticket");
        let about = system
            .lines()
            .find_map(|l| l.strip_prefix(turn::ABOUT))
            .and_then(|l| l.split('#').nth(1))
            .and_then(|l| l.trim_end_matches('.').parse::<u64>().ok());
        let users: Vec<&Message> = messages
            .iter()
            .filter(|m| matches!(m, Message::User(_)))
            .collect();
        let u = users.last().map(|m| m.text()).unwrap_or("");
        let prev = messages
            .iter()
            .rev()
            .find(|m| matches!(m, Message::Assistant { .. }))
            .map(Message::text)
            .unwrap_or("");
        // A note, in the person's place: its text.
        fn note(t: &str) -> Option<&str> {
            t.strip_prefix(turn::NOTE_LEAD)
        }
        let continued = |t: &str| note(t).is_some_and(|r| r.starts_with("Continued here from"));
        if u.starts_with(turn::INTRO) {
            return self.intro(about.unwrap_or(0));
        }
        if let Some(rest) = u.strip_prefix(turn::CATCH_UP_ASK) {
            let list =
                serde_json::from_str::<Vec<String>>(rest.trim_end_matches(')')).unwrap_or_default();
            let items: Vec<String> = list
                .iter()
                .map(|t| format!("- \u{201c}{t}\u{201d}"))
                .collect();
            let them = if list.len() == 1 { "it" } else { "them" };
            return done(
                format!(
                    "The work on #{} is done. What you asked while it was frozen:\n\n{}\n\nNothing in the work conflicts with {them}. Any of them can become a new ticket.",
                    about.unwrap_or(0),
                    items.join("\n")
                ),
                vec![],
            );
        }
        if let Some(rest) = note(u).and_then(|r| r.strip_prefix("Ran /")) {
            let name = rest.split([' ', '(']).next().unwrap_or("");
            let text = match name {
                "check" => {
                    "- #423 and #424 touch the dashboard's colours; both passed review.\n- #416 changes how requests are counted; the limit itself waits on #418.\n\nNothing that merged looks likely to break the release."
                }
                "standup" => {
                    "- Finished: #424.\n- Started: #429.\n- Stuck: #431, paused on a check."
                }
                "risks" => {
                    "- #419 and #420 wait on the decision in #418.\n- #428 starts only after #427 merges."
                }
                _ => "Done. Ask if anything in it needs a closer look.",
            };
            return done(text.to_owned(), vec![]);
        }
        if continued(u)
            || prev.is_empty()
                && users
                    .iter()
                    .any(|m| m.text().contains("Continued here from"))
        {
            return done(
                match about {
                    Some(n) => format!("Picked up here. Looking into it with #{n} in mind."),
                    None => "Picked up here. Carrying on from where this chat left off.".to_owned(),
                },
                vec![],
            );
        }
        let last_two: Vec<&str> = users.iter().rev().take(2).map(|m| m.text()).collect();
        if last_two.iter().any(|t| continued(t)) {
            return done(
                match about {
                    Some(n) => format!("Picked up here. Looking into it with #{n} in mind."),
                    None => "Picked up here. Carrying on from where this chat left off.".to_owned(),
                },
                vec![],
            );
        }
        if prev.starts_with("This sounds like what you discussed") {
            return done(
                match about {
                    Some(n) => format!("Looking into it here, with #{n} in mind."),
                    None => "Answering here.".to_owned(),
                },
                vec![],
            );
        }
        if u == "Not now" {
            return done("It stays as it is.".to_owned(), vec![]);
        }
        if u == "What needs me?" {
            return done(NEEDS_ME.to_owned(), vec![]);
        }
        if u == "How is 0.9 going?" {
            return done(RELEASE.to_owned(), vec![]);
        }
        // Sample rules, as the prototype's, for a ticket's chat (not an
        // epic's). While its own work goes on, a question is answered from
        // where it stands and a change asked for is kept for later (D6).
        let ticket_chat = !wizard && !system.contains(&format!("{}epic #", turn::ABOUT));
        if ticket_chat && let Some(n) = about {
            // Its own work: being built, or its blueprint drawn; not its epic's.
            let frozen_while = |kind: Kind| {
                system.contains(&format!(
                    "{}{}",
                    turn::FROZEN_WHILE,
                    decide::state::frozen_while(kind.word())
                ))
            };
            if frozen_while(Kind::Running) || frozen_while(Kind::Planning) {
                if asks(u) {
                    return done(
                        String::new(),
                        vec![call(Tool::ReadProgress, json!({"number": n}))],
                    );
                }
                return done(String::new(), vec![call(Tool::KeepForLater, json!({}))]);
            }
            // The blueprint sample's rules (D16), as the prototype's, while
            // the session is open: put into the ticket, the drafted blueprint
            // is filed by its answer; the session is ended by its own; and a
            // point settled goes to the planner in the person's words, since
            // the text is not read again until the session ends.
            if system.contains(turn::SESSION_IS_OPEN) {
                let low = u.to_lowercase();
                let draft = system.contains("\"drafted\":");
                if draft
                    && (low.contains("into the ticket") || low.contains("to the ticket"))
                    && (low.contains("plan") || low.contains("blueprint"))
                {
                    return done(
                        format!(
                            "The drafted blueprint for #{n} is the factory's newest comment on it. Press {} to make it the ticket's text.",
                            decide::blueprint::UPDATE_ISSUE
                        ),
                        vec![call(
                            Tool::ProposePress,
                            json!({"number": n, "kind": "answer", "choice": decide::blueprint::UPDATE_ISSUE}),
                        )],
                    );
                }
                if low.contains("end") && low.contains("session") {
                    return done(
                        format!(
                            "Press {} to end the blueprint's session. No new turn runs for it.",
                            decide::blueprint::END_SESSION
                        ),
                        vec![call(
                            Tool::ProposePress,
                            json!({"number": n, "kind": "answer", "choice": decide::blueprint::END_SESSION}),
                        )],
                    );
                }
                if u.split(|c: char| !c.is_alphanumeric())
                    .any(|w| w.eq_ignore_ascii_case("should"))
                    && let Some(point) = decide::text::point_of(u)
                {
                    return done(
                        String::new(),
                        vec![
                            call(Tool::ProposeText, json!({"number": n, "point": point})),
                            call(
                                Tool::ProposePress,
                                json!({"number": n, "kind": "reply", "words": u.trim()}),
                            ),
                        ],
                    );
                }
            }
            // A sample rule of the plugin's sample: "Hold it: why" asks for a
            // hold with that reason, which a shaped turn does not offer.
            if shaped && let Some(why) = u.strip_prefix("Hold it: ") {
                return done(
                    String::new(),
                    vec![call(
                        Tool::ProposePress,
                        json!({"number": n, "kind": "hold", "reason": why}),
                    )],
                );
            }
            if let Some(ask) = change_asked(u) {
                if system.contains(turn::FROZEN_WHILE) {
                    return done(String::new(), vec![call(Tool::KeepForLater, json!({}))]);
                }
                let text = brief_text(system);
                let body = if text.contains(DONE_LINE) {
                    text.replacen(DONE_LINE, &ask, 1)
                } else {
                    format!("{}\n\n{ask}", text.trim_end())
                };
                return done(
                    format!(
                        "This changes #{n}'s text as shown. Press {} to make the change; nothing is written before.",
                        decide::text::CHANGE_TICKET
                    ),
                    vec![call(
                        Tool::ProposeChange,
                        json!({"number": n, "body": body}),
                    )],
                );
            }
        }
        // A sample rule, as the prototype's: a line with "should" in a
        // ticket's chat settles a point its text does not have.
        if !wizard
            && let Some(n) = about
            && u.split(|c: char| !c.is_alphanumeric())
                .any(|w| w.eq_ignore_ascii_case("should"))
            && let Some(point) = decide::text::point_of(u)
        {
            let point = if point.ends_with(['.', '?', '!']) {
                point
            } else {
                format!("{point}.")
            };
            return done(
                format!(
                    "That is not in #{n}'s text yet, so a refine would not see it. Press {} to add it under {}. {}",
                    decide::text::ADD_TO_TICKET,
                    AGREED,
                    decide::text::ENDS_GO_AHEAD
                ),
                vec![call(
                    Tool::ProposeText,
                    json!({"number": n, "point": point}),
                )],
            );
        }
        if ticket_chat
            && let Some(n) = about
            && asks(u)
        {
            return done(text_answer(n, &brief_text(system)), vec![]);
        }
        if !wizard {
            return done(
                format!(
                    "Looking into #{}. The answer will follow here.",
                    about.unwrap_or(0)
                ),
                vec![],
            );
        }
        let idea = "An idea for something new or better";
        let problem = "Something isn't working";
        match u {
            "Yes, please" => {
                return done(
                    "Is this an idea for something new or better, or is something not working?"
                        .to_owned(),
                    vec![call(
                        Tool::OfferChoices,
                        json!({"choices": [idea, problem]}),
                    )],
                );
            }
            "No, just asking" => {
                return done(
                    "Ask anything about how the work is going.".to_owned(),
                    vec![],
                );
            }
            x if x == idea => return done("What should it do?".to_owned(), vec![]),
            x if x == problem => {
                return done(
                    "What happens, and what did you expect instead?".to_owned(),
                    vec![],
                );
            }
            _ => {}
        }
        if prev.starts_with("What should it do?")
            || prev.starts_with("What happens, and what did you expect instead?")
        {
            return done(
                "This looks related to **Rate limits on the ticket API** (#415). Add it there?"
                    .to_owned(),
                vec![call(
                    Tool::OfferChoices,
                    json!({"choices": ["Yes, add it to #415", "No, something new"]}),
                )],
            );
        }
        if u.starts_with("Yes, add it to #") || u == "No, something new" {
            let epic = u
                .strip_prefix("Yes, add it to #")
                .and_then(|n| n.parse::<u64>().ok());
            let is_problem = users.iter().any(|m| m.text() == problem);
            // What the person said: the message before the question about an epic.
            let at = messages
                .iter()
                .rposition(|m| m.text().starts_with("This looks related to"))
                .unwrap_or(0);
            let said = messages[..at]
                .iter()
                .rev()
                .find(|m| matches!(m, Message::User(_)))
                .map(|m| m.text().to_owned())
                .unwrap_or_default();
            let subs = subs_json(&split_of(&said, is_problem));
            let mut text = if subs.is_empty() {
                "Here is the ticket. Review it, change what you need, and file when ready."
                    .to_owned()
            } else {
                format!(
                    "This is more than one piece of work, so it is split into **{} sub-tickets** that can be built one at a time. Review them, untick any you do not want, and file when ready.",
                    subs.len()
                )
            };
            if shaped {
                text.push_str(SHAPED_SAID);
            }
            let mut args = json!({
                "kind": if is_problem { "problem" } else { "idea" },
                "title": short_title(&said),
                "body": format!("What: {said}.\n\n{DRAFT_DONE}"),
                "subs": subs,
            });
            if let Some(e) = epic {
                args["epic"] = json!(e);
            }
            return done(text, vec![call(Tool::DraftTicket, args)]);
        }
        if prev.is_empty()
            && let Some((kind, title, parts)) = first_draft(u)
        {
            let mut text = if parts.is_empty() {
                "This is one piece of work, so it stays one ticket. Review it, change what you need, and file when ready.".to_owned()
            } else {
                format!(
                    "This is more than one piece of work, so it is drafted as an epic of **{} tickets**, built in this order. Review them, untick any you do not want, and file when ready.",
                    parts.len()
                )
            };
            if shaped {
                text.push_str(SHAPED_SAID);
            }
            let args = json!({
                "kind": kind,
                "title": short_title(&title),
                "body": format!("What: {}.\n\n{DRAFT_DONE}", u.trim_end_matches('.')),
                "subs": subs_json(&parts),
            });
            return done(text, vec![call(Tool::DraftTicket, args)]);
        }
        done(
            "Write it up as a ticket?".to_owned(),
            vec![call(
                Tool::OfferChoices,
                json!({"choices": ["Yes, please", "No, just asking"]}),
            )],
        )
    }

    fn intro(&self, n: u64) -> Answer {
        let w = &self.0;
        let done = |text: String, calls: Vec<ToolCall>| Answer {
            text: Some(text),
            calls,
            tokens: 100,
            cut: false,
        };
        let title = w.title(n).unwrap_or_default();
        let parts = w.parts(n);
        if !parts.is_empty() {
            let finished = parts
                .iter()
                .filter(|p| w.state_of(**p).as_deref() == Some("ship"))
                .count();
            let left: Vec<String> = parts
                .iter()
                .filter(|p| w.state_of(**p).as_deref() != Some("ship"))
                .map(|p| {
                    let kind = obeya_kind(&w.state_of(*p).unwrap_or_default());
                    format!(
                        "- **#{p}** {}, {}",
                        w.title(*p).unwrap_or_default(),
                        decide::state::state_words(&kind)
                    )
                })
                .collect();
            return done(
                format!(
                    "**{title}**: {finished} of {} pieces are finished. Still to do:\n\n{}",
                    parts.len(),
                    left.join("\n")
                ),
                vec![call(
                    Tool::ProposePress,
                    json!({"number": n, "kind": "top"}),
                )],
            );
        }
        match n {
            418 => done(
                "Rate limits need one decision: should a limit apply to **each account** or to **each internet address**?\n\nPer account is fairer when many people share one network. Per address also limits anyone not signed in.".to_owned(),
                vec![
                    call(Tool::ProposePress, json!({"number": 418, "kind": "answer", "choice": "Per account"})),
                    call(Tool::ProposePress, json!({"number": 418, "kind": "answer", "choice": "Per internet address"})),
                ],
            ),
            431 => done(
                "#431 paused because an automatic check ran longer than allowed. The change itself passed review; nothing is broken.\n\nTrying again is the usual fix.".to_owned(),
                vec![call(Tool::ProposePress, json!({"number": 431, "kind": "retry"}))],
            ),
            425 => done(
                "#425 removes an old version of the ticket wizard that is no longer used. It starts once approved.".to_owned(),
                vec![call(Tool::ProposePress, json!({"number": 425, "kind": "start"}))],
            ),
            _ => {
                let kind = obeya_kind(&w.state_of(n).unwrap_or_default());
                done(format!("**#{n}** {title} is {}.", decide::state::state_words(&kind)), vec![])
            }
        }
    }
}

impl Model for FixtureModel {
    fn ask<'a>(
        &'a self,
        messages: &'a [Message],
        _tools: &'a [ToolSpec],
    ) -> Fut<'a, Result<Answer, Failure>> {
        Box::pin(async move { Ok(self.answer(messages)) })
    }
}

/// The fixture person's store, as the prototype seeds it: their chats, two
/// pins, recently opened tickets and the commands, the shared ones too.
/// A helper's question with `items`, and the one chosen.
fn asked(items: Vec<Choice>, chosen: Option<&str>) -> LineData {
    LineData {
        choices: Some(Choices {
            offer: false,
            items,
            chosen: chosen.map(str::to_owned),
        }),
        ..LineData::default()
    }
}

/// The tour was offered already, unless `first`: a first sign-in.
pub fn seed(
    world: &World,
    stores: &dyn Store,
    memory: &dyn Memory,
    first: bool,
    now: i64,
) -> Result<(), String> {
    let p = stores.person(LOGIN)?;
    for c in p.commands(FACTORY)? {
        p.remove_command(FACTORY, &c.name)?;
        stores.share_command(FACTORY, &c.name, LOGIN, None, 0)?;
    }
    if let Some(e) = stores.clear(LOGIN)?.after {
        return Err(e.into());
    }
    memory.clear(LOGIN).map_err(|e| e.to_string())?;
    p.forget_uses()?;
    p.set_anchors(FACTORY, false, false)?;
    p.set_toured((!first).then_some(now))?;
    let h = |hours: i64| now - hours * 3_600_000;
    let title = |n: u64| world.title(n).unwrap_or_default();

    let line =
        |cid: &str, at: i64, who: Speaker, text: &str, data: LineData| -> Result<(), String> {
            let (l, _) = p.append(cid, at, who.clone(), text, data)?;
            if who != Speaker::Status {
                memory
                    .add(
                        LOGIN,
                        &obeya_port::memory::Doc {
                            factory: FACTORY.to_owned(),
                            cid: cid.to_owned(),
                            seq: l.seq,
                            at,
                            who: who.as_str().to_owned(),
                            text: text.to_owned(),
                        },
                    )
                    .map_err(|e| e.to_string())?;
            }
            Ok(())
        };
    // The prototype's chat ids, so an address to one holds across resets.
    let chat = |cid: &str, kind: ChatKind, ticket: Option<u64>, t: Option<String>| {
        stores
            .make_chat(LOGIN, FACTORY, cid, kind, ticket, t, now)?
            .ok_or_else(|| format!("the chat id {cid} cannot be used"))
    };
    let ask_kind = "Is this an idea for something new or better, or is something not working?";
    let idea = "An idea for something new or better";

    for (cid, t, hours, ask, filed) in [
        ("sg4nf3e7s", "Sign-in feels slow", 520, false, None),
        ("dvedat2s9", "Can tickets have due dates?", 470, true, None),
        ("sp3x9rt4e", "Spreadsheet export", 400, false, Some(450)),
        ("r3ea5en7s", "Release notes", 210, false, Some(445)),
    ] {
        let c = chat(cid, ChatKind::Wizard, None, Some(t.to_owned()))?;
        if ask {
            line(&c.cid, h(hours), Speaker::Person, t, LineData::default())?;
            line(
                &c.cid,
                h(hours),
                Speaker::Helper,
                "Not yet. It can be written up as an idea for the team.",
                LineData::default(),
            )?;
            // A line of a kind a later plugin adds, with its blocks: it is
            // drawn as its text (D31).
            let blocks = json!({"blocks": [{"type": "table", "rows": [["In line", 3], ["Being built", 2], ["In review", 2]]}]});
            line(
                &c.cid,
                h(hours),
                Speaker::Other("card".to_owned()),
                CARD,
                serde_json::from_value(blocks).map_err(|e| e.to_string())?,
            )?;
        } else {
            line(
                &c.cid,
                h(hours),
                Speaker::Person,
                "Start a new ticket",
                LineData::default(),
            )?;
            line(
                &c.cid,
                h(hours),
                Speaker::Helper,
                ask_kind,
                LineData::default(),
            )?;
        }
        if let Some(n) = filed {
            line(
                &c.cid,
                h(hours),
                Speaker::Note,
                &format!("@{LOGIN} filed #{n}"),
                LineData::default(),
            )?;
            stores.set_filed(LOGIN, &c.cid, n)?;
            stores.watch(LOGIN, FACTORY, n, &c.cid)?;
        }
    }

    let c = chat(
        "wk7r3p2tm",
        ChatKind::Wizard,
        None,
        Some("Weekly report by email".to_owned()),
    )?;
    let at = h(190);
    line(
        &c.cid,
        at,
        Speaker::Person,
        "Start a new ticket",
        LineData::default(),
    )?;
    let items = vec![
        Choice::new(0, idea, Action::Reply),
        Choice::new(1, "Something isn't working", Action::Reply),
    ];
    line(
        &c.cid,
        at,
        Speaker::Helper,
        ask_kind,
        asked(items, Some("c1")),
    )?;
    line(&c.cid, at, Speaker::Person, idea, LineData::default())?;
    line(
        &c.cid,
        at,
        Speaker::Person,
        "A short email every Friday with what merged that week",
        LineData::default(),
    )?;
    line(
        &c.cid,
        at,
        Speaker::Note,
        &format!("@{LOGIN} filed #436"),
        LineData::default(),
    )?;
    let d = Draft {
        kind: "idea".to_owned(),
        title: "Weekly report by email".to_owned(),
        body: "A short email every Friday with what merged that week".to_owned(),
        epic: None,
        split: false,
        subs: Vec::new(),
        filed: Some(Filed {
            number: 436,
            subs: Vec::new(),
        }),
        shaped: None,
    };
    stores.set_draft(LOGIN, &c.cid, Some(&d))?;
    stores.set_filed(LOGIN, &c.cid, 436)?;
    stores.watch(LOGIN, FACTORY, 436, &c.cid)?;

    // A ticket's chat opens with the helper's word on it, as a new one does.
    let c = chat("dk4m6de2h", ChatKind::Epic, Some(421), Some(title(421)))?;
    line(
        &c.cid,
        h(26),
        Speaker::Helper,
        &format!("**{}** has three pieces: #422, #423 and #424.", title(421)),
        LineData::default(),
    )?;
    line(
        &c.cid,
        h(26),
        Speaker::Person,
        "Is dark mode ready for 0.9?",
        LineData::default(),
    )?;
    line(
        &c.cid,
        h(26),
        Speaker::Helper,
        "Two of three pieces are finished; the last is in review. It is on track for 0.9.",
        LineData::default(),
    )?;
    for n in [421, 422, 423, 424] {
        stores.watch(LOGIN, FACTORY, n, &c.cid)?;
    }
    stores.set_pinned(LOGIN, &c.cid, Some(now - 2))?;

    let c = chat("w4z7rdk2a", ChatKind::Ticket, Some(427), Some(title(427)))?;
    line(
        &c.cid,
        h(22),
        Speaker::Helper,
        &format!("**#427** {} is being built.", title(427)),
        LineData::default(),
    )?;
    line(
        &c.cid,
        h(22),
        Speaker::Person,
        "Will #427 be ready this week?",
        LineData::default(),
    )?;
    line(
        &c.cid,
        h(22),
        Speaker::Helper,
        SEEDED_427,
        LineData::default(),
    )?;
    stores.watch(LOGIN, FACTORY, 427, &c.cid)?;
    stores.set_pinned(LOGIN, &c.cid, Some(now - 1))?;

    let c = chat(
        "sb9x4tk3q",
        ChatKind::Wizard,
        None,
        Some("Search box for tickets".to_owned()),
    )?;
    let at = h(2);
    line(
        &c.cid,
        at,
        Speaker::Person,
        "Start a new ticket",
        LineData::default(),
    )?;
    line(&c.cid, at, Speaker::Helper, ask_kind, LineData::default())?;
    line(&c.cid, at, Speaker::Person, idea, LineData::default())?;
    line(
        &c.cid,
        at,
        Speaker::Person,
        "A search box in the top bar that finds tickets by words in them",
        LineData::default(),
    )?;
    let items = vec![
        Choice::new(0, "Yes, add it to #430", Action::Reply),
        Choice::new(1, "No, something new", Action::Reply),
    ];
    line(
        &c.cid,
        at,
        Speaker::Helper,
        "This looks related to **Search across tickets and chats** (#430). Add it there?",
        asked(items, None),
    )?;

    for (n, hours) in [
        (416, 120),
        (419, 96),
        (435, 70),
        (440, 50),
        (418, 26),
        (424, 20),
        (431, 3),
        (427, 1),
    ] {
        p.opened(FACTORY, n, h(hours))?;
    }
    let standup = Command {
        name: "standup".to_owned(),
        text: "Summarise what finished, what started and what is stuck since yesterday.".to_owned(),
        by: Some(LOGIN.to_owned()),
        cid: None,
        shared: false,
        builtin: false,
    };
    p.save_command(FACTORY, &standup, now)?;
    stores.share_command(
        FACTORY,
        "check",
        "bobby",
        Some("Check what merged since the last release for anything that could break, and summarise it."),
        now,
    )?;
    stores.share_command(
        FACTORY,
        "risks",
        "sam",
        Some("List the open tickets most likely to slip from the next release, and why."),
        now,
    )?;
    // Another person's own chat about #431, which alice's debug output
    // never shows (D17, AGENTS rule 3).
    if let Some(e) = stores.clear(OTHER)?.after {
        return Err(e.into());
    }
    let c = stores
        .make_chat(
            OTHER,
            FACTORY,
            OTHER_CHAT,
            ChatKind::Ticket,
            Some(431),
            Some(title(431)),
            now,
        )?
        .ok_or_else(|| format!("the chat id {OTHER_CHAT} cannot be used"))?;
    stores.person(OTHER)?.append(
        &c.cid,
        h(5),
        Speaker::Person,
        OTHER_SAID,
        LineData::default(),
    )?;
    Ok(())
}

/// The other person of the fixture, their chat about #431, and their words
/// in it.
const OTHER: &str = "bobby";
pub const OTHER_CHAT: &str = "bq7k4m9x2";
pub const OTHER_SAID: &str = "Bobby's own question about the check that paused #431";

/// The fixture's own config, as `config.json` would name it: the world's
/// one factory, served at `at`, bound to `bound` (any free local port when
/// none), on the fixture's own model.
pub fn site(at: &str, bound: Option<std::net::SocketAddr>) -> crate::config::Config {
    use crate::config;
    config::Config {
        obeya: config::Obeya {
            listen: bound.unwrap_or_else(|| std::net::SocketAddr::from(([127, 0, 0, 1], 0))),
            url: format!("http://{at}"),
            model: "fixture".to_owned(),
            pool: "fixture".to_owned(),
            limits: config::Limits::default(),
            attachments: true,
            memory: config::MemoryKind::Local,
            // The fixture's own setting is its world's: off until a reset
            // turns it on (`POST /fixture/reset {"experimental": "on"}`).
            experimental: false,
        },
        gateway_url: "http://gateway.example.org".to_owned(),
        workshop: config::WorkshopReach {
            url: "http://industry.example.org".to_owned(),
            landing: "http://industry.example.org".to_owned(),
        },
        industry_version: "0.36.1".to_owned(),
        factories: [(FACTORY.to_owned(), config::Factory { dashboard: None })]
            .into_iter()
            .collect(),
    }
}

/// The fixture's memory: the local one, whose search by words fails while
/// the world says the person's chats cannot be searched, so the page's
/// unreadable search can be seen.
pub struct FixtureMemory {
    pub inner: obeya_adapters::memory::LocalMemory,
    pub world: Arc<World>,
}

impl Memory for FixtureMemory {
    fn add(
        &self,
        login: &str,
        doc: &obeya_port::memory::Doc,
    ) -> Result<(), obeya_port::memory::Fail> {
        self.inner.add(login, doc)
    }
    fn search_words(
        &self,
        login: &str,
        words: &str,
        limit: usize,
    ) -> Result<Vec<obeya_port::memory::Hit>, obeya_port::memory::Fail> {
        if self.world.search_down.load(Ordering::Relaxed) {
            return Err(obeya_port::memory::Fail::Unreadable);
        }
        self.inner.search_words(login, words, limit)
    }
    fn search_meaning(
        &self,
        login: &str,
        words: &str,
        limit: usize,
    ) -> Result<Vec<obeya_port::memory::Hit>, obeya_port::memory::Fail> {
        self.inner.search_meaning(login, words, limit)
    }
    fn remove(
        &self,
        login: &str,
        factory: &str,
        cid: &str,
    ) -> Result<(), obeya_port::memory::Fail> {
        self.inner.remove(login, factory, cid)
    }
    fn clear(&self, login: &str) -> Result<(), obeya_port::memory::Fail> {
        self.inner.clear(login)
    }
}
