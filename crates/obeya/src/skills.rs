//! The helper's skills, and the buttons a state allows (DH1, spec
//! `docs/specs/2026-11-22-helper-assistant.md`, sections 3 and 4). Pure
//! (AGENTS rule 5): no network, clock or files. The skills' files are
//! compiled in, and the caller reads the ticket and hands over its facts.
//! Tests are in `tests/it/skills.rs`.
//!
//! A skill is picked by the ticket's state, never by the model. A skill
//! narrows what may be offered and never widens it.

use std::collections::{BTreeMap, BTreeSet};

use crate::answers::View;

// ----------------------------------------------------------------- facts

/// What a fact holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    YesNo,
    /// One word of a fixed list.
    Words(&'static [&'static str]),
    Count,
}

/// A fact about a ticket that a skill's `when` may name. The list is
/// fixed: a `when` that names anything else does not parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fact {
    State,
    Kind,
    StopKind,
    StopFault,
    StopLimit,
    StopReason,
    StopRepeat,
    StopOthers,
    PullOpen,
    PullClean,
    PullReviewed,
    PullAsked,
    PullByPerson,
    Preview,
    WorkHostOnly,
    LineCanStart,
    EpicFrozen,
    Hold,
    HoldWaitsOn,
    HoldWaitsClosed,
    /// Yes also when the ticket never stopped.
    TextChangedSinceStop,
    ApprovalOlderThanText,
    QuestionKind,
    QuestionForMe,
    PressRefused,
    PressPending,
    AsksForbidden,
    /// The start card that opened the chat.
    Opener,
    DraftKind,
    DraftMatches,
    DraftLarge,
}

/// A ticket's state, as industry names it (`decide::stage` reads the same
/// words).
pub const STATES: &[&str] = &[
    "not_ready",
    "queued",
    "waits",
    "blocked",
    "held",
    "planning",
    "running",
    "refreshing",
    "in_review",
    "needs_person",
    "question",
    "done",
];

/// The kinds of stop (the notes, finding 11).
pub const STOP_KINDS: &[&str] = &[
    "checks",
    "no-cause",
    "review",
    "time",
    "ticket-code",
    "base-red",
    "planner-drift",
    "awaits-merge",
    "refused-start",
];

impl Fact {
    pub const ALL: [Fact; 31] = [
        Fact::State,
        Fact::Kind,
        Fact::StopKind,
        Fact::StopFault,
        Fact::StopLimit,
        Fact::StopReason,
        Fact::StopRepeat,
        Fact::StopOthers,
        Fact::PullOpen,
        Fact::PullClean,
        Fact::PullReviewed,
        Fact::PullAsked,
        Fact::PullByPerson,
        Fact::Preview,
        Fact::WorkHostOnly,
        Fact::LineCanStart,
        Fact::EpicFrozen,
        Fact::Hold,
        Fact::HoldWaitsOn,
        Fact::HoldWaitsClosed,
        Fact::TextChangedSinceStop,
        Fact::ApprovalOlderThanText,
        Fact::QuestionKind,
        Fact::QuestionForMe,
        Fact::PressRefused,
        Fact::PressPending,
        Fact::AsksForbidden,
        Fact::Opener,
        Fact::DraftKind,
        Fact::DraftMatches,
        Fact::DraftLarge,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Fact::State => "state",
            Fact::Kind => "kind",
            Fact::StopKind => "stop.kind",
            Fact::StopFault => "stop.fault",
            Fact::StopLimit => "stop.limit",
            Fact::StopReason => "stop.reason",
            Fact::StopRepeat => "stop.repeat",
            Fact::StopOthers => "stop.others",
            Fact::PullOpen => "pull.open",
            Fact::PullClean => "pull.clean",
            Fact::PullReviewed => "pull.reviewed",
            Fact::PullAsked => "pull.asked",
            Fact::PullByPerson => "pull.by_person",
            Fact::Preview => "preview",
            Fact::WorkHostOnly => "work.host_only",
            Fact::LineCanStart => "line.can_start",
            Fact::EpicFrozen => "epic.frozen",
            Fact::Hold => "hold",
            Fact::HoldWaitsOn => "hold.waits_on",
            Fact::HoldWaitsClosed => "hold.waits_closed",
            Fact::TextChangedSinceStop => "text.changed_since_stop",
            Fact::ApprovalOlderThanText => "approval.older_than_text",
            Fact::QuestionKind => "question.kind",
            Fact::QuestionForMe => "question.for_me",
            Fact::PressRefused => "press.refused",
            Fact::PressPending => "press.pending",
            Fact::AsksForbidden => "asks_forbidden",
            Fact::Opener => "opener",
            Fact::DraftKind => "draft.kind",
            Fact::DraftMatches => "draft.matches",
            Fact::DraftLarge => "draft.large",
        }
    }

    pub fn of(name: &str) -> Option<Fact> {
        Fact::ALL.into_iter().find(|f| f.name() == name)
    }

    pub fn shape(self) -> Shape {
        match self {
            Fact::State => Shape::Words(STATES),
            Fact::Kind => Shape::Words(&["ticket", "epic", "finding"]),
            Fact::StopKind => Shape::Words(STOP_KINDS),
            Fact::StopFault => {
                Shape::Words(&["host", "shared-test", "outside-files", "change", "unknown"])
            }
            Fact::StopLimit => Shape::Words(&["builder", "reviewer"]),
            Fact::StopReason => {
                Shape::Words(&["done", "vague", "large", "premise", "contradicted"])
            }
            Fact::QuestionKind => Shape::Words(&["open-points", "failed-turn", "duplicate"]),
            Fact::Opener => Shape::Words(&["needs-me"]),
            Fact::DraftKind => Shape::Words(&["idea", "problem"]),
            Fact::StopRepeat | Fact::StopOthers => Shape::Count,
            _ => Shape::YesNo,
        }
    }
}

