//! Industry's state words and what Obeya makes of them: the stage a
//! state is shown at, its name and sentences, and what waits on whom. The
//! one owner of the words outside the fixture (R1).

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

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

    /// The stages' words, in [`Stage::ALL`]'s order: what the page and the
    /// helper's `list_tickets` filter by.
    pub const WORDS: [&'static str; 7] =
        ["idea", "queue", "plan", "build", "review", "stop", "ship"];

    pub fn word(self) -> &'static str {
        Stage::WORDS[self as usize]
    }

    /// The stage's name as a status line shows it.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Idea => "Idea",
            Stage::Queue => "In line",
            Stage::Plan => "Blueprint",
            Stage::Build => "Production",
            Stage::Review => "Review",
            Stage::Stop => "Paused",
            Stage::Ship => "Shipped",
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
const OTHER_MAX: usize = 40;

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
pub(crate) const PHASE_PREFIX: &str = "tehas:p-";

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
            Some(s) => s.name(),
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

/// Whether `kind` is the ready stage: built, its pull request waiting for
/// review and merge ("Ready to merge" on the board).
pub fn is_ready(kind: &str) -> bool {
    kind == "in_review"
}

/// Whether a blueprint session is open on a ticket of state `kind`: its
/// blueprint is being drawn, or its question waits. The planner read the
/// ticket's text when the session began and does not read it again.
pub fn blueprint_open(kind: &str) -> bool {
    matches!(kind, "planning" | "question")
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

/// Whether a ticket of state `kind` is held: its `says` is then the hold's
/// reason, a person's words, and is kept as it is.
pub fn is_held(kind: &str) -> bool {
    kind == "held"
}

/// What a ticket waits on from a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// Its question waits for an answer.
    Answer,
    /// Its run stopped and waits for a person.
    Person,
    /// It is ready and waits for its go-ahead.
    GoAhead,
}

impl Wait {
    /// The note that says so, on the page and on the factory's dashboard.
    pub fn text(self) -> &'static str {
        match self {
            Wait::Answer => "A question waits for an answer",
            Wait::Person => "Stopped, waiting for a person",
            Wait::GoAhead => "Ready for your go-ahead",
        }
    }
}

/// What a ticket of state `kind` waits on from a person, if anything.
pub fn waits_on(kind: &str) -> Option<Wait> {
    match kind {
        "question" => Some(Wait::Answer),
        "needs_person" => Some(Wait::Person),
        "not_ready" => Some(Wait::GoAhead),
        _ => None,
    }
}
