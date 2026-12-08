// The releases board (`/releases`) as industry answers it: its slots,
// units and pins, and the release presses it offers.

use serde::Serialize;

use super::list::LeftOutRow;
use super::releases::SentOffers;

/// A release's unit: a loose ticket or an epic.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SentPin {
    Issue(u64),
    Epic(u64),
}

/// The releases (`/releases`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SentBoard {
    pub slots: Vec<SentSlot>,
    pub basis: String,
    pub generated_at: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release: Option<SentOffers>,
    #[serde(rename = "left_out", skip_serializing_if = "Option::is_none")]
    pub left_out: Option<Vec<LeftOutRow>>,
}

/// The releases refused with the board beside industry's sentence, its
/// title (`{"board": "refused"}`, OB-107): a shape industry never sends.
#[derive(Serialize)]
pub struct SentRefusedBoard {
    #[serde(flatten)]
    pub board: SentBoard,
    #[serde(rename = "type")]
    pub kind: String,
    pub title: &'static str,
    pub status: u16,
    pub error: &'static str,
}

#[derive(Serialize)]
pub struct SentSlot {
    pub slot: &'static str,
    pub number: u64,
    pub title: &'static str,
    pub version: &'static str,
    pub open: usize,
    pub cap: Option<usize>,
    pub units: Vec<SentUnit>,
}

#[derive(Serialize)]
pub struct SentUnit {
    pub pin: SentPin,
    pub title: Option<String>,
    pub fixed: bool,
    pub frozen: bool,
    pub urgent: bool,
    pub pinned: bool,
    pub tickets: Vec<SentUnitTicket>,
}

#[derive(Serialize)]
pub struct SentUnitTicket {
    pub issue: u64,
    pub title: Option<String>,
    pub stage: &'static str,
    pub urgent: bool,
    pub chosen: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
}