/// A fact's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Val {
    Yes,
    No,
    Word(&'static str),
    Count(u32),
}

impl Val {
    /// `text` as a value of `fact`, or None when the fact cannot hold it.
    fn read(fact: Fact, text: &str) -> Option<Val> {
        match fact.shape() {
            Shape::YesNo => match text {
                "yes" => Some(Val::Yes),
                "no" => Some(Val::No),
                _ => None,
            },
            Shape::Words(list) => list.iter().find(|w| **w == text).map(|w| Val::Word(w)),
            Shape::Count => text.parse().ok().map(Val::Count),
        }
    }
}

/// The facts of one ticket, as read at the turn's start. A fact that is
/// not here is unknown, and a `when` that names it does not hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts(BTreeMap<Fact, Val>);

impl Facts {
    /// Facts from pairs of name and value, as a `when` writes them:
    /// `("stop.kind", "review")`, `("pull.open", "yes")`,
    /// `("stop.repeat", "2")`. Err names the pair that is not a fact or
    /// holds what its fact cannot.
    pub fn of(pairs: &[(&str, &str)]) -> Result<Facts, String> {
        let mut facts = Facts::default();
        for (name, value) in pairs {
            let fact = Fact::of(name).ok_or_else(|| format!("no fact is named {name}"))?;
            let val = Val::read(fact, value).ok_or_else(|| format!("{name} cannot be {value}"))?;
            facts.0.insert(fact, val);
        }
        Ok(facts)
    }

    /// The facts Obeya can tell from a ticket's view as industry sends it
    /// today: its state, whether it is an epic, whether it is held and
    /// whether a press waits for the factory. The stop's and the line's
    /// facts are industry's to send (tehas-industry#1573); until then
    /// they are unknown, and the skills that name them do not load. A
    /// state Obeya does not know is unknown too, never guessed.
    pub fn of_view(view: &View, is_epic: bool) -> Facts {
        let mut facts = Facts::default();
        if let Some(state) = Val::read(Fact::State, &view.state.kind) {
            facts.0.insert(Fact::State, state);
            let held = if crate::decide::state::is_held(&view.state.kind) {
                Val::Yes
            } else {
                Val::No
            };
            facts.0.insert(Fact::Hold, held);
        }
        if is_epic {
            facts.0.insert(Fact::Kind, Val::Word("epic"));
        }
        if view.pending.is_some() {
            facts.0.insert(Fact::PressPending, Val::Yes);
        }
        facts
    }

    pub fn get(&self, fact: Fact) -> Option<Val> {
        self.0.get(&fact).copied()
    }

    fn is(&self, fact: Fact, val: Val) -> bool {
        self.get(fact) == Some(val)
    }

    fn at_least(&self, fact: Fact, n: u32) -> bool {
        matches!(self.get(fact), Some(Val::Count(c)) if c >= n)
    }
}

// ------------------------------------------------------------ acts, opens

/// An act: a press that changes the ticket. Its label is fixed here and
/// never comes from the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Act {
    Start,
    Hold,
    Release,
    Top,
    Retry,
    Plan,
    Refine,
    Move,
    Answer,
    Reply,
    AskAgain,
    TakeProposals,
    Add,
    Change,
}

