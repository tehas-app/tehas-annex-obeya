//! A person's lines: each line of a chat and the data it carries, as it
//! has always been stored, and the files attached to them.

use std::os::unix::fs::OpenOptionsExt as _;

use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::*;

/// The line as the page reads it: its data's fields beside its own, as
/// stored. A choice's action and Obeya's own marks stay here.
impl Serialize for Line {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut v = json!({"seq": self.seq, "at": self.at, "who": self.who, "text": self.text});
        if let Ok(Value::Object(fields)) = serde_json::to_value(&self.data) {
            for (k, field) in &fields {
                if k == "choices" {
                    let mut c = field.clone();
                    if let Some(items) = c["items"].as_array_mut() {
                        for item in items {
                            if let Some(o) = item.as_object_mut() {
                                o.remove("action");
                            }
                        }
                    }
                    v["choices"] = c;
                } else if k != "internal" {
                    v[k] = field.clone();
                }
            }
        }
        v.serialize(s)
    }
}

impl Line {
    /// The helper's choices in it, not yet chosen and not an offer.
    pub fn open_question(&self) -> bool {
        self.data
            .choices
            .as_ref()
            .is_some_and(|c| c.chosen.is_none() && !c.offer)
    }
}

impl Speaker {
    pub fn as_str(&self) -> &str {
        match self {
            Speaker::Person => "person",
            Speaker::Helper => "helper",
            Speaker::Note => "note",
            Speaker::Status => "status",
            Speaker::Other(word) => word,
        }
    }

    /// The speaker a stored word names, as the store and memory's index
    /// keep it.
    pub fn of(word: &str) -> Speaker {
        match word {
            "person" => Speaker::Person,
            "helper" => Speaker::Helper,
            "note" => Speaker::Note,
            "status" => Speaker::Status,
            _ => Speaker::Other(word.to_owned()),
        }
    }
}

impl Serialize for Speaker {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl Serialize for LineData {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let typed = LineData {
            rest: Rest::default(),
            damaged: None,
            ..self.clone()
        };
        let mut out = match LineData::serialize(&typed, serde_json::value::Serializer) {
            Ok(Value::Object(out)) => out,
            _ => Map::new(),
        };
        for (k, v) in &self.rest.kept {
            if !out.contains_key(k) {
                out.insert(k.clone(), v.clone());
            }
        }
        out.serialize(s)
    }
}

impl<'de> Deserialize<'de> for LineData {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<LineData, D::Error> {
        LineData::deserialize(d)
    }
}

impl LineData {
    /// Stored data read: as its type, or, when it does not read so, kept
    /// whole as it was, with no field read from it. Data that is not a JSON
    /// object is kept whole too, as damaged, never taken for no data.
    fn of(stored: Option<&str>) -> LineData {
        let Some(stored) = stored else {
            return LineData::default();
        };
        let Ok(Value::Object(map)) = serde_json::from_str(stored) else {
            return LineData {
                damaged: Some(stored.to_owned()),
                ..LineData::default()
            };
        };
        serde_json::from_value(Value::Object(map.clone())).unwrap_or_else(|_| LineData {
            rest: Rest { kept: map },
            ..LineData::default()
        })
    }

    /// The stored data did not read, so its fields read as absent and a
    /// change to them is not one a later reader would see.
    pub fn unread(&self) -> bool {
        // Keys this Obeya does not know always read; what is kept whole
        // did not read once and does not now.
        self.damaged.is_some()
            || !self.rest.kept.is_empty()
                && serde_json::from_value::<LineData>(Value::Object(self.rest.kept.clone()))
                    .is_err()
    }

    /// The data as it is written: damaged data as it was stored, while no
    /// field is set on it; a field set wins over it, as over a key kept.
    fn written(&self) -> String {
        let written = serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned());
        match &self.damaged {
            Some(d) if written == "{}" => d.clone(),
            _ => written,
        }
    }

    /// The data as stored: none when there is none.
    fn stored(&self) -> Option<String> {
        (*self != LineData::default()).then(|| self.written())
    }
}

impl Choice {
    /// The `i`th choice of a line (from 0), open to press.
    pub fn new(i: usize, label: &str, action: Action) -> Choice {
        Choice {
            id: format!("c{}", i + 1),
            label: label.to_owned(),
            enabled: true,
            why: None,
            action,
        }
    }
}

impl Act {
    pub fn of(kind: &str) -> Act {
        Act {
            kind: kind.to_owned(),
            reason: None,
            choice: None,
            text: None,
        }
    }
}

impl EditState {
    pub fn as_str(self) -> &'static str {
        match self {
            EditState::Open => "open",
            EditState::Replaced => "replaced",
            EditState::Stale => "stale",
            EditState::Made => "made",
        }
    }
}

fn line_of(r: &rusqlite::Row) -> rusqlite::Result<Line> {
    let data: Option<String> = r.get(4)?;
    let who: String = r.get(2)?;
    Ok(Line {
        seq: u64::try_from(r.get::<_, i64>(0)?).unwrap_or(0),
        at: r.get(1)?,
        who: Speaker::of(&who),
        text: r.get(3)?,
        data: LineData::of(data.as_deref()),
    })
}

