//! The debug records of a chat (D17): what a turn gave the helper, and
//! each press as sent.

use obeya_port::store::{Record, RecordData, RecordKind};
use rusqlite::params;

use crate::*;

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
