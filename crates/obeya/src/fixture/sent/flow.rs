// A ticket's flow (`/ticket/<n>/debug`) as industry answers it: the
// events of its life, by kind.

use serde::Serialize;

/// A ticket's flow (`/ticket/<n>/debug`, D17).
#[derive(Serialize)]
pub struct SentFlow {
    pub api: u64,
    pub issue: u64,
    pub events: Vec<SentEvent>,
    pub capped: bool,
    pub unread: [(); 0],
}

/// An event of the flow: when, who, and what by its kind.
#[derive(Clone, Serialize)]
pub struct SentEvent {
    pub at: String,
    pub who: Option<&'static str>,
    #[serde(flatten)]
    pub what: SentWhat,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SentWhat {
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
pub struct SentWrote {
    pub what: &'static str,
    pub url: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SentPlanLine {
    pub id: String,
    pub issue: u64,
    pub kind: &'static str,
    pub turn: u64,
    pub started_at: String,
}
