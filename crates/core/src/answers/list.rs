use serde::{Deserialize, Serialize};

use super::*;

/// N3 `GET /annex/obeya/f/<f>/tickets`. Before the first sync the list is empty
/// and `generatedAt` is null.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tickets {
    pub factory: String,
    pub managed: bool,
    #[serde(deserialize_with = "present")]
    pub generated_at: Option<String>,
    pub tickets: Vec<Row>,
    /// Industry writes this key in snake case, as R1 does.
    #[serde(default, rename = "left_out")]
    pub left_out: Vec<LeftOut>,
}

/// A ticket industry left out of an answer, as it could not read it: its
/// number, and `why` in industry's short words, in the answers' top-level
/// `left_out` (a row's own `unread` is reserved, not read). Absent is
/// none; a list or an entry that does not read makes the answer unreadable,
/// never one with fewer tickets (rule 4). A listed ticket is never a row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    pub issue: u64,
    /// In Obeya's words as it is read, so the tracker is never named.
    #[serde(deserialize_with = "plain_sentence")]
    pub why: String,
}

/// One open ticket in N3.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub issue: u64,
    pub title: String,
    #[serde(deserialize_with = "present")]
    pub url: Option<String>,
    #[serde(deserialize_with = "present")]
    pub author: Option<String>,
    pub state: RowState,
    #[serde(deserialize_with = "present")]
    pub hold: Option<Hold>,
    /// The epic it is a part of, and which part.
    #[serde(deserialize_with = "present")]
    pub epic: Option<PartOf>,
    pub is_epic: bool,
    pub parts: Vec<u64>,
    /// The version of its milestone, `X.Y.Z`; null when it has none.
    #[serde(deserialize_with = "present")]
    pub release: Option<String>,
    pub labels: Vec<String>,
    /// Its open pull requests: those read, when `changes_unread`.
    pub pulls: Vec<u64>,
    /// Reserved by industry for 2.2 (its contract, "Reserved for a later
    /// 2.x release"), read now: the row's other fields are last known, not
    /// current. Absent is false; one that is not a boolean fails the answer.
    #[serde(default)]
    pub unread: bool,
    /// Reserved as `unread` is: `pulls` is not the whole list.
    #[serde(default, rename = "changes_unread")]
    pub changes_unread: bool,
    pub urgent: bool,
    pub pinned: bool,
    pub asked: bool,
    /// The preview of its pull request, as the factory reports it (A22).
    /// Always there; null is none. One that is there and does not read is
    /// `Fail::Unreadable` with the row (A6, OB-46): the list says it could
    /// not be read, and no link to try a change is guessed.
    #[serde(deserialize_with = "present")]
    pub preview: Option<Preview>,
}

/// The preview of a ticket's pull request, in N3 and N6: the factory's own
/// word for its state, and its address while it serves.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Preview {
    #[serde(deserialize_with = "present")]
    pub url: Option<String>,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RowState {
    pub kind: String,
    pub says: String,
    /// A plugin's phase label, `tehas:p-<name>`, with the kind `phase`
    /// (D32). Absent for every other kind.
    #[serde(default)]
    pub phase: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Hold {
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct PartOf {
    pub epic: u64,
    pub part: u64,
}

/// A unit of the releases: a loose ticket or an epic whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    Issue(u64),
    Epic(u64),
}

/// `{"issue": n}` or `{"epic": n}`: exactly one of the two, a number. Any
/// other key is one a later 2.x added and is left unread, as everywhere in
/// industry's answers; neither or both does not read.
impl<'de> Deserialize<'de> for Pin {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Either {
            issue: Option<u64>,
            epic: Option<u64>,
        }
        match Either::deserialize(d)? {
            Either {
                issue: Some(n),
                epic: None,
            } => Ok(Pin::Issue(n)),
            Either {
                issue: None,
                epic: Some(n),
            } => Ok(Pin::Epic(n)),
            _ => Err(serde::de::Error::custom(
                "a pin names exactly one of issue or epic",
            )),
        }
    }
}
