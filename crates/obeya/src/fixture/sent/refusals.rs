// Industry's refusals as the fixture writes them, the millwright's ask
// they carry, and the sample's hold and its refusals.

use serde::Serialize;

/// A refusal as industry's `site::problem` writes it: the kind as a
/// `urn:tehas:industry:<kind>` type, industry's sentence as the title, the
/// status, and the millwright's ask when a comment would answer it (A15).
#[derive(Serialize)]
pub struct SentRefusal {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask: Option<SentAsk>,
}

/// The millwright's ask, in a refusal and in a ticket's view.
#[derive(Serialize)]
pub struct SentAsk {
    pub question: &'static str,
    pub options: [&'static str; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answers: Option<bool>,
}

/// The sample's ticket on hold, and why.
pub const HELD: (u64, &str) = (450, "Waits on the export format");

/// Why industry takes no comment on a ticket the factory works on.
pub const COMMENTS_WAIT: &str = "The factory is working on it. Comments wait until it stops.";
/// Industry's refusal of a blueprint on a held ticket.
pub const HELD_REFUSED: &str = "It is on hold. Lift the hold first.";

/// Industry's refusal of a press on a ticket of a factory kept by labels
/// alone (D25), as its `ticket_chat::LABELS_ONLY` says it.
pub const LABELS_ONLY: &str = "This factory's tickets are kept on GitHub alone. Change it there.";