impl Person {
    pub fn lines(&self, cid: &str) -> Result<Vec<Line>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT seq, at, who, text, data FROM lines WHERE cid = ?1 ORDER BY seq",
            )?;
            let rows = s.query_map([cid], line_of)?;
            rows.collect()
        })
    }

    pub fn line(&self, cid: &str, seq: u64) -> Result<Option<Line>, StoreFail> {
        self.read(|db| {
            db.query_row(
                "SELECT seq, at, who, text, data FROM lines WHERE cid = ?1 AND seq = ?2",
                params![cid, i(seq)],
                line_of,
            )
            .optional()
        })
    }

    /// A new line at the end of a chat; the chat moves to the top and its
    /// version goes up. The line and the new version.
    pub fn append(
        &self,
        cid: &str,
        at: i64,
        who: Speaker,
        text: &str,
        data: LineData,
    ) -> Result<(Line, u32), StoreFail> {
        self.write(|db| {
            let tx = db.transaction()?;
            let seq: i64 = tx.query_row(
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM lines WHERE cid = ?1",
                [cid],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT INTO lines (cid, seq, at, who, text, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![cid, seq, at, who.as_str(), text, data.stored()],
            )?;
            tx.execute(
                "UPDATE chats SET at = ?2, version = version + 1 WHERE cid = ?1",
                params![cid, at],
            )?;
            let version: u32 =
                tx.query_row("SELECT version FROM chats WHERE cid = ?1", [cid], |r| {
                    r.get(0)
                })?;
            tx.commit()?;
            Ok((
                Line {
                    seq: u64::try_from(seq).unwrap_or(0),
                    at,
                    who,
                    text: text.to_owned(),
                    data,
                },
                version,
            ))
        })
    }

    /// A line's data replaced, and the chat's version up.
    pub fn set_line_data(&self, cid: &str, seq: u64, data: &LineData) -> Result<u32, StoreFail> {
        self.write(|db| {
            db.execute(
                "UPDATE lines SET data = ?3 WHERE cid = ?1 AND seq = ?2",
                params![cid, i(seq), data.written()],
            )?;
            db.execute(
                "UPDATE chats SET version = version + 1 WHERE cid = ?1",
                [cid],
            )?;
            db.query_row("SELECT version FROM chats WHERE cid = ?1", [cid], |r| {
                r.get(0)
            })
        })
    }

    /// Lines at the end of a chat, all or none, with the chat's draft (and
    /// its title, when given) set in the same transaction: a turn's whole
    /// answer. The lines kept.
    pub fn append_all(
        &self,
        cid: &str,
        at: i64,
        lines: &[(Speaker, &str, LineData)],
        draft: Option<(&Draft, Option<&str>)>,
    ) -> Result<Vec<Line>, StoreFail> {
        self.write(|db| {
            let tx = db.transaction()?;
            let mut seq: i64 = tx.query_row(
                "SELECT COALESCE(MAX(seq), 0) FROM lines WHERE cid = ?1",
                [cid],
                |r| r.get(0),
            )?;
            let mut out = Vec::with_capacity(lines.len());
            for (who, text, data) in lines {
                seq += 1;
                tx.execute(
                    "INSERT INTO lines (cid, seq, at, who, text, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![cid, seq, at, who.as_str(), text, data.stored()],
                )?;
                out.push(Line {
                    seq: u64::try_from(seq).unwrap_or(0),
                    at,
                    who: who.clone(),
                    text: (*text).to_owned(),
                    data: data.clone(),
                });
            }
            if let Some((d, title)) = draft {
                tx.execute(
                    "UPDATE chats SET draft = ?2, kept = 0, title = COALESCE(?3, title) WHERE cid = ?1",
                    params![cid, json!(d).to_string(), title],
                )?;
            }
            let n = tx.execute(
                "UPDATE chats SET at = ?2, version = version + 1 WHERE cid = ?1",
                params![cid, at],
            )?;
            if n == 0 {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            }
            tx.commit()?;
            Ok(out)
        })
    }

    /// Ends every turn under way with one line `(who, text, data)` each,
    /// marked unread, in one transaction. The chats it ended.
    pub fn cut_turns(
        &self,
        at: i64,
        line: (Speaker, &str, &LineData),
    ) -> Result<Vec<String>, StoreFail> {
        let (who, text, data) = line;
        self.write(|db| {
            let tx = db.transaction()?;
            let cids: Vec<String> = {
                let mut s = tx.prepare("SELECT cid FROM chats WHERE waiting > 0 ORDER BY cid")?;
                let rows = s.query_map([], |r| r.get(0))?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            for cid in &cids {
                tx.execute(
                    "INSERT INTO lines (cid, seq, at, who, text, data) VALUES (?1,
                     (SELECT COALESCE(MAX(seq), 0) + 1 FROM lines WHERE cid = ?1), ?2, ?3, ?4, ?5)",
                    params![cid, at, who.as_str(), text, data.written()],
                )?;
                tx.execute(
                    "UPDATE chats SET waiting = 0, unread = 'a reply', at = ?2,
                     version = version + 1 WHERE cid = ?1",
                    params![cid, at],
                )?;
            }
            tx.commit()?;
            Ok(cids)
        })
    }

    /// The choice `choice` in line `seq` chosen, when it may be: by
    /// `decide::choices::choice_press` on the version the caller saw and the chat as
    /// it is. Checked and marked in one transaction, so two presses never
    /// both take it. The line as marked and the chat's new version.
    pub fn claim_choice(
        &self,
        cid: &str,
        seen: u32,
        seq: u64,
        choice: &str,
    ) -> Result<Result<(Line, u32), Claim>, StoreFail> {
        self.write(|db| {
            let tx = db.transaction()?;
            let now: Option<u32> = tx
                .query_row("SELECT version FROM chats WHERE cid = ?1", [cid], |r| {
                    r.get(0)
                })
                .optional()?;
            let Some(now) = now else {
                return Ok(Err(Claim::Gone));
            };
            let lines: Vec<Line> = {
                let mut s = tx.prepare(
                    "SELECT seq, at, who, text, data FROM lines WHERE cid = ?1 ORDER BY seq",
                )?;
                let rows = s.query_map([cid], line_of)?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            let facts: Vec<obeya_core::decide::choices::LineFacts> = lines
                .iter()
                .map(|l| obeya_core::decide::choices::LineFacts {
                    seq: l.seq,
                    person: l.who == Speaker::Person,
                    choices: l.data.choices.is_some(),
                    chosen: l.data.choices.as_ref().is_some_and(|c| c.chosen.is_some()),
                })
                .collect();
            let at = obeya_core::decide::choices::choice_now(&facts, seq);
            match obeya_core::decide::choices::choice_press(seen, now, at) {
                obeya_core::decide::choices::ChoicePress::Go => {}
                obeya_core::decide::choices::ChoicePress::Closed => return Ok(Err(Claim::Closed)),
                obeya_core::decide::choices::ChoicePress::Stale => {
                    return Ok(Err(Claim::Stale(now)));
                }
            }
            let Some(mut line) = lines.into_iter().find(|l| l.seq == seq) else {
                return Ok(Err(Claim::Closed));
            };
            let Some(choices) = line.data.choices.as_mut() else {
                return Ok(Err(Claim::Closed));
            };
            choices.chosen = Some(choice.to_owned());
            tx.execute(
                "UPDATE lines SET data = ?3 WHERE cid = ?1 AND seq = ?2",
                params![cid, i(seq), line.data.written()],
            )?;
            tx.execute(
                "UPDATE chats SET version = version + 1 WHERE cid = ?1",
                [cid],
            )?;
            tx.commit()?;
            Ok(Ok((line, now + 1)))
        })
    }

    /// Keeps an attachment: its bytes in the person's folder, its row here.
    pub fn add_file(
        &self,
        cid: &str,
        id: &str,
        name: &str,
        kind: &str,
        bytes: &[u8],
        at: i64,
    ) -> Result<(), StoreFail> {
        // The bytes are the person's: a folder or file that cannot be made
        // is a write that failed, whatever the system's reason.
        dir(&self.files).map_err(|_| StoreFail::Unwritable)?;
        let path = self.files.join(id);
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, bytes))
            .map_err(|_| StoreFail::Unwritable)?;
        self.write(|db| {
            db.execute(
                "INSERT INTO files (id, cid, name, kind, size, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    cid,
                    name,
                    kind,
                    i64::try_from(bytes.len()).unwrap_or(i64::MAX),
                    at
                ],
            )
            .map(drop)
        })
    }

    /// Files of one chat by id, as a line lists them.
    pub fn files(&self, cid: &str, ids: &[String]) -> Result<Vec<File>, StoreFail> {
        let mut out = Vec::new();
        for id in ids {
            let row = self.read(|db| {
                db.query_row(
                    "SELECT id, name, kind, size FROM files WHERE cid = ?1 AND id = ?2",
                    params![cid, id],
                    |r| {
                        Ok(File {
                            id: r.get(0)?,
                            name: r.get(1)?,
                            kind: r.get(2)?,
                            size: u64::try_from(r.get::<_, i64>(3)?).unwrap_or(0),
                        })
                    },
                )
                .optional()
            })?;
            if let Some(f) = row {
                out.push(f);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speaker_reads_as_it_is_written() {
        for w in [
            Speaker::Person,
            Speaker::Helper,
            Speaker::Note,
            Speaker::Status,
        ] {
            assert_eq!(json!(w), json!(w.as_str()));
            assert_eq!(Speaker::of(w.as_str()), w);
        }
        // A word this Obeya does not know is kept as it was (D31).
        for word in ["Person", "card"] {
            let w = Speaker::of(word);
            assert_eq!(w, Speaker::Other(word.to_owned()));
            assert_eq!(json!(w), json!(word));
        }
    }
}
