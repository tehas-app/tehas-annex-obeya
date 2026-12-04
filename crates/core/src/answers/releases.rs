use crate::decide::releases::Slot;
use serde::Deserialize;

use super::*;

/// R1 `GET /annex/obeya/f/<f>/releases`: the board, or why it is not there yet.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum ReleasesAnswer {
    Board(Releases),
    Unread(Refused),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Releases {
    pub slots: Vec<BoardSlot>,
    pub basis: String,
    #[serde(default)]
    pub left_out: Vec<LeftOut>,
}

/// A release slot as industry's answer names it: one a person plans with,
/// or a word Obeya does not know, kept as it came and planned with never.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum SlotWord {
    Plan(Slot),
    Other(String),
}

impl SlotWord {
    /// The slot a person plans with, if it is one.
    pub fn plan(&self) -> Option<Slot> {
        match self {
            SlotWord::Plan(s) => Some(*s),
            SlotWord::Other(_) => None,
        }
    }
}

impl From<String> for SlotWord {
    fn from(word: String) -> SlotWord {
        Slot::of(&word).map_or(SlotWord::Other(word), SlotWord::Plan)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BoardSlot {
    /// `current` (the latest release's minor, which takes patches), `next`
    /// (the minor worked toward) or `backlog`. Current's number, title and
    /// version are null before the first release.
    pub slot: SlotWord,
    #[serde(deserialize_with = "present")]
    pub number: Option<u64>,
    #[serde(deserialize_with = "present")]
    pub title: Option<String>,
    #[serde(deserialize_with = "present")]
    pub version: Option<String>,
    pub open: u64,
    #[serde(deserialize_with = "present")]
    pub cap: Option<u64>,
    pub units: Vec<Unit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Unit {
    pub pin: Pin,
    pub title: String,
    pub fixed: bool,
    pub frozen: bool,
    pub urgent: bool,
    pub pinned: bool,
    pub tickets: Vec<BoardTicket>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BoardTicket {
    pub issue: u64,
    pub title: String,
    /// `open`, `review`, `underway` or `finished`.
    pub stage: String,
    pub urgent: bool,
    pub chosen: bool,
    /// Reserved as a row's `unread` is (Row): last known, not current.
    #[serde(default)]
    pub unread: bool,
}

/// R2 `POST /annex/obeya/f/<f>/releases/plan`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Planned {
    pub plan: Plan,
    pub moved: u64,
    pub urgent: u64,
}
