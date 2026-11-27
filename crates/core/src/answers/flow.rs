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

/// One event of a ticket's flow: when, to the second in UTC, who (none for
/// the factory), what kind, and the rest as industry gave it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlowEvent {
    pub at: String,
    #[serde(deserialize_with = "present")]
    pub who: Option<String>,
    pub kind: String,
    #[serde(flatten)]
    rest: Fields,
}

impl FlowEvent {
    /// The fields beyond the named ones, as industry gave them.
    pub fn rest(&self) -> &Fields {
        &self.rest
    }
}
