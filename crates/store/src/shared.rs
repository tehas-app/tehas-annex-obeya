//! The file every person shares: who has been here, which chat is about
//! which ticket, and the commands people shared. `SqliteStore` answers the
//! `Store` port over it and each person's own file, and a removal ends
//! here, in the watch rows, after the person's own rows are gone.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use obeya_port::store::{Account, Against, Kept, Known};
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

pub(crate) const SHARED_STEPS: [Step; 2] = [
    |tx| tx.execute_batch(SHARED_SCHEMA),
    // Whose file is whose: the account a file belongs to, a pair of its code
    // host and its id there, in one row at most, and `met`, the login that
    // the account was first met under. A shared command goes by
    // its author's file, and the login is what it shows. `given_up` holds
    // the files their person gave up for another; `copied`, when the copy
    // from before this step was made, is `Copy`'s. `begun` is empty until
    // the first sign-in with an account, which writes its one row there.
    |tx| {
        tx.execute_batch(
            "ALTER TABLE people ADD COLUMN host TEXT;
             ALTER TABLE people ADD COLUMN account TEXT;
             ALTER TABLE people ADD COLUMN met TEXT;
             CREATE UNIQUE INDEX people_account ON people (host, account);
             CREATE TABLE given_up (key TEXT PRIMARY KEY, instead TEXT NOT NULL,
               done INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS copied (at INTEGER NOT NULL);
             CREATE TABLE begun (day INTEGER NOT NULL, last INTEGER NOT NULL,
               held INTEGER NOT NULL, over INTEGER NOT NULL DEFAULT 0);
             ALTER TABLE commands RENAME TO commands_1;
             CREATE TABLE commands (factory TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
               key TEXT NOT NULL, by TEXT NOT NULL, cid TEXT, at INTEGER NOT NULL,
               PRIMARY KEY (factory, name, key)) WITHOUT ROWID;",
        )?;
        let mut old = tx.prepare("SELECT factory, name, text, by, at FROM commands_1")?;
        let mut rows = old.query([])?;
        while let Some(r) = rows.next()? {
            let by: String = r.get(3)?;
            // Two rows of one login in two spellings are one person's: the
            // newer stays.
            tx.execute(
                "INSERT INTO commands (factory, name, text, key, by, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (factory, name, key) DO UPDATE
                 SET text = excluded.text, by = excluded.by, at = excluded.at
                 WHERE excluded.at > commands.at",
                params![
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    key_of(&by),
                    by,
                    r.get::<_, i64>(4)?
                ],
            )?;
        }
        drop(rows);
        drop(old);
        tx.execute_batch("DROP TABLE commands_1;")
    },
];

/// A read of the shared file, its failure named.
pub(crate) fn read_shared<T>(
    m: &Mutex<Connection>,
    f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> Result<T, StoreFail> {
    f(&lock(m)).map_err(|e| StoreFail::of(&e))
}

/// A write to the shared file, its failure named.
pub(crate) fn write_shared(
    m: &Mutex<Connection>,
    f: impl FnOnce(&Connection) -> rusqlite::Result<usize>,
) -> Result<usize, StoreFail> {
    f(&lock(m)).map_err(|e| StoreFail::of_write(&e))
}

/// Writes the log back into the file and empties it, so words just removed
/// are not left readable in the write-ahead log.
pub(crate) fn checkpoint(db: &Connection) -> rusqlite::Result<()> {
    db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
}

/// [`checkpoint`] of the shared file, a failure when another connection's
/// read kept the log from being emptied.
fn emptied(db: &Connection) -> Result<(), StoreFail> {
    let busy = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
        r.get::<_, i64>(0)
    });
    match busy {
        Ok(0) => Ok(()),
        Ok(_) => Err(StoreFail::Busy),
        Err(e) => Err(StoreFail::of_write(&e)),
    }
}

