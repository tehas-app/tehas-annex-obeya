use crate::asks::Choice;
use serde::Deserialize;

use super::*;

/// N6 `GET /annex/obeya/f/<f>/ticket/<n>`, and N7 act's answer: the ticket
/// page's view with Obeya's parts. Only what Obeya reads is named.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct View {
    pub issue: u64,
    pub title: String,
    #[serde(deserialize_with = "present")]
    pub url: Option<String>,
    pub state: ViewState,
    #[serde(deserialize_with = "present")]
    pub lock: Option<String>,
    #[serde(deserialize_with = "present")]
    pub question: Option<Question>,
    pub actions: Vec<Action>,
    pub logbook: Vec<Entry>,
    pub text: String,
    pub walk: Walk,
    pub millwright: Millwright,
    /// The press the factory has not acted on yet (D16), null when none
    /// waits. Always there; one that is there and does not read is
    /// `Fail::Unreadable` with the view (A6, OB-46): the view is shown as
    /// unreadable, never a press offered again that may already be sent.
    #[serde(deserialize_with = "present")]
    pub pending: Option<Pending>,
    /// Industry could not read the pull requests that close the ticket, so
    /// it sends none: the page says they cannot be read, never that there
    /// are none. Absent is false; one that is not a boolean fails the view,
    /// as any other field does.
    #[serde(default)]
    pub changes_unread: bool,
}

impl View {
    /// The press that waits for the factory, with an answer's word read
    /// back as the label the question shows for it (D26). One whose kind
    /// names no press is none, as a pending that does not read is.
    pub fn waiting(&self) -> Option<crate::decide::presses::Waiting<'_>> {
        let p = self.pending.as_ref()?;
        let kind = crate::asks::PressKind::of(&p.kind)?;
        let label = p
            .choice
            .as_deref()
            .and_then(|w| self.question.as_ref()?.label_of(w));
        Some(crate::decide::presses::Waiting {
            kind,
            label,
            stale: p.stale,
        })
    }
}

/// A press the factory acts on at its next look, kept by industry until it
/// has (D16): its kind, an answer's word (D26), who pressed and when, and
/// whether it has waited long enough to be pressed again.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Pending {
    pub kind: String,
    #[serde(deserialize_with = "present")]
    pub choice: Option<String>,
    pub by: String,
    pub at: i64,
    pub stale: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ViewState {
    pub kind: String,
    pub says: String,
    /// A plugin's phase label, `tehas:p-<name>`, with the kind `phase`
    /// (D32). Absent for every other kind.
    #[serde(default)]
    pub phase: Option<String>,
}

impl ViewState {
    /// Obeya's kind for this state: a plugin's phase by its label (D32).
    pub fn obeya_kind(&self) -> String {
        crate::decide::state::kind_of(&self.kind, self.phase.as_deref())
    }

    /// The stage's name as a person reads it: "audit-review" for the phase
    /// `tehas:p-audit-review`, "phase" for a phase with no readable label.
    pub fn stage_name(&self) -> String {
        crate::decide::state::stage_name(&self.obeya_kind()).into_owned()
    }

    /// Whether the ticket's own work is under way (planned, built, or in a
    /// plugin's phase), which freezes it. Its epic's work is the list's.
    pub fn own_frozen(&self) -> bool {
        crate::decide::state::own_frozen(&self.obeya_kind())
    }
}

/// The question a ticket waits on (D26): each answer it offers, the words
/// a person sees and the word an answer sends, in the factory's order, and
/// why none may be sent now, if so.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Question {
    pub answers: Vec<Offered>,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
}

/// One answer a question offers: its label, and the word it sends.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Offered {
    pub label: String,
    pub choice: String,
}

impl Question {
    /// The answers that may be sent: those whose word Obeya can send. A
    /// label without such a word is not offered.
    pub fn offered(&self) -> impl Iterator<Item = (&str, Choice)> {
        self.answers
            .iter()
            .filter_map(|a| Some((a.label.as_str(), Choice::of(&a.choice)?)))
    }

    /// The word the answer labelled `label` sends, if one is offered.
    pub fn choice_of(&self, label: &str) -> Option<Choice> {
        self.offered().find(|(l, _)| *l == label).map(|(_, c)| c)
    }

    /// The label of the answer that sends `word`, if one is offered.
    pub fn label_of(&self, word: &str) -> Option<&str> {
        self.offered()
            .find(|(_, c)| c.word() == word)
            .map(|(l, _)| l)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Action {
    pub kind: String,
    pub enabled: bool,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Entry {
    #[serde(deserialize_with = "present")]
    pub who: Option<String>,
    /// Industry's word, kept as it came: a kind Obeya does not name is a
    /// comment's own, and reads as one. The words Obeya names are
    /// [`EntryKind`]'s.
    pub kind: String,
    pub text: String,
}

/// The logbook entry kinds Obeya names: a ticket opened, closed or
/// reopened, and the factory's question. The page compares them in
/// obeya-text.js alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Opened,
    Closed,
    Reopened,
    Question,
}

impl EntryKind {
    pub fn word(self) -> &'static str {
        match self {
            EntryKind::Opened => "opened",
            EntryKind::Closed => "closed",
            EntryKind::Reopened => "reopened",
            EntryKind::Question => "question",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Walk {
    pub may_withdraw: bool,
    pub may_change: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Millwright {
    #[serde(deserialize_with = "present")]
    pub ask: Option<AskOpen>,
    pub acts: Vec<Act>,
}
