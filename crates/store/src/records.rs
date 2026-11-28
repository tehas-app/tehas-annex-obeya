//! The debug records of a chat (D17): what a turn gave the helper, and
//! each press as sent.

use obeya_core::decide::tickets::Ticket;
use rusqlite::params;
use serde_json::{Value, json};

use crate::*;

impl RecordKind {
    pub const GIVEN: &'static str = "given";
    pub const SENT: &'static str = "sent";

    pub fn word(&self) -> &str {
        match self {
            RecordKind::Given => RecordKind::GIVEN,
            RecordKind::Sent => RecordKind::SENT,
            RecordKind::Other(word) => word,
        }
    }

    fn of(word: &str) -> RecordKind {
        match word {
            RecordKind::GIVEN => RecordKind::Given,
            RecordKind::SENT => RecordKind::Sent,
            _ => RecordKind::Other(word.to_owned()),
        }
    }
}

impl RecordData {
    pub fn kind(&self) -> RecordKind {
        match self {
            RecordData::Given(_) => RecordKind::Given,
            RecordData::Sent(_) => RecordKind::Sent,
        }
    }

    /// Stored data read as `kind`'s: none when it does not read so.
    fn of(kind: &RecordKind, stored: &str) -> Option<RecordData> {
        match kind {
            RecordKind::Given => serde_json::from_str(stored).ok().map(RecordData::Given),
            RecordKind::Sent => serde_json::from_str(stored).ok().map(RecordData::Sent),
            RecordKind::Other(_) => None,
        }
    }
}

/// What a record says in place of a brief that could not be read.
const BRIEF_UNREAD: &str = "The ticket could not be read for this turn.";

impl Given {
    /// `row` none: the ticket is not listed. `brief` none, or text that is
    /// not JSON: the ticket could not be read for the turn, and the record
    /// says so.
    pub fn new(n: u64, row: Option<&Ticket>, brief: Option<&str>) -> Given {
        let state = brief
            .and_then(|b| serde_json::from_str::<Value>(b).ok())
            .unwrap_or_else(|| json!({"unread": BRIEF_UNREAD}));
        Given {
            n,
            row: json!(row),
            state,
        }
    }
}

impl Person {
    /// Keeps one record of chat `cid` for its debug output (D17), at `at`
    /// ms, under its kind's word.
    pub fn record(&self, cid: &str, at: i64, data: &RecordData) -> Result<(), StoreFail> {
        let Ok(written) = serde_json::to_string(data) else {
            return Err(StoreFail::Unwritable);
        };
        self.write(|db| {
            db.execute(
                "INSERT INTO records (cid, at, kind, data) VALUES (?1, ?2, ?3, ?4)",
                params![cid, at, data.kind().word(), written],
            )
            .map(drop)
        })
    }

    /// The records of chat `cid`, oldest first.
    pub fn records(&self, cid: &str) -> Result<Vec<Record>, StoreFail> {
        self.read(|db| {
            let mut s =
                db.prepare("SELECT at, kind, data FROM records WHERE cid = ?1 ORDER BY at, rowid")?;
            let rows = s.query_map([cid], |r| {
                let kind = RecordKind::of(&r.get::<_, String>(1)?);
                let data: String = r.get(2)?;
                // A row that does not read as its kind's is kept as
                // unread, so what shows it can say so.
                let data = RecordData::of(&kind, &data);
                Ok(Record {
                    at: r.get(0)?,
                    kind,
                    data,
                })
            })?;
            rows.collect()
        })
    }
}