impl SqliteStore {
    /// The store of `owner`, opened on first use. Only the adapter names
    /// this: the port answers it as its `own`, which says whether the
    /// person's store opens and keeps nothing of the file in hand
    /// (OB-77f, R2).
    pub fn person(&self, owner: &Owner) -> Result<Arc<Person>, StoreFail> {
        if let Some(p) = self.open_file_of(owner) {
            return Ok(p);
        }
        debug_assert!(!ForAll::is_held(), "everybody waits for one person's file");
        let one = {
            let mut opening = self.opening.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(opening.entry(owner.key().to_owned()).or_default())
        };
        let _one = one.lock().unwrap_or_else(|e| e.into_inner());
        let p = match self.open_file_of(owner) {
            Some(p) => Ok(p),
            None => self.file_of(owner).and_then(|p| self.keep_open(p)),
        };
        let mut opening = self.opening.lock().unwrap_or_else(|e| e.into_inner());
        opening.remove(owner.key());
        p
    }

    /// The store of `owner`, if it is open.
    pub(crate) fn open_file_of(&self, owner: &Owner) -> Option<Arc<Person>> {
        let people = self.people.lock().unwrap_or_else(|e| e.into_inner());
        people.get(owner.key()).map(Arc::clone)
    }

    /// [`SqliteStore::person`], opened only while `until` is not over.
    pub(crate) fn person_by(
        &self,
        owner: &Owner,
        until: Instant,
    ) -> Result<Arc<Person>, StoreFail> {
        match self.open_file_of(owner) {
            Some(p) => Ok(p),
            None if until <= Instant::now() => Err(StoreFail::Busy),
            None => self.person(owner),
        }
    }

    /// Notes the person of `p`, just opened, and keeps it: one for each file,
    /// whoever else opened it.
    pub(crate) fn keep_open(&self, p: Person) -> Result<Arc<Person>, StoreFail> {
        let key = p.owner.key().to_owned();
        // Held over the note: a file that is given up after it is taken out
        // of here again (`taken_over`).
        let mut people = self.people.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = people.get(&key) {
            return Ok(Arc::clone(p));
        }
        // A file that was given up gets no row again.
        let noted = write_shared(&self.shared, |db| {
            db.execute(
                "INSERT INTO people (key, login, seen)
                 SELECT ?1, ?2, ?3 WHERE NOT EXISTS (SELECT 1 FROM given_up WHERE key = ?1)
                 ON CONFLICT (key) DO UPDATE SET seen = excluded.seen",
                params![key, p.owner.login(), (self.clock)()],
            )
        })?;
        if noted == 0 {
            return Err(StoreFail::Unreadable);
        }
        let p = Arc::new(p);
        people.insert(key, Arc::clone(&p));
        Ok(p)
    }

    /// The file of `owner`, opened, whatever the shared file says of it.
    pub(crate) fn file_of(&self, owner: &Owner) -> Result<Person, StoreFail> {
        let root = self.root.join("people").join(owner.key());
        let path = root.with_extension("db");
        let conn = open_person(&path).map_err(|e| e.fail)?;
        Ok(Person {
            owner: owner.clone(),
            conn: Mutex::new(conn),
            files: root.join("files"),
            files_lock: path.with_extension("files-lock"),
            root,
            given_up: AtomicBool::new(false),
            #[cfg(test)]
            points: Points::default(),
        })
    }

