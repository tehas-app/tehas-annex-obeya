//! The file every person shares: who has been here, which chat is about
//! which ticket, and the commands people shared. `SqliteStore` answers the
//! `Store` port over it and each person's own file, and a removal ends
//! here, in the watch rows, after the person's own rows are gone.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OptionalExtension as _, params};

use crate::*;

const SHARED_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS people (key TEXT PRIMARY KEY, login TEXT NOT NULL, seen INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS watch (key TEXT NOT NULL, factory TEXT NOT NULL, issue INTEGER NOT NULL,
  cid TEXT NOT NULL, PRIMARY KEY (key, factory, issue, cid)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS watch_issue ON watch (factory, issue);
CREATE TABLE IF NOT EXISTS commands (factory TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
  by TEXT NOT NULL, cid TEXT, at INTEGER NOT NULL, PRIMARY KEY (factory, name, by)) WITHOUT ROWID;
";

const SHARED_STEPS: [Step; 1] = [|tx| tx.execute_batch(SHARED_SCHEMA)];

/// A read of the shared file, its failure named.
fn read_shared<T>(
    m: &Mutex<Connection>,
    f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> Result<T, StoreFail> {
    f(&lock(m)).map_err(|e| StoreFail::of(&e))
}

/// A write to the shared file, its failure named.
fn write_shared(
    m: &Mutex<Connection>,
    f: impl FnOnce(&Connection) -> rusqlite::Result<usize>,
) -> Result<usize, StoreFail> {
    f(&lock(m)).map_err(|e| StoreFail::of_write(&e))
}

/// Writes the log back into the file and empties it, so words just removed
/// are not left readable in the write-ahead log.
fn checkpoint(db: &Connection) -> rusqlite::Result<()> {
    db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
}

impl SqliteStore {
    /// The store of `login`, opened on first use. Only the adapter names
    /// this: the port answers it as its `own`, which says whether the
    /// person's store opens and keeps nothing of the file in hand
    /// (OB-77f, R2).
    pub fn person(&self, login: &str) -> Result<Arc<Person>, StoreFail> {
        let login = login.to_lowercase();
        let key = key_of(&login);
        let mut people = self.people.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = people.get(&key) {
            return Ok(Arc::clone(p));
        }
        let path = self.root.join("people").join(format!("{key}.db"));
        let conn = open_person(&path).map_err(|e| e.fail)?;
        let files = self.root.join("people").join(&key).join("files");
        let files_lock = path.with_extension("files-lock");
        let p = Arc::new(Person {
            key: key.clone(),
            login: login.clone(),
            conn: Mutex::new(conn),
            files,
            files_lock,
            root: self.root.join("people").join(&key),
            #[cfg(test)]
            points: Points::default(),
        });
        write_shared(&self.shared, |db| {
            db.execute(
                "INSERT INTO people (key, login, seen) VALUES (?1, ?2, ?3)
                 ON CONFLICT (key) DO UPDATE SET seen = excluded.seen",
                params![key, login, (self.clock)()],
            )
        })?;
        people.insert(key, Arc::clone(&p));
        Ok(p)
    }

    /// The stores under `root`, made 0700. Every file is brought to this
    /// Obeya's schema now, so a store a newer Obeya wrote stops it before it
    /// serves a page, not on some person's first visit. `clock` gives the
    /// time in milliseconds.
    pub fn open(
        root: &Path,
        clock: impl Fn() -> i64 + Send + Sync + 'static,
    ) -> Result<SqliteStore, OpenError> {
        dir(root)?;
        let people = root.join("people");
        dir(&people)?;
        let shared = open(&root.join("obeya.db"), &SHARED_STEPS)?;
        // An Obeya before 0.6.4 kept the chat a shared command was made in
        // beside it. Nothing reads it now, and no file every person shares
        // keeps it (D21). The column stays, so an older Obeya can still
        // open the file.
        shared.execute("UPDATE commands SET cid = NULL WHERE cid IS NOT NULL", [])?;
        let files = std::fs::read_dir(&people).map_err(|e| format!("{}: {e}", people.display()))?;
        for f in files {
            let path = f.map_err(|e| format!("{}: {e}", people.display()))?.path();
            if path.extension().is_some_and(|x| x == "db") && path.is_file() {
                open_person(&path)?;
            }
        }
        Ok(SqliteStore {
            root: root.to_owned(),
            shared: Mutex::new(shared),
            people: Mutex::new(HashMap::new()),
            clock: Box::new(clock),
        })
    }

    fn unwatch(&self, login: &str, cid: &str) -> Result<(), StoreFail> {
        write_shared(&self.shared, |db| {
            db.execute(
                "DELETE FROM watch WHERE key = ?1 AND cid = ?2",
                params![key_of(login), cid],
            )
        })
        .map(drop)
    }
}

/// The shared part answers its port (OB-77f, R2), and the whole `Store`
/// with it: the five parts are answered by the crate's modules beside it,
/// and `own` is the opening of a person's file, named only through the
/// port's outcome.
impl obeya_port::store::Store for SqliteStore {
    fn own(&self, login: &str) -> Result<(), StoreFail> {
        self.person(login).map(drop)
    }
}

impl obeya_port::store::Shared for SqliteStore {
    /// The login of a file key, for a person who has been here.
    fn login_of(&self, key: &str) -> Result<Option<String>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.query_row("SELECT login FROM people WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()
        })
    }

    fn watch(&self, login: &str, factory: &str, issue: u64, cid: &str) -> Result<(), StoreFail> {
        write_shared(&self.shared, |db| {
            db.execute(
                "INSERT OR IGNORE INTO watch (key, factory, issue, cid) VALUES (?1, ?2, ?3, ?4)",
                params![key_of(login), factory, i(issue), cid],
            )
        })
        .map(drop)
    }

    /// The chats about `issue`: (file key, chat id).
    fn watchers(&self, factory: &str, issue: u64) -> Result<Vec<(String, String)>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.prepare("SELECT key, cid FROM watch WHERE factory = ?1 AND issue = ?2")?
                .query_map(params![factory, i(issue)], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
    }

    /// The tickets `login` has a chat about in `factory`.
    fn watched(&self, login: &str, factory: &str) -> Result<BTreeSet<u64>, StoreFail> {
        let issues: Vec<i64> = read_shared(&self.shared, |db| {
            db.prepare("SELECT issue FROM watch WHERE key = ?1 AND factory = ?2")?
                .query_map(params![key_of(login), factory], |r| r.get::<_, i64>(0))?
                .collect()
        })?;
        Ok(issues
            .into_iter()
            .filter_map(|n| u64::try_from(n).ok())
            .collect())
    }

    /// The commands shared in `factory`. They carry nothing of their
    /// authors' own chats (AGENTS rule 3).
    fn shared_commands(&self, factory: &str) -> Result<Vec<Command>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.prepare("SELECT name, text, by FROM commands WHERE factory = ?1 ORDER BY at")?
                .query_map([factory], |r| {
                    Ok(Command {
                        name: r.get(0)?,
                        text: r.get(1)?,
                        by: Some(r.get(2)?),
                        cid: None,
                        shared: true,
                        builtin: false,
                    })
                })?
                .collect()
        })
    }

    /// Shares a command, or stops sharing it when `text` is None. The chat
    /// it was made in stays the author's own, so it is not kept here.
    fn share_command(
        &self,
        factory: &str,
        name: &str,
        by: &str,
        text: Option<&str>,
        at: i64,
    ) -> Result<(), StoreFail> {
        write_shared(&self.shared, |db| match text {
            Some(text) => db.execute(
                "INSERT INTO commands (factory, name, text, by, at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (factory, name, by) DO UPDATE SET text = excluded.text",
                params![factory, name, text, by, at],
            ),
            None => db.execute(
                "DELETE FROM commands WHERE factory = ?1 AND name = ?2 AND by = ?3",
                params![factory, name, by],
            ),
        })
        .map(drop)
    }

    /// Removes one chat of `login` and everything of it: lines, memory
    /// rows, files, pin, draft, the commands' note of it, then its watch
    /// rows. False when it is not theirs.
    fn remove_chat(
        &self,
        login: &str,
        factory: &str,
        cid: &str,
    ) -> Result<Removal<bool>, StoreFail> {
        let p = self.person(login)?;
        let mut out = p.remove_chat(factory, cid)?;
        // Stale watch rows matter more than a checkpoint, so they are said.
        if out.done
            && let Err(e) = self.unwatch(login, cid)
        {
            out.after = Some(e);
        }
        Ok(out)
    }

    /// Clears `login`'s history in every factory, or in `factory` alone:
    /// chats, lines, drafts, pins, recently opened tickets, files and
    /// memory, then the watch rows, then the file is vacuumed. Anchors and
    /// own commands stay, without the chats they were made in.
    fn clear(&self, login: &str, factory: Option<&str>) -> Result<Removal<Cleared>, StoreFail> {
        let p = self.person(login)?;
        let mut out = p.clear(factory)?;
        let unwatched = write_shared(&self.shared, |db| {
            db.execute(
                "DELETE FROM watch WHERE key = ?1 AND (?2 IS NULL OR factory = ?2)",
                params![key_of(login), factory],
            )
        });
        if let Err(e) = unwatched {
            out.after = Some(e);
        }
        Ok(out)
    }

    /// Who has been here, as (key, login).
    fn people(&self) -> Result<Vec<(String, String)>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.prepare("SELECT key, login FROM people")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
    }
}

