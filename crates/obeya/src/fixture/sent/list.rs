// The open list (`/tickets`) as industry answers it, and the rows it
// leaves out.

use serde::Serialize;

use super::StateOf;
use super::view::SentPreview;

/// One of [`super::LEFT_OUT`] as industry lists it.
#[derive(Serialize)]
pub struct LeftOutRow {
    pub issue: u64,
    pub why: &'static str,
}

/// The open tickets (`/tickets`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SentTickets {
    pub factory: &'static str,
    pub managed: bool,
    pub generated_at: &'static str,
    pub age: u64,
    pub tickets: Vec<SentRow>,
    #[serde(rename = "left_out", skip_serializing_if = "Option::is_none")]
    pub left_out: Option<Vec<LeftOutRow>>,
}

/// A ticket's row in the open list.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SentRow {
    pub issue: u64,
    pub title: String,
    pub url: String,
    pub author: &'static str,
    pub created_at: i64,
    pub state: StateOf,
    pub hold: Option<SentHold>,
    pub waits: [(); 0],
    pub epic: Option<SentPart>,
    pub is_epic: bool,
    pub parts: Vec<u64>,
    pub release: Option<String>,
    pub queue: (),
    pub place: (),
    pub labels: Vec<&'static str>,
    pub urgent: bool,
    pub pinned: bool,
    pub asked: bool,
    pub pulls: Vec<u64>,
    pub preview: Option<SentPreview>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
    #[serde(rename = "changes_unread", skip_serializing_if = "std::ops::Not::not")]
    pub changes_unread: bool,
}

#[derive(Serialize)]
pub struct SentHold {
    pub reason: String,
}

/// The epic a ticket is a part of, and which part.
#[derive(Serialize)]
pub struct SentPart {
    pub epic: u64,
    pub part: usize,
}
