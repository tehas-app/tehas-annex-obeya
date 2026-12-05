use std::time::Duration;

use super::sent::{Plugins, STAGES, StateOf};
use obeya_core::answers::Hint;
use obeya_core::decide;
use obeya_core::decide::state::Kind;

/// The text of the sample chat's line of a kind Obeya does not know, as
/// the prototype draws it (D31).
pub(super) const CARD: &str = "Open tickets by stage: 3 in line, 2 being built, 2 in review.";

/// The ticket the millwright asks about, and what it did there before. No
/// scenario of the prototype's looks at it; the ask guard (A15) and the
/// millwright's actions (A16) are shown on it.
pub(super) const ASKED: u64 = 435;

pub(super) const ASK_QUESTION: &str =
    "The review found the scroll place is lost on a slow phone. Merge as it is, or wait for a fix?";

pub(super) const ASK_OPTIONS: [&str; 2] = ["Merge as it is", "Wait for a fix"];

pub(super) const ASK_ACT: &str = "The millwright asked the factory to try again.";

/// How long the sample's finished tickets took, planning and production, in
/// seconds: the prototype's `PAST`, which its estimate goes by (D6).
pub(super) const TOOK: [(u64, i64, i64); 6] = [
    (409, 1800, 6000),
    (410, 2100, 7800),
    (411, 2460, 8760),
    (416, 2400, 10200),
    (422, 3000, 13800),
    (423, 3600, 15600),
];

/// The seeded answer about #427: where it stands and the estimate, with no
/// hopeful date (D6).
pub(super) const SEEDED_427: &str = "#427 is being built: writing the code, at step 6 of 11. It cannot be paused or pulled from the production line until the work is done. Going by the last 6 finished tickets, it takes at least 5 hours more. It may take longer.";

/// What industry's sync pass sends when it ends, as its `Change::Queue`
/// does: read the queue, the tickets and the releases again, and no
/// ticket's own hint. A ticket's state changes only there, and every state
/// is in the releases basis.
pub(super) const SYNC_PASS: [Hint; 3] = [Hint::Queue, Hint::Tickets, Hint::Releases];

/// The state words a sample speaks, each spelled once here (R1, #457): the
/// tables below, `kind_of`, `busy` and `refused_why`, the board reads in
/// `state.rs`, the model's answers in `model.rs` and the seed and the
/// presses in `world.rs` all name these, and none of them holds a spelling
/// of its own. The three words a stage already says, `plan`, `review` and
/// `ship`, are named from the stage table in `sent.rs`, the words the
/// fixture sends, so a sample's state and the stage a board shows cannot
/// drift apart. The other five words belong to the sample alone. The names
/// keep the STATE prefix to say what kind of word they are: `plan` is also
/// a press word, and the press words live with their own owner in the
/// port's asks module.
pub(super) const STATE_QUEUE: &str = "queue";
pub(super) const STATE_BUILD: &str = "build";
pub(super) const STATE_APPROVE: &str = "approve";
pub(super) const STATE_ASK: &str = "ask";
pub(super) const STATE_STOP: &str = "stop";
pub(super) const STATE_PLAN: &str = STAGES[2].0;
pub(super) const STATE_REVIEW: &str = STAGES[4].0;
pub(super) const STATE_SHIP: &str = STAGES[5].0;

/// The prototype's sample news: when, which ticket, its state then.
pub(super) const NEWS: [(u64, u64, &str); 5] = [
    (8000, 427, STATE_REVIEW),
    (16000, 429, STATE_BUILD),
    (26000, 424, STATE_SHIP),
    (36000, 440, STATE_REVIEW),
    (48000, 427, STATE_SHIP),
];

pub(super) const TICKETS: [(u64, &str, &str); 32] = [
    (406, "Copy keeps the line breaks", STATE_SHIP),
    (407, "Newer browser for the checks", STATE_SHIP),
    (409, "Wizard reads the repository's labels", STATE_SHIP),
    (410, "Scope question in the first step", STATE_SHIP),
    (411, "Draft shows what is out of scope", STATE_SHIP),
    (427, "Wizard keeps answers across a reload", STATE_BUILD),
    (428, "Copy for the scope step", STATE_QUEUE),
    (429, "Wizard test for a private repository", STATE_PLAN),
    (416, "Count requests per window", STATE_SHIP),
    (418, "Decide what a limit counts", STATE_ASK),
    (419, "429 answer with Retry-After", STATE_QUEUE),
    (420, "Limit shown on the ticket page", STATE_QUEUE),
    (422, "Tokens for the dark set", STATE_SHIP),
    (423, "Mode button remembers the choice", STATE_SHIP),
    (424, "Charts read in dark", STATE_REVIEW),
    (431, "Index ticket titles and bodies", STATE_STOP),
    (432, "Search box in the top bar", STATE_QUEUE),
    (437, "Collect the week's merged work", STATE_QUEUE),
    (440, "Footer overlaps the chat on phones", STATE_BUILD),
    (425, "Remove the old wizard route", STATE_APPROVE),
    (435, "Theme switch keeps scroll place", STATE_REVIEW),
    (443, "Ticket page shows who asked", STATE_QUEUE),
    (444, "Friendlier empty states", STATE_QUEUE),
    (445, "Release notes from merged work", STATE_QUEUE),
    (446, "Keyboard shortcuts in the chat", STATE_QUEUE),
    (450, "Export tickets to a spreadsheet", STATE_QUEUE),
    (451, "Weekly summary in the chat", STATE_QUEUE),
    (452, "Notify when a ticket is finished", STATE_QUEUE),
    (453, "Sign in with an email link", STATE_QUEUE),
    (455, "Undo for a sent message", STATE_QUEUE),
    (456, "Show who else is viewing a ticket", STATE_QUEUE),
    (457, "Faster first load of the console", STATE_QUEUE),
];

