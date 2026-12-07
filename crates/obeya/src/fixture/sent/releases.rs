// The release presses as industry offers them on the board and answers
// them: the offers with their rolls, the bump, and the step answers.

use serde::Serialize;

/// The release presses on the board (D24).
#[derive(Serialize)]
pub struct SentOffers {
    pub minor: SentOffer,
    pub patch: SentOffer,
}

#[derive(Serialize)]
pub struct SentOffer {
    pub version: String,
    pub state: &'static str,
    pub prepare: SentCan,
    pub release: SentCan,
    pub pull: Option<SentBump>,
    pub changes: Vec<SentChange>,
    pub notes: Option<&'static str>,
    pub uat: Option<SentUat>,
    pub roll: SentRoll,
}

#[derive(Serialize)]
pub struct SentCan {
    pub can: bool,
    pub why: Option<String>,
}

/// The version bump's pull request.
#[derive(Serialize)]
pub struct SentBump {
    pub number: u64,
    pub url: String,
}

#[derive(Serialize)]
pub struct SentChange {
    pub issue: u64,
    pub title: Option<String>,
    pub kind: &'static str,
}

#[derive(Serialize)]
pub struct SentUat {
    pub url: &'static str,
    pub state: &'static str,
}

/// A release's roll (`milestones::offers`).
#[derive(Serialize)]
pub struct SentRoll {
    pub mode: &'static str,
    pub state: &'static str,
    pub at: Option<String>,
    pub why: Option<String>,
    pub auto: bool,
}

/// A release prepared or released.
#[derive(Serialize)]
pub struct SentStepped {
    pub ok: bool,
    pub said: String,
    pub version: String,
    pub pull: SentBump,
}

/// A plan applied.
#[derive(Serialize)]
pub struct SentApplied {
    pub ok: bool,
    pub said: String,
    pub moved: usize,
}

/// A unit moved.
#[derive(Serialize)]
pub struct SentPlaced {
    pub ok: bool,
    pub said: String,
}