impl Act {
    pub const ALL: [Act; 14] = [
        Act::Start,
        Act::Hold,
        Act::Release,
        Act::Top,
        Act::Retry,
        Act::Plan,
        Act::Refine,
        Act::Move,
        Act::Answer,
        Act::Reply,
        Act::AskAgain,
        Act::TakeProposals,
        Act::Add,
        Act::Change,
    ];

    /// Obeya's name for it, as a skill and a count row write it.
    pub fn word(self) -> &'static str {
        match self {
            Act::Start => "start",
            Act::Hold => "hold",
            Act::Release => "release",
            Act::Top => "top",
            Act::Retry => "retry",
            Act::Plan => "plan",
            Act::Refine => "refine",
            Act::Move => "move",
            Act::Answer => "answer",
            Act::Reply => "reply",
            Act::AskAgain => "ask-again",
            Act::TakeProposals => "take-proposals",
            Act::Add => "add",
            Act::Change => "change",
        }
    }

    pub fn of(word: &str) -> Option<Act> {
        Act::ALL.into_iter().find(|a| a.word() == word)
    }

    /// The button's words. None for the two whose label is not fixed: a
    /// move names its release, and an answer shows the question's option
    /// as the factory gave it.
    pub fn label(self) -> Option<&'static str> {
        Some(match self {
            Act::Start => "Approve",
            Act::Hold => "Hold",
            Act::Release => "Lift the hold",
            Act::Top => "Move to the front",
            Act::Retry => "Try again",
            Act::Plan => "Ask for a blueprint",
            Act::Refine => "Refine",
            Act::Reply => "Send to the planner",
            Act::AskAgain => "Ask the planner again",
            Act::TakeProposals => "Take the planner's proposals",
            Act::Add => "Add to the ticket",
            Act::Change => "Change the ticket",
            Act::Move | Act::Answer => return None,
        })
    }
}

/// An open: a link that shows a view and changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Open {
    PullRequest,
    Preview,
    Close,
    Wizard,
    Ticket,
}

impl Open {
    pub const ALL: [Open; 5] = [
        Open::PullRequest,
        Open::Preview,
        Open::Close,
        Open::Wizard,
        Open::Ticket,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Open::PullRequest => "open-pull-request",
            Open::Preview => "open-preview",
            Open::Close => "open-close",
            Open::Wizard => "open-wizard",
            Open::Ticket => "open-ticket",
        }
    }

    pub fn of(word: &str) -> Option<Open> {
        Open::ALL.into_iter().find(|o| o.word() == word)
    }

    /// The link's words. None for another ticket, which is named by its
    /// number: "Open #418".
    pub fn label(self) -> Option<&'static str> {
        Some(match self {
            Open::PullRequest => "Open the pull request",
            Open::Preview => "Open the preview",
            Open::Close => "Close the ticket...",
            Open::Wizard => "Split it in the wizard",
            Open::Ticket => return None,
        })
    }
}

/// What a skill lets the helper offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum May {
    /// Whatever the state allows: the skill does not narrow.
    Any,
    /// These and no others. Empty: none acts.
    Only(BTreeSet<Act>, BTreeSet<Open>),
}

// ---------------------------------------------------------------- skills

/// The kind of chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Chat {
    Wizard,
    Ticket,
    Epic,
}

impl Chat {
    pub fn word(self) -> &'static str {
        match self {
            Chat::Wizard => "wizard",
            Chat::Ticket => "ticket",
            Chat::Epic => "epic",
        }
    }
}

/// One fact a `when` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Term {
    Is(Fact, Val),
    AtLeast(Fact, u32),
}

impl Term {
    fn parse(text: &str) -> Result<Term, String> {
        let fact = |name: &str| {
            Fact::of(name.trim()).ok_or_else(|| format!("no fact is named {}", name.trim()))
        };
        if let Some((name, n)) = text.split_once(">=") {
            let fact = fact(name)?;
            let n = n
                .trim()
                .parse()
                .ok()
                .filter(|_| fact.shape() == Shape::Count);
            return n
                .map(|n| Term::AtLeast(fact, n))
                .ok_or_else(|| format!("{} is not a count to compare", text.trim()));
        }
        let (name, value) = text.split_once('=').unwrap_or((text, "yes"));
        let fact = fact(name)?;
        Val::read(fact, value.trim())
            .map(|v| Term::Is(fact, v))
            .ok_or_else(|| format!("{} cannot be {}", fact.name(), value.trim()))
    }