pub(super) const EPICS: [(usize, u64, &str, &[u64]); 9] = [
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

pub(super) const URGENT: [u64; 3] = [440, 435, 455];

/// The tickets whose pull request has a preview up, and its address: the
/// prototype's `PREVIEWS` (A22). The other ticket the news makes ready to
/// merge, #427, has none.
pub(super) const PREVIEWS: [(u64, &str); 3] = [
    (424, "https://uat-454.acme.tehas/"),
    (435, "https://uat-465.acme.tehas/"),
    (440, "https://uat-470.acme.tehas/"),
];

/// Tickets the fixture's person filed.
pub(super) const ALICES: [u64; 7] = [418, 431, 425, 427, 412, 421, 436];

/// The phase the sample plugin adds to a ticket's flow (D28, D32), as the
/// prototype names its state, and the ticket in it. Industry sends it as the
/// kind `phase` with its label.
pub(super) const PHASE: &str = "audit-review";

const PHASE_LABEL: &str = "tehas:p-audit-review";

/// The commit of the sample plugin that answers #418's question (D34).
pub(super) const PLUGIN_COMMIT: &str = "5a3c1e0d9b8f7a6e5d4c3b2a1f0e9d8c7b6a5f4e";

pub(super) const PHASED: u64 = 457;

/// Industry's state kind for a prototype state.
pub(super) fn kind_of(state: &str) -> Kind {
    match state {
        PHASE => Kind::Phase,
        STATE_PLAN => Kind::Planning,
        STATE_BUILD => Kind::Running,
        STATE_REVIEW => Kind::InReview,
        STATE_STOP => Kind::NeedsPerson,
        STATE_SHIP => Kind::Done,
        STATE_ASK => Kind::Question,
        STATE_APPROVE => Kind::NotReady,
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
pub(super) const AGREED: &str = "Agreed in the chat";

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

pub(super) fn says(kind: &str) -> &'static str {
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

/// Industry's `state` for `kind`, written by its word.
pub(super) fn state_of(kind: &Kind) -> StateOf {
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
pub(super) fn busy(state: &str) -> bool {
    matches!(state, STATE_PLAN | STATE_BUILD | PHASE)
}

/// Why industry's `/change` refuses a ticket by its own state, in its
/// words (its wizard's `change`).
pub(super) const OWN_RUNS: &str =
    "a cycle, a blueprint turn or a refresh runs on it. Change it when that stops.";

/// Why ticket `n`'s own text is not changed while it is planned or built,
/// in industry's words.
pub(super) fn being_built(n: u64) -> String {
    format!("#{n} is being blueprinted or built. Its text can change once that ends.")
}

/// Obeya's kind for a prototype state, as it reads industry's.
pub(super) fn obeya_kind(state: &str) -> String {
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
pub(super) struct Item {
    pub(super) title: String,
    pub(super) state: String,
    pub(super) epic: bool,
    pub(super) parts: Vec<u64>,
    pub(super) parent: Option<u64>,
}

/// Why industry's queue refuses a plan or a refine on a ticket in prototype
/// state `now`, in its words.
pub(super) fn refused_why(now: &str) -> &'static str {
    match now {
        STATE_ASK => "A question waits for an answer first.",
        STATE_STOP => "It stopped. Try it again first.",
        STATE_REVIEW => "Its pull request waits for a merge.",
        _ => "This ticket is done.",
    }
}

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
pub(super) const STALE_REPLY: &str = "Show nothing for the factory.";

/// How long ago the stale sample's reply was sent (ms).
pub(super) const STALE_AGO: i64 = 40 * 60_000;

/// How long the sample factory takes to start a turn on a reply.
pub(super) const REPLY_TAKEN: Duration = Duration::from_millis(8000);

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
pub(super) const ANSWER_SENT: &str =
    "Your answer is sent to the factory. It acts on it at its next look.";

/// Industry's no to an answer no question waits for.
pub(super) const NOTHING_WAITS: &str =
    "No question waits on this ticket for that answer, or it does not offer that choice.";

/// The blueprint sample's question as industry gives it: each answer's
/// label and the word it sends (D26).
pub(super) const BP_ANSWERS: [(&str, &str); 2] = [
    (decide::blueprint::UPDATE_ISSUE, "update"),
    (decide::blueprint::END_SESSION, "end"),
];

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