/// What a removal's delete of a file or folder answers: one already gone is
/// gone.
fn gone(deleted: std::io::Result<()>) -> Result<(), StoreFail> {
    match deleted {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(StoreFail::Unwritable),
        _ => Ok(()),
    }
}

/// The chats of a history: every chat, or the chats of `factory` alone.
const HISTORY: &str = "SELECT cid FROM chats WHERE ?1 IS NULL OR factory = ?1";

/// The ids of every file of a history, in order, so two reads compare.
fn every_file(db: &Connection, factory: Option<&str>) -> rusqlite::Result<Vec<String>> {
    db.prepare(&format!(
        "SELECT id FROM files WHERE cid IN ({HISTORY}) ORDER BY id"
    ))?
    .query_map([factory], |r| r.get(0))?
    .collect()
}

/// The ids of a chat's files, in order, so two reads compare, or None when
/// the chat is not `factory`'s.
fn owned_files(db: &Connection, factory: &str, cid: &str) -> rusqlite::Result<Option<Vec<String>>> {
    let owns = db
        .prepare("SELECT 1 FROM chats WHERE factory = ?1 AND cid = ?2")?
        .exists(params![factory, cid])?;
    if !owns {
        return Ok(None);
    }
    db.prepare("SELECT id FROM files WHERE cid = ?1 ORDER BY id")?
        .query_map([cid], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()
        .map(Some)
}

/// A chat's rows, and what names it by id alone.
fn delete_chat(db: &Connection, factory: &str, cid: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM chats WHERE factory = ?1 AND cid = ?2",
        params![factory, cid],
    )?;
    db.execute("DELETE FROM memory WHERE cid = ?1", [cid])?;
    db.execute("UPDATE commands SET cid = NULL WHERE cid = ?1", [cid])?;
    Ok(())
}