    /// The stores under `root`, made 0700. Every file is brought to this
    /// Obeya's schema now, so a store a newer Obeya wrote stops it before it
    /// serves a page, not on some person's first visit. Before the shared
    /// file's schema is raised a copy of it is made and checked; without
    /// one nothing is raised and nothing opens. `clock` gives the time in
    /// milliseconds.
    pub fn open(
        root: &Path,
        clock: impl Fn() -> i64 + Send + Sync + 'static,
    ) -> Result<SqliteStore, OpenError> {
        dir(root)?;
        let path = root.join("obeya.db");
        let copy = copy::Copy::beside(&path);
        copy.is_not_alone()?;
        let people = root.join("people");
        dir(&people)?;
        let mut notes = Vec::new();
        let shared = open(&path, &SHARED_STEPS, |db, have| {
            notes.extend(copy.make(db, have, clock())?);
            accounts::mark::note_waiting(db, &people)
        })?;
        // An Obeya before 0.6.4 kept the chat a shared command was made in
        // beside it. Nothing reads it now, and no file every person shares
        // keeps it (D21). The column stays, so an older Obeya can still
        // open the file.
        shared.execute("UPDATE commands SET cid = NULL WHERE cid IS NOT NULL", [])?;
        let now = clock();
        let made = copy.at(&shared)?;
        let did = copy.at_start(&shared, now)?;
        let copy_went = made.filter(|_| did.contains(&Note::Removed));
        let copy_went = copy_went.map(|made| copy::Went { made, now });
        notes.extend(did);
        let (held, marks) = SqliteStore::read_through(&people, &shared).map_err(|mut e| {
            // The copy is made once, so the next start does not say it.
            for made in notes.iter().filter(|n| matches!(n, Note::Made { .. })) {
                e.why = format!("{}; {made}", e.why);
            }
            e
        })?;
        if held > 0 {
            notes.push(Note::Held(held));
        }
        let shared = Mutex::new(shared);
        let shut = accounts::mark::settle(&shared, &marks, now).map_err(|fail| OpenError {
            newer: false,
            why: format!("the store failed: {fail}"),
            fail,
        })?;
        if shut > 0 {
            notes.push(Note::Shut(shut));
        }
        Ok(SqliteStore {
            root: root.to_owned(),
            shared: Arc::new(shared),
            marks: Mutex::new(marks),
            said: Mutex::default(),
            people: Mutex::new(HashMap::new()),
            clock: Box::new(clock),
            giving: Mutex::new(()),
            opening: Mutex::default(),
            copy: Arc::new(copy),
            to_log: Mutex::default(),
            notes,
            copy_went,
        })
    }

    /// Opens every person's file once, and counts the ones that were given up
    /// and hold something. What the files say of whose they are goes with it.
    fn read_through(
        people: &Path,
        shared: &Connection,
    ) -> Result<(usize, accounts::mark::Marks), OpenError> {
        let mut marks = HashMap::new();
        let files = std::fs::read_dir(people).map_err(|e| format!("{}: {e}", people.display()))?;
        for f in files {
            let path = f.map_err(|e| format!("{}: {e}", people.display()))?.path();
            if let Some(key) = accounts::mark::key_at(&path) {
                let mark = accounts::mark::mark_in(&open_person(&path)?);
                marks.extend(mark.map(|mark| (key.to_owned(), mark)));
            }
        }
        let mut held = 0;
        for key in accounts::not_done(shared)? {
            let path = people.join(key).with_extension("db");
            if path.is_file() && !accounts::holds_nothing(&open_person(&path)?)? {
                held += 1;
            }
        }
        Ok((held, marks))
    }

    /// When the copy that this start removed was made, and what the clock
    /// showed: whoever keeps the machine sees there whether it was right.
    pub fn copy_went(&self) -> Option<Went> {
        self.copy_went
    }

    /// The start's notes as its log says them, a line each.
    pub fn said(&self) -> Vec<String> {
        let line = |note: &Note| match (note, self.copy_went) {
            (Note::Removed, Some(went)) => went.to_string(),
            _ => note.to_string(),
        };
        self.notes.iter().map(line).collect()
    }

    /// What the start did with the copy from before the last change of the
    /// shared file, for the log.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// After `n` rows of `owner`'s went from the shared file: takes what it
    /// no longer holds out of its log and out of the copy from before, and
    /// fails for what is left of `owner`'s. Whoever took some out waits for
    /// the look through the copy, for its bound at most, and holds the shared
    /// file for nobody meanwhile. Where none went, nobody waits for what
    /// others left, nor for the copy.
    fn left_nowhere_after(&self, owner: &Owner, n: usize) -> Result<(), StoreFail> {
        let logged = emptied(&lock(&self.shared));
        let now = (self.clock)();
        match self.copy.left_of(&self.shared, owner.key(), now, n > 0)? {
            Some(_) => Err(StoreFail::Unwritable),
            None => logged,
        }
    }

