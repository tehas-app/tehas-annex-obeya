use serde::Deserialize;

use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Ask {
    pub question: String,
    pub options: Vec<String>,
}

/// The ticket view's open ask, with whether this person's comment would be
/// taken as the answer (B10): only then are its options offered.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskOpen {
    pub question: String,
    pub options: Vec<String>,
    pub answers: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Act {
    pub what: String,
    #[serde(deserialize_with = "present")]
    pub at: Option<i64>,
}

/// N7 `POST /annex/obeya/f/<f>/ticket/<n>/comment`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Commented {
    pub url: String,
}

/// N7 `POST /annex/obeya/f/<f>/ticket/<n>/text`: a point added to the ticket's
/// text, as the person.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TextAdded {
    pub ok: bool,
    pub url: String,
}

/// `POST /annex/obeya/f/<f>/ticket/<n>/change`: the ticket's title and text
/// changed, as the person.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Changed {
    pub number: u64,
    pub changed: bool,
}

/// N7 comment's 409 where the millwright waits on an answer: industry's
/// title, which says so, and the ask.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskWaits {
    pub title: String,
    pub ask: Ask,
}

/// N13 `POST /annex/obeya/f/<f>/file`. Sub-tickets filed into an epic join it
/// with no parent: then `number` and `url` are the epic's.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Filed {
    pub number: u64,
    pub url: String,
    pub subs: Vec<FiledSub>,
    /// The epic it was filed into; null for none, never left out.
    #[serde(deserialize_with = "present")]
    pub epic: Option<u64>,
    pub release: FiledRelease,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct FiledSub {
    pub number: u64,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct FiledRelease {
    /// None when the release is not one of the three a person plans with.
    #[serde(deserialize_with = "present")]
    pub slot: Option<SlotWord>,
    pub title: String,
}