    fn holds(self, facts: &Facts) -> bool {
        match self {
            Term::Is(f, v) => facts.is(f, v),
            Term::AtLeast(f, n) => facts.at_least(f, n),
        }
    }
}

/// A skill: Obeya's own instruction for one recurring situation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    /// Its number in the specification's table: a name, not an order.
    pub n: u32,
    pub id: String,
    /// Raised when the instruction changes, so the counts can tell the
    /// versions apart.
    pub version: u32,
    pub about: String,
    /// Whether it is for a ticket's chat (an epic's among them) or the
    /// wizard's.
    pub wizard: bool,
    /// Each line is one way in: every term of a line must hold.
    when: Vec<Vec<Term>>,
    pub may_offer: May,
    pub reads: Vec<String>,
    /// The instruction, at most [`INSTRUCTION_BYTES`].
    pub instruction: String,
}

/// The most an instruction holds.
pub const INSTRUCTION_BYTES: usize = 2048;

impl Skill {
    /// A skill from its file: a header between two `---` lines, of
    /// `name: value` lines (a line that starts with a space continues the
    /// one above), then the instruction. Err says what is wrong with it.
    pub fn parse(file: &str) -> Result<Skill, String> {
        let rest = file
            .strip_prefix("---\n")
            .ok_or("the file does not start with ---")?;
        let (head, body) = rest
            .split_once("\n---\n")
            .ok_or("the header does not end with ---")?;
        let mut fields: Vec<(String, String)> = Vec::new();
        for line in head.lines() {
            if line.starts_with(' ') {
                let last = fields.last_mut().ok_or("a header starts with a space")?;
                last.1.push(' ');
                last.1.push_str(line.trim());
            } else {
                let (name, value) = line
                    .split_once(':')
                    .ok_or_else(|| format!("not a header line: {line}"))?;
                fields.push((name.trim().to_owned(), value.trim().to_owned()));
            }
        }
        const KNOWN: [&str; 8] = [
            "id",
            "n",
            "version",
            "about",
            "chat",
            "when",
            "may_offer",
            "reads",
        ];
        if let Some((name, _)) = fields.iter().find(|(n, _)| !KNOWN.contains(&n.as_str())) {
            return Err(format!("no header is named {name}"));
        }
        let all = |name: &str| {
            fields
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, v)| v.as_str())
                .collect::<Vec<&str>>()
        };
        let one = |name: &str| match all(name)[..] {
            [v] if !v.is_empty() => Ok(v),
            _ => Err(format!("the header needs one {name}")),
        };
        let number = |name: &str| {
            one(name)?
                .parse::<u32>()
                .map_err(|_| format!("{name} is not a number"))
        };
        let wizard = match one("chat")? {
            "ticket" => false,
            "wizard" => true,
            other => return Err(format!("no chat is named {other}")),
        };
        let when = all("when")
            .into_iter()
            .map(|line| line.split(',').map(Term::parse).collect())
            .collect::<Result<Vec<Vec<Term>>, String>>()?;
        if when.is_empty() {
            return Err("the header needs a when".into());
        }
        let may_offer = match one("may_offer")? {
            "any" => May::Any,
            "none" => May::Only(BTreeSet::new(), BTreeSet::new()),
            list => {
                let (mut acts, mut opens) = (BTreeSet::new(), BTreeSet::new());
                for word in list.split(',').map(str::trim) {
                    match (Act::of(word), Open::of(word)) {
                        (Some(a), _) => acts.insert(a),
                        (_, Some(o)) => opens.insert(o),
                        _ => return Err(format!("no act or open is named {word}")),
                    };
                }
                May::Only(acts, opens)
            }
        };
        let instruction = body.trim().to_owned();
        if instruction.is_empty() || instruction.len() > INSTRUCTION_BYTES {
            return Err(format!(
                "the instruction is {} bytes, not 1 to {INSTRUCTION_BYTES}",
                instruction.len()
            ));
        }
        let id = one("id")?;
        if !id.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
            return Err(format!("{id} is not lowercase letters and hyphens"));
        }
        Ok(Skill {
            n: number("n")?,
            id: id.to_owned(),
            version: number("version")?,
            about: one("about")?.to_owned(),
            wizard,
            when,
            may_offer,
            reads: one("reads")?
                .split(',')
                .map(|r| r.trim().to_owned())
                .collect(),
            instruction,
        })
    }

    /// Whether it applies: its kind of chat, and one of its `when` lines
    /// with every fact known and as asked.
    pub fn applies(&self, chat: Chat, facts: &Facts) -> bool {
        self.wizard == (chat == Chat::Wizard)
            && self
                .when
                .iter()
                .any(|line| line.iter().all(|t| t.holds(facts)))
    }
}

