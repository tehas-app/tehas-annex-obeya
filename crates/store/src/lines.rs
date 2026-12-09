//! A person's lines: each line of a chat and the data it carries, as it
//! has always been stored, and the files attached to them.

use std::os::unix::fs::OpenOptionsExt as _;

use obeya_port::store::{Claim, Draft, File, Holding, Line, LineData, Lines, Speaker};
use rusqlite::{OptionalExtension as _, params};
use serde_json::json;

use crate::*;

/// The lines part answers its port (OB-77d, R2): the adapter opens the
/// person's own file by login, as its `Store` does, and keeps and reads
/// the line rows and the attachment rows there. An attachment's bytes
/// rest in the person's own folder, which only this adapter names.
impl Lines for SqliteStore {
    fn lines(&self, login: &str, cid: &str) -> Result<Vec<Line>, StoreFail> {
        self.person(login)?.lines(cid)
    }

    fn line(&self, login: &str, cid: &str, seq: u64) -> Result<Option<Line>, StoreFail> {
        self.person(login)?.line(cid, seq)
    }

    fn append(
        &self,
        login: &str,
        cid: &str,
        at: i64,
        who: Speaker,
        text: &str,
        data: LineData,
    ) -> Result<(Line, u32), StoreFail> {
        self.person(login)?.append(cid, at, who, text, data)
    }

    fn set_line_data(
        &self,
        login: &str,
        cid: &str,
        seq: u64,
        data: &LineData,
    ) -> Result<u32, StoreFail> {
        self.person(login)?.set_line_data(cid, seq, data)
    }

    fn append_all(
        &self,
        login: &str,
        cid: &str,
        at: i64,
        lines: &[(Speaker, &str, LineData)],
        draft: Option<(&Draft, Option<&str>)>,
    ) -> Result<Vec<Line>, StoreFail> {
        self.person(login)?.append_all(cid, at, lines, draft)
    }

    fn cut_turns(
        &self,
        login: &str,
        at: i64,
        line: (Speaker, &str, &LineData),
    ) -> Result<Vec<String>, StoreFail> {
        self.person(login)?.cut_turns(at, line)
    }

    fn claim_choice(
        &self,
        login: &str,
        cid: &str,
        seen: u32,
        seq: u64,
        choice: &str,
    ) -> Result<Result<(Line, u32), Claim>, StoreFail> {
        self.person(login)?.claim_choice(cid, seen, seq, choice)
    }

    fn add_file(
        &self,
        login: &str,
        cid: &str,
        id: &str,
        name: &str,
        kind: &str,
        bytes: &[u8],
        at: i64,
    ) -> Result<(), StoreFail> {
        self.person(login)?.add_file(cid, id, name, kind, bytes, at)
    }

    fn files(&self, login: &str, cid: &str, ids: &[String]) -> Result<Vec<File>, StoreFail> {
        self.person(login)?.files(cid, ids)
    }

    fn holding(&self, login: &str) -> Result<Holding, StoreFail> {
        self.person(login)?.holding()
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

    /// Keeps an attachment: its bytes in the person's folder, then its row
    /// (`change_files`). The row is tried first, so one that is refused
    /// then, as for a chat that is gone, writes no bytes. The row is kept
    /// only once the bytes are whole and synced to the disk, with the
    /// folder that names them, so no reader finds it without them. A file
    /// this call made is deleted again when its write or a sync fails, or
    /// its row does after it. Its bytes can still be left with no row:
    ///
    /// - after two failures in a row: the write, a sync or the row fails,
    ///   and then that delete fails, or the rollback that must come before
    ///   it;
    /// - after a crash or a panic before the COMMIT;
    /// - by an older Obeya that shares the store, which takes no files lock
    ///   and does not delete them.
    ///
    /// No row names such bytes to their chat's removal. A clearing of
    /// every factory takes them with the folder, if it can; a clearing of
    /// one factory takes every file in the folder that no row of another
    /// factory names, so such bytes too, whichever chat they were sent to.
    pub fn add_file(
        &self,
        cid: &str,
        id: &str,
        name: &str,
        kind: &str,
        bytes: &[u8],
        at: i64,
    ) -> Result<(), StoreFail> {
        let path = self.files.join(id);
        // Only ever for a file this call made. A delete that fails leaves
        // the bytes, as said above; the call has failed either way.
        let take_back = || {
            #[cfg(test)]
            self.points.taking_back.reach();
            let _ = std::fs::remove_file(&path);
        };
        #[cfg(test)]
        self.points.locking.reach();
        self.change_files(
            |db| {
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
                .map_err(|e| StoreFail::of_write(&e))
            },
            // The bytes are the person's: a folder or file that cannot be
            // made is a write that failed, whatever the system's reason.
            |()| {
                let new = !self.files.is_dir();
                dir(&self.files).map_err(|_| StoreFail::Unwritable)?;
                let mut f = std::fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .mode(0o600)
                    .open(&path)
                    .map_err(|_| StoreFail::Unwritable)?;
                let mut write = || {
                    #[cfg(test)]
                    self.points.writing(&mut f, bytes)?;
                    std::io::Write::write_all(&mut f, bytes)
                };
                if write().is_err() {
                    take_back();
                    return Err(StoreFail::Unwritable);
                }
                // On the disk before the row is kept, and with the
                // connection free. A sync that failed is not tried again,
                // since a second one can say it worked with the bytes lost.
                let sync = || {
                    #[cfg(test)]
                    self.points.syncing_file()?;
                    f.sync_all()
                };
                if sync().is_err() || self.sync_folders(new).is_err() {
                    take_back();
                    return Err(StoreFail::Unwritable);
                }
                #[cfg(test)]
                self.points.bytes_written.reach();
                Ok(())
            },
            // The check is the INSERT itself: there is no more to apply.
            |_, ()| Ok(()),
            take_back,
        )
        .map(drop)
    }

    /// Syncs the folder of the files, so that a new file's name in it is
    /// on the disk as well as its bytes. When `new`, this call made that
    /// folder, and maybe the person's folder above it, so the two folders
    /// that name them are synced too.
    fn sync_folders(&self, new: bool) -> std::io::Result<()> {
        let above = self.files.ancestors().skip(1).take(2);
        for folder in std::iter::once(self.files.as_path()).chain(above.filter(|_| new)) {
            #[cfg(test)]
            self.points.syncing_folder(folder)?;
            std::fs::File::open(folder)?.sync_all()?;
        }
        Ok(())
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

    /// What the person's chats hold: how many files, and the bytes the
    /// rows count. Bytes left with no row by a failed write are not in
    /// it; a clearing, of every factory or of one, takes them.
    pub fn holding(&self) -> Result<Holding, StoreFail> {
        self.read(|db| {
            db.query_row(
                "SELECT COUNT(*), COALESCE(SUM(size), 0) FROM files",
                [],
                |r| {
                    Ok(Holding {
                        files: u64::try_from(r.get::<_, i64>(0)?).unwrap_or(u64::MAX),
                        bytes: u64::try_from(r.get::<_, i64>(1)?).unwrap_or(u64::MAX),
                    })
                },
            )
        })
    }
}
