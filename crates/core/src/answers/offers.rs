use serde::Deserialize;

use super::*;

/// R1's `release` (tehas-industry#1504): the minor and the patch release a
/// person may make, each in two presses, prepare and release. Industry 2.0
/// always sends it or refuses; `plain_presses` says what an answer without
/// it means.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Offers {
    pub minor: Offer,
    pub patch: Offer,
}

/// One kind of release as industry offers it. Every key is always there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Offer {
    /// What the press makes, `X.Y.Z`; null when there is none to make.
    #[serde(deserialize_with = "present")]
    pub version: Option<String>,
    pub state: OfferState,
    pub prepare: Can,
    pub release: Can,
    /// The version bump's pull request while prepared.
    #[serde(deserialize_with = "present")]
    pub pull: Option<PullRef>,
    pub changes: Vec<ReleaseChange>,
    #[serde(deserialize_with = "present")]
    pub notes: Option<String>,
    /// The version bump's preview, as the factory reports it.
    #[serde(deserialize_with = "present")]
    pub uat: Option<Preview>,
    /// Whether it rolls forward on its own (tehas-industry#1512, D13).
    /// Always there; null is none. One that is there and does not read is
    /// `Fail::Unreadable` with the answer (A6, OB-46): the page says the
    /// presses cannot be read, never that they roll or do not. What does
    /// read but does not hang together is `plain_presses`' to leave out.
    #[serde(deserialize_with = "present")]
    pub roll: Option<Roll>,
}

/// Where a release stands on rolling forward on its own: the factory's
/// setting, the state, when that state was reached as far as industry
/// knows, why it waits, in industry's words, and whether it prepared the
/// bump itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Roll {
    pub mode: RollMode,
    pub state: RollState,
    #[serde(deserialize_with = "present")]
    pub at: Option<String>,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
    /// Whether the roll prepared the pending bump, not a person. Industry
    /// 2.0 sends it on every roll; a roll without it does not read.
    pub auto: bool,
}

/// `[release] roll`: off, or a finished release's bump prepared on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RollMode {
    Off,
    Prepare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RollState {
    /// It does not roll on its own.
    Off,
    /// Something keeps it back, which `why` says.
    Waiting,
    /// Done: the next pass prepares it.
    Due,
    /// Its bump is open, waiting on its checks or a person's Release press.
    Prepared,
}

impl Roll {
    /// Whether it hangs together: only a factory that rolls has a state
    /// other than off, and one that waits says why.
    pub(super) fn sound(&self) -> bool {
        (self.state == RollState::Off || self.mode == RollMode::Prepare)
            && (self.state != RollState::Waiting || self.why.is_some())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OfferState {
    None,
    Prepared,
}

/// Whether a press can be made now, and why not.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Can {
    pub can: bool,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PullRef {
    pub number: u64,
    pub url: String,
}

/// A line of a prepared release's changelog.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReleaseChange {
    pub issue: u64,
    pub title: String,
    pub kind: ChangeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Bug,
    Chore,
    Feature,
    Other,
}

impl Offers {
    /// Whether the offers hang together: a prepared release names its
    /// version bump, and a press that cannot be made says why.
    pub fn sound(&self) -> bool {
        [&self.minor, &self.patch].iter().all(|o| {
            (o.state == OfferState::None || o.pull.is_some())
                && [&o.prepare, &o.release]
                    .iter()
                    .all(|c| c.can || c.why.is_some())
        })
    }
}

/// R5 `POST /annex/obeya/f/<f>/releases/prepare` and R6 `.../releases/release`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReleasePressed {
    pub ok: bool,
    pub said: String,
    pub version: String,
    pub pull: PullRef,
}