    /// The factories the person has a watch row in.
    pub(crate) fn watched_in(&self, owner: &Owner) -> Result<Vec<String>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.prepare("SELECT DISTINCT factory FROM watch WHERE key = ?1")?
                .query_map([owner.key()], |r| r.get(0))?
                .collect()
        })
    }

    fn unwatch(&self, owner: &Owner, cid: &str) -> Result<usize, StoreFail> {
        self.takes_out(owner, |db| {
            db.execute(
                "DELETE FROM watch WHERE key = ?1 AND cid = ?2",
                params![owner.key(), cid],
            )
        })
    }

    /// A write to the shared file that takes rows of `owner`'s out of it: how
    /// many. What it took is known to be in the copy from then on.
    fn takes_out(
        &self,
        owner: &Owner,
        f: impl FnOnce(&Connection) -> rusqlite::Result<usize>,
    ) -> Result<usize, StoreFail> {
        write_shared(&self.shared, |db| {
            let n = f(db)?;
            if n > 0 {
                self.copy.has_more_of(owner.key());
            }
            Ok(n)
        })
    }
}

/// The shared part answers its port (OB-77f, R2), and the whole `Store`
/// with it: the five parts are answered by the crate's modules beside it,
/// and `own` is the opening of a person's file, named only through the
/// port's outcome.
impl obeya_port::store::Store for SqliteStore {
    fn own(&self, owner: &Owner) -> Result<(), StoreFail> {
        self.person(owner).map(drop)
    }
}

impl obeya_port::store::Shared for SqliteStore {
    /// A login opens the file its name hashes to, in any case of letters,
    /// unless a file of that login belongs to an account.
    fn owner(&self, login: &str) -> Result<Owner, StoreFail> {
        let is_named = self.marks().contains_key(&key_of(login));
        if is_named || read_shared(&self.shared, |db| accounts::is_numbered(db, login))? {
            return Err(StoreFail::Unreadable);
        }
        Ok(Owner::new(key_of(login), login.to_lowercase()))
    }

    fn known(&self, login: &str, account: Option<&Account>) -> Result<Known, StoreFail> {
        self.known_of(login, account)
    }

    fn sign_in(&self, login: &str, account: &Account) -> Result<Owner, StoreFail> {
        self.signed_in(login, account)
    }

    fn take_over(
        &self,
        earlier: &Owner,
        login: &str,
        account: &Account,
    ) -> Result<Option<Owner>, StoreFail> {
        self.taken_over(earlier, login, account, Instant::now() + FILES_WAIT)
    }

    fn ready(
        &self,
        login: &str,
        account: Option<&Account>,
        earlier: Option<&Owner>,
        until: Instant,
    ) -> Result<Known, StoreFail> {
        self.made_ready(login, account, earlier, until)
    }

    fn known_now(
        &self,
        login: &str,
        account: Option<&Account>,
        before: &Known,
    ) -> Result<Known, StoreFail> {
        let (mut known, shares_nothing) = self.shared_known(login, account)?;
        // `before` is of the file that was theirs then, and of no other.
        known.is_own_empty = shares_nothing && before.is_own_empty && before.own == known.own;
        Ok(known)
    }

    fn against(&self, login: &str, account: Option<&Account>) -> Result<Against, StoreFail> {
        self.stands_against(login, account)
    }

    fn to_log(&self) -> Vec<String> {
        let mut all = std::mem::take(&mut *self.to_log.lock().unwrap_or_else(|e| e.into_inner()));
        all.extend(self.copy.to_log());
        all
    }

    fn days_pass(&self) {
        self.copy.days_pass(&self.shared, (self.clock)());
    }

    fn no_longer_opens(&self, owner: &Owner) -> Result<Option<i64>, StoreFail> {
        self.said_to(owner)
    }

    fn sign_in_now(&self, login: &str, account: &Account) -> Result<Owner, StoreFail> {
        self.noted_as(login, account)
    }

    fn take_over_now(
        &self,
        earlier: &Owner,
        login: &str,
        account: &Account,
    ) -> Result<Option<Owner>, StoreFail> {
        self.taken_over(earlier, login, account, Instant::now())
    }

