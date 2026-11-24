//! What Obeya asks industry to do, as types. The adapter writes them as
//! industry's bodies; nothing here knows a field name.

use serde::Serialize;
use serde_json::Value;

/// A value Obeya passes on as it came, unread, because it does not check
/// it today. Each use is an owner's call (`docs/architecture.md`, "Found on
/// the way").
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct AsCame(Value);

impl AsCame {
    pub fn of(v: &Value) -> AsCame {
        AsCame(v.clone())
    }

    /// For the industry adapter and the fixture alone.
    pub(crate) fn as_json(&self) -> &Value {
        &self.0
    }
}

/// A release a person plans with: the latest release's minor, which takes
/// patches, the minor worked toward, or the backlog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Current,
    Next,
    Backlog,
}

impl Slot {
    pub fn word(self) -> &'static str {
        match self {
            Slot::Current => "current",
            Slot::Next => "next",
            Slot::Backlog => "backlog",
        }
    }

    pub fn of(word: &str) -> Option<Slot> {
        [Slot::Current, Slot::Next, Slot::Backlog]
            .into_iter()
            .find(|s| s.word() == word)
    }
}

/// The kind of release a press prepares or makes (D10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseKind {
    Minor,
    Patch,
}

impl ReleaseKind {
    pub fn word(self) -> &'static str {
        match self {
            ReleaseKind::Minor => "minor",
            ReleaseKind::Patch => "patch",
        }
    }

    pub fn of(word: &str) -> Option<ReleaseKind> {
        [ReleaseKind::Minor, ReleaseKind::Patch]
            .into_iter()
            .find(|k| k.word() == word)
    }
}

/// A press on a ticket: `decide::PRESS_KINDS`, one for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressKind {
    Start,
    Hold,
    Release,
    Top,
    Retry,
    Plan,
    Refine,
    Answer,
    Reply,
}

impl PressKind {
    pub const ALL: [PressKind; 9] = [
        PressKind::Start,
        PressKind::Hold,
        PressKind::Release,
        PressKind::Top,
        PressKind::Retry,
        PressKind::Plan,
        PressKind::Refine,
        PressKind::Answer,
        PressKind::Reply,
    ];

    pub fn word(self) -> &'static str {
        match self {
            PressKind::Start => "start",
            PressKind::Hold => "hold",
            PressKind::Release => "release",
            PressKind::Top => "top",
            PressKind::Retry => "retry",
            PressKind::Plan => "plan",
            PressKind::Refine => "refine",
            PressKind::Answer => "answer",
            PressKind::Reply => "reply",
        }
    }

    pub fn of(word: &str) -> Option<PressKind> {
        PressKind::ALL.into_iter().find(|k| k.word() == word)
    }
}

/// The word an answer to a ticket's question sends (D26): `option:<k>`
/// (from 1), `update` or `end`. It is only ever one the question lists
/// beside its label, never made from a label or a place in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Option(u32),
    Update,
    End,
}

impl Choice {
    pub fn word(self) -> String {
        match self {
            Choice::Option(k) => format!("option:{k}"),
            Choice::Update => "update".to_owned(),
            Choice::End => "end".to_owned(),
        }
    }

    /// The choice `word` names, written exactly as `word` writes it; none
    /// for any other word.
    pub fn of(word: &str) -> Option<Choice> {
        let c = match word {
            "update" => Choice::Update,
            "end" => Choice::End,
            w => Choice::Option(w.strip_prefix("option:")?.parse().ok()?),
        };
        (c != Choice::Option(0) && c.word() == word).then_some(c)
    }
}

/// An answer to a ticket's question, as the person signed in (D26).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerAsk {
    pub choice: Choice,
    /// The person's login.
    pub by: String,
}

/// How a ticket is closed (D15): `decide::CLOSE_REASONS`, one for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    Completed,
    NotPlanned,
    Duplicate,
}

impl CloseReason {
    pub const ALL: [CloseReason; 3] = [
        CloseReason::Completed,
        CloseReason::NotPlanned,
        CloseReason::Duplicate,
    ];

    pub fn word(self) -> &'static str {
        match self {
            CloseReason::Completed => "completed",
            CloseReason::NotPlanned => "not_planned",
            CloseReason::Duplicate => "duplicate",
        }
    }

    pub fn of(word: &str) -> Option<CloseReason> {
        CloseReason::ALL.into_iter().find(|r| r.word() == word)
    }
}

/// The releases' plan applied, on the board it was made on: the page's
/// basis as it came, null if none (owner's call 4).
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyAsk {
    pub basis: AsCame,
}

/// A unit of the releases moved.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveAsk {
    /// As the page or the stored offer gave it (owner's call 3).
    pub pin: AsCame,
    pub to: Place,
    /// Where in the release; none is its end, as industry takes it.
    pub at: Option<u64>,
    /// The board the move was made on; none is left out.
    pub basis: Option<String>,
}

/// Where a move goes: a slot the page named and Obeya checked, or the
/// stored offer's word as it came (owner's call 5).
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Slot(Slot),
    AsCame(AsCame),
}

/// A press on a ticket.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    /// A reply to the planner: the person's words, and only them. Not
    /// sent yet: the reply goes as `AsCame` until tehas#2782 settles its
    /// words.
    Reply { text: String },
    /// An answer to the ticket's question, by its word (D26).
    Answer(AnswerAsk),
    /// Any other press, as the page or the helper's offer gave it (owner's
    /// call 2), the reply among them. `kind` is the checked word; `act`
    /// goes whole.
    AsCame { kind: PressKind, act: AsCame },
}

/// A close of a ticket (D15), checked by `decide::close_request`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Close {
    pub reason: CloseReason,
    /// The ticket it duplicates.
    pub of: Option<u64>,
    /// The person's note; none is left out.
    pub note: Option<String>,
}

/// A ticket's title and text changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeAsk {
    pub title: String,
    pub body: String,
}

/// A comment on a ticket, and whether it answers the millwright's ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentAsk {
    pub text: String,
    pub answers_ask: bool,
}

/// A draft filed as tickets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileAsk {
    /// The draft's id at industry, so a filing tried again is not filed twice.
    pub draft: String,
    /// `idea` or `problem`.
    pub kind: String,
    pub title: String,
    pub body: String,
    /// The epic its sub-tickets join; none is null.
    pub epic: Option<u64>,
    pub subs: Vec<SubAsk>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubAsk {
    pub title: String,
    pub body: String,
}

/// A debug output filed as an issue (D17), each part masked already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportAsk {
    pub title: String,
    pub expected: String,
    pub instead: String,
    pub body: String,
}

impl ReportAsk {
    /// The longest title of a debug output filed as an issue (D17), in
    /// characters, as industry takes it.
    pub(crate) const TITLE_MAX: usize = 200;
    /// What a person says in each of the two answers of a filing, at most,
    /// in characters.
    pub(crate) const SAID_MAX: usize = 4000;
    /// The most a debug output filed may be, in bytes.
    pub(crate) const OUTPUT_MAX: usize = 2 << 20;
}