/// Every row of a history, of every factory or of `factory` alone,
/// counted and then deleted. A whole history also lets go of a note of a
/// chat that is no longer there.
fn delete_history(db: &Connection, factory: Option<&str>) -> rusqlite::Result<Cleared> {
    let count = |sql: &str| db.query_row(sql, [factory], |r| r.get::<_, i64>(0));
    let n = |v: i64| u64::try_from(v).unwrap_or(0);
    let mine = "(?1 IS NULL OR factory = ?1)";
    let out = Cleared {
        chats: n(count(&format!("SELECT COUNT(*) FROM chats WHERE {mine}"))?),
        drafts: n(count(&format!(
            "SELECT COUNT(*) FROM chats WHERE {mine} AND draft IS NOT NULL AND filed IS NULL"
        ))?),
        pins: n(count(&format!(
            "SELECT COUNT(*) FROM chats WHERE {mine} AND pinned_at IS NOT NULL"
        ))?),
        recent: n(count(&format!("SELECT COUNT(*) FROM recent WHERE {mine}"))?),
    };
    for sql in [
        format!("DELETE FROM records WHERE cid IN ({HISTORY})"),
        format!("DELETE FROM lines WHERE cid IN ({HISTORY})"),
        format!("DELETE FROM files WHERE cid IN ({HISTORY})"),
        format!("UPDATE commands SET cid = NULL WHERE ?1 IS NULL OR cid IN ({HISTORY})"),
        format!("DELETE FROM chats WHERE {mine}"),
        format!("DELETE FROM memory WHERE {mine}"),
        format!("DELETE FROM recent WHERE {mine}"),
    ] {
        db.execute(&sql, [factory])?;
    }
    Ok(out)
}

