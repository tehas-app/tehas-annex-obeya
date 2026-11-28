use serde::Deserialize;

use super::*;

/// `GET /obeya/f/<f>/ticket/<n>/debug` (D17): a ticket's flow, verbatim,
/// oldest first, as industry read it from the tracker, its own records and
/// the factory API. Each event is `{"at", "who", "kind", ...}`; a kind
/// Obeya does not know is shown as it came. `unread` names the reads that
/// failed, `capped` that the oldest were left out.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Flow {
    pub api: u64,
    pub issue: u64,
    pub events: Vec<FlowEvent>,
    pub capped: bool,
    pub unread: Vec<String>,
}

/// What a flow event is, in Obeya's words. Industry's word for each kind
/// is named here, where its answer is read, and nowhere else: the debug
/// output matches these variants and never a word. A word this Obeya does
/// not know is `Other`, its spelling kept inside it to be said in the
/// output, never compared. The one owner, as `decide::state::Kind` and
/// `decide::state::BoardStage` are for their word sets.
#[derive(Clone, Debug, PartialEq)]
pub enum FlowKind {
    Label,
    State,
    StateNow,
    Comment,
    Press,
    Factory,
    Other(String),
}

impl FlowKind {
    /// The kind an industry word names; one this Obeya does not know is
    /// kept as it was, inside `Other`.
    pub fn of(word: &str) -> FlowKind {
        match word {
            "label" => FlowKind::Label,
            "state" => FlowKind::State,
            "state_now" => FlowKind::StateNow,
            "comment" => FlowKind::Comment,
            "press" => FlowKind::Press,
            "factory" => FlowKind::Factory,
            _ => FlowKind::Other(word.to_owned()),
        }
    }

    /// The word a kind is written under: industry's own, as the answer
    /// gave it. The output says it, never compares it.
    pub fn word(&self) -> &str {
        match self {
            FlowKind::Label => "label",
            FlowKind::State => "state",
            FlowKind::StateNow => "state_now",
            FlowKind::Comment => "comment",
            FlowKind::Press => "press",
            FlowKind::Factory => "factory",
            FlowKind::Other(word) => word,
        }
    }
}

impl<'de> Deserialize<'de> for FlowKind {
    /// The word read as it came, and named: a kind that is not a text is
    /// unreadable, never guessed.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<FlowKind, D::Error> {
        String::deserialize(d).map(|w| FlowKind::of(&w))
    }
}

/// One event of a ticket's flow: when, to the second in UTC, who (none for
/// the factory), what kind, and the rest as industry gave it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlowEvent {
    pub at: String,
    #[serde(deserialize_with = "present")]
    pub who: Option<String>,
    /// Industry's kind, read to the variant by the answer's own decoding.
    pub kind: FlowKind,
    #[serde(flatten)]
    rest: Fields,
}

impl FlowEvent {
    /// The fields beyond the named ones, as industry gave them.
    pub fn rest(&self) -> &Fields {
        &self.rest
    }
}