    fn about(&self, owner: &Owner, until: Instant) -> Result<Vec<String>, StoreFail> {
        self.things_in(owner, until)
    }

    fn left_in_copy(&self) -> Result<Option<i64>, StoreFail> {
        self.copy.left(&lock(&self.shared))
    }

    fn left_in_copy_of(&self, owner: &Owner) -> Result<Option<Kept>, StoreFail> {
        self.copy
            .left_of(&self.shared, owner.key(), (self.clock)(), false)
    }

    /// The person of a file key, when they have been here.
    fn owner_of(&self, key: &str) -> Result<Option<Owner>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.query_row("SELECT login FROM people WHERE key = ?1", [key], |r| {
                Ok(Owner::new(key, r.get::<_, String>(0)?))
            })
            .optional()
        })
    }

    fn watch(&self, owner: &Owner, factory: &str, issue: u64, cid: &str) -> Result<(), StoreFail> {
        let mut is_given_up = false;
        write_shared(&self.shared, |db| {
            let kept = db.execute(
                "INSERT OR IGNORE INTO watch (key, factory, issue, cid)
                 SELECT ?1, ?2, ?3, ?4 WHERE NOT EXISTS (SELECT 1 FROM given_up WHERE key = ?1)",
                params![owner.key(), factory, i(issue), cid],
            )?;
            // A file that was given up stays so, so asking after is enough.
            is_given_up = kept == 0
                && db
                    .prepare("SELECT 1 FROM given_up WHERE key = ?1")?
                    .exists([owner.key()])?;
            Ok(kept)
        })?;
        if is_given_up {
            return Err(StoreFail::Unwritable);
        }
        Ok(())
    }

    /// The chats about `issue`: (file key, chat id).
    fn watchers(&self, factory: &str, issue: u64) -> Result<Vec<(String, String)>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.prepare("SELECT key, cid FROM watch WHERE factory = ?1 AND issue = ?2")?
                .query_map(params![factory, i(issue)], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
    }

    /// The tickets `owner` has a chat about in `factory`.
    fn watched(&self, owner: &Owner, factory: &str) -> Result<BTreeSet<u64>, StoreFail> {
        let issues: Vec<i64> = read_shared(&self.shared, |db| {
            db.prepare("SELECT issue FROM watch WHERE key = ?1 AND factory = ?2")?
                .query_map(params![owner.key(), factory], |r| r.get::<_, i64>(0))?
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
                .query_map([factory], shared_command)?
                .collect()
        })
    }

    fn others_commands(&self, owner: &Owner, factory: &str) -> Result<Vec<Command>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.prepare(
                "SELECT name, text, by FROM commands WHERE factory = ?1 AND key <> ?2 ORDER BY at",
            )?
            .query_map(params![factory, owner.key()], shared_command)?
            .collect()
        })
    }

    /// Shares a command, or stops sharing it when `text` is None. The chat
    /// it was made in stays the author's own, so it is not kept here. A text
    /// that is no longer shared goes out of the file's log and the copy from
    /// before too: while it cannot, the call fails, and one made again
    /// finishes.
    fn share_command(
        &self,
        factory: &str,
        name: &str,
        by: &Owner,
        text: Option<&str>,
        at: i64,
    ) -> Result<(), StoreFail> {
        let shared = |db: &Connection| {
            db.query_row(
                "SELECT text FROM commands WHERE factory = ?1 AND name = ?2 AND key = ?3",
                params![factory, name, by.key()],
                |r| r.get::<_, String>(0),
            )
            .optional()
        };
        let mut was = None;
        // Whether the text that was shared is no longer.
        let goes = |was: &Option<String>| was.as_deref().is_some_and(|was| text != Some(was));
        let kept = write_shared(&self.shared, |db| {
            was = shared(db)?;
            let kept = match text {
                Some(text) => db.execute(
                    "INSERT INTO commands (factory, name, text, key, by, at)
                     SELECT ?1, ?2, ?3, ?4, ?5, ?6
                     WHERE NOT EXISTS (SELECT 1 FROM given_up WHERE key = ?4)
                     ON CONFLICT (factory, name, key) DO UPDATE
                     SET text = excluded.text, by = excluded.by",
                    params![factory, name, text, by.key(), by.login(), at],
                ),
                None => db.execute(
                    "DELETE FROM commands WHERE factory = ?1 AND name = ?2 AND key = ?3",
                    params![factory, name, by.key()],
                ),
            }?;
            if kept > 0 && goes(&was) {
                self.copy.has_more_of(by.key());
            }
            Ok(kept)
        })?;
        match text {
            Some(_) if kept == 0 => Err(StoreFail::Unwritable),
            // A first sharing takes no text away.
            Some(_) if was.is_none() => Ok(()),
            // The same text again takes none either: what an earlier call
            // may have left is all there is to it.
            _ => self.left_nowhere_after(by, usize::from(goes(&was))),
        }
    }

    /// Removes one chat of `owner` and everything of it: lines, memory
    /// rows, files, pin, draft, the commands' note of it, then its watch
    /// rows. False when it is not theirs.
    fn remove_chat(
        &self,
        owner: &Owner,
        factory: &str,
        cid: &str,
    ) -> Result<Removal<bool>, StoreFail> {
        let p = self.person(owner)?;
        let mut out = p.remove_chat(factory, cid)?;
        // Stale watch rows matter more than a checkpoint, so they are said.
        if out.done
            && let Err(e) = self
                .unwatch(owner, cid)
                .and_then(|n| self.left_nowhere_after(owner, n))
        {
            out.after = Some(e);
        }
        Ok(out)
    }

    /// Clears `owner`'s history in every factory, or in `factories` alone:
    /// chats, lines, drafts, pins, recently opened tickets, files and
    /// memory, then the watch rows, then the file is vacuumed. Anchors and
    /// own commands stay, without the chats they were made in.
    fn clear(
        &self,
        owner: &Owner,
        factories: Option<&[&str]>,
    ) -> Result<Removal<Cleared>, StoreFail> {
        let p = self.person(owner)?;
        let mut out = p.clear(factories)?;
        let unwatched = self.takes_out(owner, |db| {
            db.execute(
                &format!("DELETE FROM watch WHERE {OF} AND key = ?2"),
                params![named(factories), owner.key()],
            )
        });
        if let Err(e) = unwatched.and_then(|n| self.left_nowhere_after(owner, n)) {
            out.after = Some(e);
        }
        Ok(out)
    }

    /// Who has been here.
    fn people(&self) -> Result<Vec<Owner>, StoreFail> {
        read_shared(&self.shared, |db| {
            db.prepare("SELECT key, login FROM people")?
                .query_map([], |r| {
                    Ok(Owner::new(r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect()
        })
    }
}

/// A command somebody shared, as a row of the shared file has it.
fn shared_command(r: &rusqlite::Row) -> rusqlite::Result<Command> {
    Ok(Command {
        name: r.get(0)?,
        text: r.get(1)?,
        by: Some(r.get(2)?),
        cid: None,
        shared: true,
        builtin: false,
    })
}

/// What a removal's delete of a file or folder answers: one already gone is
/// gone.
fn gone(deleted: std::io::Result<()>) -> Result<(), StoreFail> {
    match deleted {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(StoreFail::Unwritable),
        _ => Ok(()),
    }
}

/// The rows of the factories in `?1`, a JSON list of their names
/// ([`named`]), or every row when it is NULL.
pub(crate) const OF: &str = "(?1 IS NULL OR factory IN (SELECT value FROM json_each(?1)))";

/// The factories of a clearing, as [`OF`] reads them.
pub(crate) fn named(factories: Option<&[&str]>) -> Option<String> {
    factories.map(|f| serde_json::json!(f).to_string())
}

/// The ids of every file of a history, in order, so two reads compare.
fn every_file(db: &Connection, factories: Option<&[&str]>) -> rusqlite::Result<Vec<String>> {
    db.prepare(&format!(
        "SELECT id FROM files WHERE cid IN (SELECT cid FROM chats WHERE {OF}) ORDER BY id"
    ))?
    .query_map([named(factories)], |r| r.get(0))?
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

/// Every row of a history, of every factory or of `factories` alone,
/// counted and then deleted. A whole history also lets go of a note of a
/// chat that is no longer there.
fn delete_history(db: &Connection, factories: Option<&[&str]>) -> rusqlite::Result<Cleared> {
    let of = named(factories);
    let count = |sql: &str| db.query_row(sql, [&of], |r| r.get::<_, i64>(0));
    let n = |v: i64| u64::try_from(v).unwrap_or(0);
    let out = Cleared {
        chats: n(count(&format!("SELECT COUNT(*) FROM chats WHERE {OF}"))?),
        drafts: n(count(&format!(
            "SELECT COUNT(*) FROM chats WHERE {OF} AND draft IS NOT NULL AND filed IS NULL"
        ))?),
        pins: n(count(&format!(
            "SELECT COUNT(*) FROM chats WHERE {OF} AND pinned_at IS NOT NULL"
        ))?),
        recent: n(count(&format!("SELECT COUNT(*) FROM recent WHERE {OF}"))?),
    };
    for sql in [
        format!("DELETE FROM records WHERE cid IN (SELECT cid FROM chats WHERE {OF})"),
        format!("DELETE FROM lines WHERE cid IN (SELECT cid FROM chats WHERE {OF})"),
        format!("DELETE FROM files WHERE cid IN (SELECT cid FROM chats WHERE {OF})"),
        format!(
            "UPDATE commands SET cid = NULL WHERE ?1 IS NULL OR cid IN (SELECT cid FROM chats WHERE {OF})"
        ),
        format!("DELETE FROM chats WHERE {OF}"),
        format!("DELETE FROM memory WHERE {OF}"),
        format!("DELETE FROM recent WHERE {OF}"),
    ] {
        db.execute(&sql, [&of])?;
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
        let after = done.then(|| self.tidy(checkpoint).err());
        let after = after.flatten();
        Ok(Removal { done, after })
    }

    /// The history's rows and the files' folder (`change_files`), as a
    /// chat's removal: when the folder will not go (hard rule 4, OB-77g),
    /// or its rows fail to, the clearing has failed and every row stands,
    /// some or all without their bytes. A retry takes what is already gone
    /// as gone. The lock file is not in the folder, so it stays.
    ///
    /// A clearing of named factories keeps the folder, and in it the files the
    /// rows of every other factory name; it takes every other file in it:
    /// its own chats' files, and bytes that no row names, in any factory
    /// (left by an upload whose write and take back both failed, or by a
    /// crash before its COMMIT). Such bytes belong to no chat that is
    /// there. An upload of this Obeya writes its bytes and keeps its row
    /// under the files lock this clearing holds, so none is half way while
    /// the folder is read; and the rows the check read are read again
    /// before the commit, so a row kept in between fails the clearing
    /// before a row of it goes. An older Obeya that takes no files lock is
    /// not seen, as for one that names none.
    ///
    /// Each entry is taken as what it is, never through a link: a folder
    /// with what is in it, a file or a link alone. A files folder that is
    /// itself a link is not followed: a clearing of named factories fails
    /// there and every row stands, while one that names none takes the link
    /// and not what it points at.
    fn clear(&self, factories: Option<&[&str]>) -> Result<Removal<Cleared>, StoreFail> {
        let (_, done) = self.change_files(
            |db| {
                let mine = every_file(db, factories);
                let named = every_file(db, None);
                mine.and_then(|m| named.map(|n| (m, n)))
                    .map_err(|e| StoreFail::of_write(&e))
            },
            |(mine, named)| {
                match factories {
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
            |db, _| delete_history(db, factories).map_err(|e| StoreFail::of_write(&e)),
            || {},
        )?;
        let after = self
            .tidy(|db| {
                db.execute_batch("VACUUM")?;
                checkpoint(db)
            })
            .err();
        Ok(Removal { done, after })
    }
}

#[cfg(test)]
mod tests;