impl Person {
    /// One chat's rows and its files' bytes (`change_files`). Some or all
    /// of the bytes may go before a later file will not, or before its
    /// rows fail to go: the removal has failed, every row stands, and a
    /// retry takes a file already gone as gone. Bytes that no row names
    /// stay (`add_file`).
    fn remove_chat(&self, factory: &str, cid: &str) -> Result<Removal<bool>, StoreFail> {
        let (owned, ()) = self.change_files(
            // The chat is this factory's, or the removal touches nothing:
            // the bytes, the memory rows and the commands' note are named
            // by id alone, so the owning factory is asked before a single
            // one of them is taken (hard rule 3, OB-77g).
            |db| owned_files(db, factory, cid).map_err(|e| StoreFail::of(&e)),
            // A file that will not go is a removal that failed (hard rule
            // 4, OB-77g).
            |ids| {
                for id in ids.iter().flatten() {
                    gone(std::fs::remove_file(self.files.join(id)))?;
                }
                #[cfg(test)]
                self.points.bytes_gone.reach();
                Ok(())
            },
            |db, ids| match ids {
                Some(_) => delete_chat(db, factory, cid).map_err(|e| StoreFail::of_write(&e)),
                None => Ok(()),
            },
            || {},
        )?;
        let done = owned.is_some();
        // A removal of nothing has nothing to checkpoint.
        let after = done.then(|| self.write(|db| checkpoint(db)).err());
        let after = after.flatten();
        Ok(Removal { done, after })
    }

    /// The history's rows and the files' folder (`change_files`), as a
    /// chat's removal: when the folder will not go (hard rule 4, OB-77g),
    /// or its rows fail to, the clearing has failed and every row stands,
    /// some or all without their bytes. A retry takes what is already gone
    /// as gone. The lock file is not in the folder, so it stays.
    ///
    /// A clearing of one factory keeps the folder, and in it the files the
    /// rows of every other factory name; it takes every other file in it:
    /// its own chats' files, and bytes that no row names, in any factory
    /// (left by an upload whose write and take back both failed, or by a
    /// crash before its COMMIT). Such bytes belong to no chat that is
    /// there. An upload of this Obeya writes its bytes and keeps its row
    /// under the files lock this clearing holds, so none is half way while
    /// the folder is read; and the rows the check read are read again
    /// before the commit, so a row kept in between fails the clearing
    /// before a row of it goes. An older Obeya that takes no files lock is
    /// not seen, as for the whole clearing.
    ///
    /// Each entry is taken as what it is, never through a link: a folder
    /// with what is in it, a file or a link alone. A files folder that is
    /// itself a link is not followed: the clearing of one factory fails
    /// there and every row stands, while the whole clearing takes the link
    /// and not what it points at.
    fn clear(&self, factory: Option<&str>) -> Result<Removal<Cleared>, StoreFail> {
        let (_, done) = self.change_files(
            |db| {
                let mine = every_file(db, factory);
                let named = every_file(db, None);
                mine.and_then(|m| named.map(|n| (m, n)))
                    .map_err(|e| StoreFail::of_write(&e))
            },
            |(mine, named)| {
                match factory {
                    None => gone(std::fs::remove_dir_all(&self.files))?,
                    Some(_) => {
                        let kept = |id: &str| {
                            named.iter().any(|n| n == id) && !mine.iter().any(|m| m == id)
                        };
                        let entries = match std::fs::symlink_metadata(&self.files) {
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                            Ok(m) if m.is_dir() => std::fs::read_dir(&self.files)
                                .and_then(|entries| entries.collect::<std::io::Result<Vec<_>>>())
                                .map_err(|_| StoreFail::Unwritable)?,
                            _ => return Err(StoreFail::Unwritable),
                        };
                        for entry in entries {
                            if kept(&entry.file_name().to_string_lossy()) {
                                continue;
                            }
                            let path = entry.path();
                            let kind = entry.file_type().map_err(|_| StoreFail::Unwritable)?;
                            gone(if kind.is_dir() {
                                std::fs::remove_dir_all(path)
                            } else {
                                std::fs::remove_file(path)
                            })?;
                        }
                    }
                }
                #[cfg(test)]
                self.points.bytes_gone.reach();
                Ok(())
            },
            |db, _| delete_history(db, factory).map_err(|e| StoreFail::of_write(&e)),
            || {},
        )?;
        let after = self
            .write(|db| {
                db.execute_batch("VACUUM")?;
                checkpoint(db)
            })
            .err();
        Ok(Removal { done, after })
    }
}

#[cfg(test)]
mod tests;