/// The one order when several skills apply, by number: the first that
/// applies loads, and the next one down that applies loads as the second.
/// A situation that makes a press useless comes before the kind of stop,
/// and the kind of stop before the go-ahead. The wizard's four come last;
/// they never meet a ticket's, since a skill is for one kind of chat.
pub const ORDER: [u32; 31] = [
    16, 30, 26, 24, 25, 7, 6, 2, 23, 22, 3, 1, 4, 5, 31, 27, 28, 29, 11, 8, 9, 10, 12, 32, 13, 14,
    15, 20, 17, 18, 19,
];

/// The most skills one turn loads.
pub const AT_MOST: usize = 2;

const FILES: [&str; 31] = [
    include_str!("../skills/work-going-on.md"),
    include_str!("../skills/someone-elses-ticket.md"),
    include_str!("../skills/work-only-on-host.md"),
    include_str!("../skills/person-already-on-it.md"),
    include_str!("../skills/nothing-starts-now.md"),
    include_str!("../skills/stopped-again.md"),
    include_str!("../skills/stopped-not-its-fault.md"),
    include_str!("../skills/stopped-pull-request-open.md"),
    include_str!("../skills/finished-never-reviewed.md"),
    include_str!("../skills/finished-change-conflicts.md"),
    include_str!("../skills/stopped-waiting-for-merge.md"),
    include_str!("../skills/stopped-checks-failed.md"),
    include_str!("../skills/stopped-out-of-time.md"),
    include_str!("../skills/stopped-ticket-and-code.md"),
    include_str!("../skills/stopped-no-cause.md"),
    include_str!("../skills/not-for-a-run.md"),
    include_str!("../skills/text-unchanged-since-stop.md"),
    include_str!("../skills/approved-then-edited.md"),
    include_str!("../skills/press-did-nothing.md"),
    include_str!("../skills/planner-open-points.md"),
    include_str!("../skills/planning-turn-failed.md"),
    include_str!("../skills/planner-says-duplicate.md"),
    include_str!("../skills/waits-for-another-ticket.md"),
    include_str!("../skills/on-hold.md"),
    include_str!("../skills/ready-for-go-ahead.md"),
    include_str!("../skills/finding-to-sort.md"),
    include_str!("../skills/epic-stands.md"),
    include_str!("../skills/what-needs-me.md"),
    include_str!("../skills/wizard-already-there.md"),
    include_str!("../skills/wizard-problem-report.md"),
    include_str!("../skills/wizard-one-or-epic.md"),
];

/// Every skill, in [`ORDER`]. Err when a file does not parse, two share a
/// number or an id, or the files and the order do not name the same
/// skills: Obeya then does not start (rule 4).
pub fn catalog() -> Result<Vec<Skill>, String> {
    let mut skills = Vec::new();
    for file in FILES {
        let skill = Skill::parse(file).map_err(|e| {
            let name = file.lines().nth(1).unwrap_or_default();
            format!("skill ({name}): {e}")
        })?;
        skills.push(skill);
    }
    let place = |s: &Skill| ORDER.iter().position(|n| *n == s.n);
    if let Some(s) = skills.iter().find(|s| place(s).is_none()) {
        return Err(format!(
            "skill {} ({}) has no place in the order",
            s.n, s.id
        ));
    }
    skills.sort_by_key(place);
    let numbers: BTreeSet<u32> = skills.iter().map(|s| s.n).collect();
    let ids: BTreeSet<&str> = skills.iter().map(|s| s.id.as_str()).collect();
    if numbers.len() != ORDER.len() || ids.len() != ORDER.len() {
        return Err("the skills and the order do not name the same skills".into());
    }
    Ok(skills)
}

/// The skills a turn loads: at most [`AT_MOST`] of `catalog`, in its
/// order, that apply to this kind of chat and these facts.
pub fn skills_for<'a>(chat: Chat, facts: &Facts, catalog: &'a [Skill]) -> Vec<&'a Skill> {
    catalog
        .iter()
        .filter(|s| s.applies(chat, facts))
        .take(AT_MOST)
        .collect()
}

// ---------------------------------------------------------------- offers

/// Why Try again is not offered though industry allows it. The Actions
/// row draws it as off with these words, so the chat and the row agree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RetryOff {
    PullOpen,
    HostOnly,
    BaseRed,
    LineStopped,
    SameStopAgain,
    TextUnchanged,
}

impl RetryOff {
    pub fn word(self) -> &'static str {
        match self {
            RetryOff::PullOpen => "pull-open",
            RetryOff::HostOnly => "host-only",
            RetryOff::BaseRed => "base-red",
            RetryOff::LineStopped => "line-stopped",
            RetryOff::SameStopAgain => "same-stop-again",
            RetryOff::TextUnchanged => "text-unchanged",
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            RetryOff::PullOpen => {
                "A pull request is open. Trying again would discard the work in it."
            }
            RetryOff::HostOnly => {
                "The finished work is kept only on the host. Trying again would overwrite it."
            }
            RetryOff::BaseRed => "The base is red. A new try fails the same way until it is green.",
            RetryOff::LineStopped => "Nothing can start on the line now.",
            RetryOff::SameStopAgain => {
                "It stopped the same way twice in a row. Another try is unlikely to differ."
            }
            RetryOff::TextUnchanged => {
                "The ticket's text has not changed since the stop, and the same text is refused."
            }
        }
    }
}

/// Why Try again would destroy work or cannot help, if it would. Work
/// that would be lost comes first. A fact that is unknown takes nothing
/// out: industry's own answer then stands.
pub fn retry_off(facts: &Facts) -> Option<RetryOff> {
    let yes = |f| facts.is(f, Val::Yes);
    if yes(Fact::PullOpen) {
        Some(RetryOff::PullOpen)
    } else if yes(Fact::WorkHostOnly) {
        Some(RetryOff::HostOnly)
    } else if facts.is(Fact::StopKind, Val::Word("base-red")) {
        Some(RetryOff::BaseRed)
    } else if facts.is(Fact::LineCanStart, Val::No) {
        Some(RetryOff::LineStopped)
    } else if facts.at_least(Fact::StopRepeat, 2) {
        Some(RetryOff::SameStopAgain)
    } else if facts.is(Fact::StopKind, Val::Word("ticket-code"))
        && facts.is(Fact::TextChangedSinceStop, Val::No)
    {
        Some(RetryOff::TextUnchanged)
    } else {
        None
    }
}

/// What the helper may offer in one turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offers {
    pub acts: BTreeSet<Act>,
    pub opens: BTreeSet<Open>,
    /// Set when industry allows Try again and the facts take it out.
    pub retry_off: Option<RetryOff>,
}

impl Offers {
    pub fn allows(&self, act: Act) -> bool {
        self.acts.contains(&act)
    }

    pub fn opens(&self, open: Open) -> bool {
        self.opens.contains(&open)
    }
}

/// The acts and opens a ticket's state permits, in three steps:
///
/// 1. `enabled`: the presses industry sends as enabled, by Obeya's names,
///    with those Obeya allows by its own rules today (a point, a change, a
///    move). The caller maps them; Obeya keeps no table of state by act.
/// 2. less Try again where [`retry_off`] takes it out. No skill can put it
///    back.
/// 3. less everything outside the loaded skills' `may_offer`, taken
///    together. With no skill loaded this step is skipped.
///
/// `may_close` is industry's answer for the close dialog. An open is
/// offered when its target exists.
pub fn offers(
    enabled: &BTreeSet<Act>,
    may_close: bool,
    facts: &Facts,
    loaded: &[&Skill],
) -> Offers {
    let mut acts = enabled.clone();
    let retry_off = retry_off(facts).filter(|_| acts.remove(&Act::Retry));

    let yes = |f| facts.is(f, Val::Yes);
    let mut opens = BTreeSet::from([Open::Wizard, Open::Ticket]);
    if yes(Fact::PullOpen) {
        opens.insert(Open::PullRequest);
    }
    if yes(Fact::Preview) {
        opens.insert(Open::Preview);
    }
    if may_close {
        opens.insert(Open::Close);
    }

    let narrows = loaded.iter().all(|s| s.may_offer != May::Any);
    if !loaded.is_empty() && narrows {
        let (mut may_acts, mut may_opens) = (BTreeSet::<Act>::new(), BTreeSet::<Open>::new());
        for skill in loaded {
            if let May::Only(a, o) = &skill.may_offer {
                may_acts.extend(a);
                may_opens.extend(o);
            }
        }
        acts.retain(|a| may_acts.contains(a));
        opens.retain(|o| may_opens.contains(o));
    }
    Offers {
        acts,
        opens,
        retry_off,
    }
}
