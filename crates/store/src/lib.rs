//! Obeya's stores. One shared database holds who has been here, which
//! person has a chat about which ticket (so a change reaches those chats)
//! and the commands people shared. Each person's chats, lines, drafts, pins,
//! anchors, recently opened tickets, own commands, uses, memory index and
//! whether the tour was offered
//! are in a database of their own, named by a hash of the login, so a
//! person's words are never in a file another person's are in, and no file
//! name shows a login.
//!
//! Every file is created mode 0600 before SQLite opens it. `secure_delete`
//! is on, so a removed line does not stay readable in the file.
//!
//! The crate root holds the stores' types, as the rest of Obeya names
//! them, and how a file is opened and brought to its schema. What each
//! part keeps, and how it is read and written, is a module of its own:
//! `shared` (the file every person shares, and the `Store` port's
//! adapter), `chats` and `lines` (a person's chats and lines), `index`
//! (memory's index), `records` (the debug records) and `person` (the rest
//! of a person's own file).

mod chats;
mod index;
mod lines;
mod person;
mod records;
mod shared;

use std::collections::HashMap;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};

// The answer types are owned by the store port (OB-77a, R2); this adapter
// names them at the crate that owns them, and so does every caller (PM
// ruling of 2026-11-28, shape B: no re-export, the import lines moved).
// OB-77f: the port's `Store` is the one store trait; what is left here is
// the adapter's own `SqliteStore` and `Person`, named by no one but it.
use obeya_port::store::{Cleared, Command, Fail as StoreFail, Removal};

const PERSON_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS chats (cid TEXT PRIMARY KEY, factory TEXT NOT NULL, helper TEXT NOT NULL,
  title TEXT, kind TEXT NOT NULL, ticket INTEGER, draft TEXT, filed INTEGER, pinned_at INTEGER,
  unread TEXT, waiting INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL, version INTEGER NOT NULL DEFAULT 1);
CREATE INDEX IF NOT EXISTS chats_factory ON chats (factory, at);
CREATE TABLE IF NOT EXISTS lines (cid TEXT NOT NULL REFERENCES chats (cid) ON DELETE CASCADE,
  seq INTEGER NOT NULL, at INTEGER NOT NULL, who TEXT NOT NULL, text TEXT NOT NULL, data TEXT,
  PRIMARY KEY (cid, seq)) WITHOUT ROWID;
CREATE VIRTUAL TABLE IF NOT EXISTS memory USING fts5 (text, factory UNINDEXED, cid UNINDEXED,
  seq UNINDEXED, at UNINDEXED, who UNINDEXED, tokenize = 'unicode61 remove_diacritics 2');
CREATE TABLE IF NOT EXISTS anchors (factory TEXT PRIMARY KEY, tasks INTEGER NOT NULL, milestones INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS recent (factory TEXT NOT NULL, issue INTEGER NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (factory, issue)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS commands (factory TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
  shared INTEGER NOT NULL, cid TEXT, at INTEGER NOT NULL, PRIMARY KEY (factory, name)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS uses (at INTEGER NOT NULL, what TEXT NOT NULL, amount INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS uses_at ON uses (at);
CREATE TABLE IF NOT EXISTS files (id TEXT PRIMARY KEY, cid TEXT NOT NULL REFERENCES chats (cid) ON DELETE CASCADE,
  name TEXT NOT NULL, kind TEXT NOT NULL, size INTEGER NOT NULL, at INTEGER NOT NULL);
";

/// The schema version of the shared file and of each person's file, kept
/// in SQLite's `user_version`. A file at a higher version was written by a
/// newer Obeya, and this one refuses it rather than guess at it.
pub const SHARED_VERSION: i64 = 1;
pub const PERSON_VERSION: i64 = 3;

/// One step forward: from version `i` to `i + 1` is `steps[i]`.
type Step = fn(&rusqlite::Transaction) -> rusqlite::Result<()>;

const PERSON_STEPS: [Step; 3] = [
    |tx| {
        tx.execute_batch(PERSON_SCHEMA)?;
        // Files from before the version was kept may lack it.
        add_column(tx, "chats", "kept", "INTEGER NOT NULL DEFAULT 0")
    },
    // When the tour was offered: once, on the person's first sign-in, in
    // any factory. One row at most.
    |tx| tx.execute_batch("CREATE TABLE IF NOT EXISTS toured (at INTEGER NOT NULL);"),
    // What a chat's debug output needs beyond its lines (D17), kept only
    // while `[obeya] experimental` is on: the ticket as the helper was given
    // it at each turn, and each press sent with its answer. A chat's rows go
    // with it.
    |tx| {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS records (cid TEXT NOT NULL REFERENCES chats (cid) ON DELETE CASCADE,
               at INTEGER NOT NULL, kind TEXT NOT NULL, data TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS records_cid ON records (cid, at);",
        )
    },
];

/// Why the stores could not be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenError {
    /// A file was written by a newer Obeya: a setting to fix, not a fault.
    pub newer: bool,
    pub why: String,
    /// The named outcome, for a person's store opened while Obeya serves.
    pub fail: StoreFail,
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

impl From<String> for OpenError {
    fn from(why: String) -> OpenError {
        OpenError {
            newer: false,
            why,
            fail: StoreFail::Unreadable,
        }
    }
}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> OpenError {
        OpenError {
            newer: false,
            why: format!("the store failed: {e}"),
            fail: StoreFail::of(&e),
        }
    }
}

/// The file key of a login: the first 32 hex digits of SHA-256 of the
/// lower-cased login.
pub fn key_of(login: &str) -> String {
    let digest = obeya_core::digest::sha256(login.to_lowercase().as_bytes());
    obeya_core::digest::hex(&digest)[..32].to_owned()
}

fn lock(m: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The named outcomes of a database error. The port's `Fail` (re-exported
/// here as `StoreFail`, OB-77a) names what a caller is told; only this
/// adapter knows rusqlite, so the words that name a database error stay
/// here, beside the connection, and not beside the port (R2).
pub trait StoreFailOf {
    /// The named outcome of a database error.
    fn of(e: &rusqlite::Error) -> StoreFail;

    /// The named outcome of a database error in a write.
    fn of_write(e: &rusqlite::Error) -> StoreFail;
}

impl StoreFailOf for StoreFail {
    fn of(e: &rusqlite::Error) -> StoreFail {
        use rusqlite::ErrorCode;
        match e.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => StoreFail::Busy,
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => StoreFail::Corrupt,
            _ => StoreFail::Unreadable,
        }
    }

    fn of_write(e: &rusqlite::Error) -> StoreFail {
        match StoreFail::of(e) {
            StoreFail::Unreadable => StoreFail::Unwritable,
            f => f,
        }
    }
}

/// A database at `path`: the file made 0600 first, then WAL, a busy wait,
/// foreign keys and secure delete, then its schema brought to `steps.len()`.
fn open(path: &Path, steps: &[Step]) -> Result<Connection, OpenError> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let db = Connection::open(path).map_err(|e| OpenError {
        why: format!("{}: {e}", path.display()),
        ..OpenError::from(e)
    })?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "foreign_keys", "ON")?;
    db.pragma_update(None, "secure_delete", "ON")?;
    let mut db = db;
    migrate(&mut db, path, steps)?;
    Ok(db)
}

/// A person's database. Its memory index deletes for real: without FTS5's
/// own secure delete, a removed line's words stay in the index's segments
/// after the row is gone (AGENTS rule 3).
fn open_person(path: &Path) -> Result<Connection, OpenError> {
    let db = open(path, &PERSON_STEPS)?;
    db.execute(
        "INSERT INTO memory (memory, rank) VALUES ('secure-delete', 1)",
        [],
    )?;
    Ok(db)
}

/// Brings a file's schema forward to `steps.len()` in one transaction, so
/// a failed step leaves the file as it was. A file at a higher version is
/// refused.
fn migrate(db: &mut Connection, path: &Path, steps: &[Step]) -> Result<(), OpenError> {
    let want = i64::try_from(steps.len()).unwrap_or(i64::MAX);
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let have: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if have > want {
        return Err(OpenError {
            newer: true,
            why: format!(
                "{}: the store is at schema {have}, newer than this Obeya's {want}; run the newer Obeya",
                path.display()
            ),
            fail: StoreFail::Unreadable,
        });
    }
    let from = usize::try_from(have.max(0)).unwrap_or(0);
    for step in &steps[from..] {
        step(&tx)?;
    }
    if have != want {
        tx.pragma_update(None, "user_version", want)?;
    }
    tx.commit()?;
    Ok(())
}

/// Adds `column` to `table` when an older file lacks it.
fn add_column(db: &Connection, table: &str, column: &str, kind: &str) -> rusqlite::Result<()> {
    let has = db
        .prepare(&format!(
            "SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"
        ))?
        .exists([column])?;
    if !has {
        db.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"))?;
    }
    Ok(())
}

fn dir(path: &Path) -> Result<(), String> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub struct SqliteStore {
    root: PathBuf,
    shared: Mutex<Connection>,
    people: Mutex<HashMap<String, Arc<Person>>>,
    /// Stamps when a person was last seen, in milliseconds.
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
}

pub struct Person {
    pub key: String,
    pub login: String,
    conn: Mutex<Connection>,
    files: PathBuf,
    root: PathBuf,
    #[cfg(test)]
    points: Points,
}

/// Where the store's own tests step into one person's calls. Each point is
/// one `Person`'s, so tests that run side by side never share one, and each
/// pause acts once.
#[cfg(test)]
#[derive(Default)]
struct Points {
    /// `add_file` is about to take the lock.
    locking: Pause,
    /// A removal's bytes are gone.
    bytes_gone: Pause,
    /// `add_file`'s bytes are written, and its transaction is open.
    bytes_written: Pause,
    /// `add_file` is about to delete the file it made.
    taking_back: Pause,
    /// `add_file`'s write fails after its first byte.
    cut_write: AtomicBool,
    /// SQLite refuses the next COMMIT that follows a file step.
    refuse_commit: AtomicBool,
    /// While set, SQLite refuses what is sent for a ROLLBACK.
    refuse_rollback: AtomicBool,
}

#[cfg(test)]
impl Points {
    fn writing(&self, f: &mut std::fs::File, bytes: &[u8]) -> std::io::Result<()> {
        if self.cut_write.swap(false, Ordering::SeqCst) {
            std::io::Write::write_all(f, &bytes[..1])?;
            return Err(std::io::ErrorKind::StorageFull.into());
        }
        Ok(())
    }

    /// A row with no chat, its check put off until the COMMIT, which SQLite
    /// itself then refuses.
    fn committing(&self, db: &Connection) -> rusqlite::Result<()> {
        if self.refuse_commit.swap(false, Ordering::SeqCst) {
            db.execute_batch(
                "PRAGMA defer_foreign_keys = ON;
                 INSERT INTO records (cid, at, kind, data) VALUES ('no chat', 0, '', '');",
            )?;
        }
        Ok(())
    }

    /// What is sent for `sql`, a ROLLBACK: a savepoint that is not there,
    /// which SQLite refuses with the transaction still open, or `sql`.
    fn rolling_back<'a>(&self, sql: &'a str) -> &'a str {
        if self.refuse_rollback.load(Ordering::SeqCst) {
            "ROLLBACK TO no_such_savepoint"
        } else {
            sql
        }
    }
}

/// What a test has a call do when it gets here: by default, nothing.
#[cfg(test)]
#[derive(Default)]
struct Pause(Mutex<Option<Box<dyn FnOnce() + Send>>>);

#[cfg(test)]
impl Pause {
    fn set(&self, f: impl FnOnce() + Send + 'static) {
        *self.0.lock().unwrap() = Some(Box::new(f));
    }

    fn reach(&self) {
        let f = self.0.lock().unwrap().take();
        if let Some(f) = f {
            f();
        }
    }
}

fn i(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl Person {
    /// The person's connection, with nothing open on it. A transaction can
    /// be left open by a call whose COMMIT and ROLLBACK both failed. The
    /// next call would read what is in it, or write into it, answer success
    /// and lose the write with it. So it is rolled back first, and None
    /// says it could not be: the call fails before it does anything (hard
    /// rule 4).
    fn conn(&self) -> Option<MutexGuard<'_, Connection>> {
        let db = lock(&self.conn);
        self.rolled_back(&db).then_some(db)
    }

    /// Rolls back a transaction that is open, and says whether the
    /// connection is now out of one. The connection is asked, whatever the
    /// ROLLBACK answered.
    fn rolled_back(&self, db: &Connection) -> bool {
        if !db.is_autocommit() {
            let sql = "ROLLBACK";
            #[cfg(test)]
            let sql = self.points.rolling_back(sql);
            let _ = db.execute_batch(sql);
        }
        db.is_autocommit()
    }

    /// A write to the person's database, one statement or transaction, its
    /// failure named. The memory index lives here too. It stays inside the
    /// store: everything else asks by method.
    fn write<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, StoreFail> {
        let mut db = self.conn().ok_or(StoreFail::Unwritable)?;
        f(&mut db).map_err(|e| StoreFail::of_write(&e))
    }

    /// A write whose rows and files change together, all of it under the
    /// person's lock and SQLite's write lock: `rows` in one IMMEDIATE
    /// transaction, then `files`, then the COMMIT. It starts, as every
    /// write does, only with nothing open on the connection (`conn`). Every
    /// statement of `rows` has run before a file changes, so one that
    /// fails, or a busy database, leaves the files as they were. When
    /// `files` fails, the rows roll back, and what it already did to the
    /// files is its own to undo. Until this returns, no other call here
    /// reads or writes the person's database.
    ///
    /// When the COMMIT fails, `files` has already changed the disk, and
    /// `undo` may put that right. It runs only once the connection is out
    /// of the transaction: a COMMIT that SQLite refuses can leave it open,
    /// so it is rolled back first. If that rollback fails too, the call
    /// still fails and `undo` does not run, so an upload's bytes stay. A
    /// removal has no undo: its rows stand, and its bytes are gone.
    /// Dropping the transaction then tries the rollback once more. If it is
    /// still open after that, SQLite's write lock stays held, so another
    /// process cannot write. The next call here tries the rollback again
    /// before its own work, and fails while it cannot be done.
    ///
    /// The disk and SQLite have no shared commit. A crash after the files
    /// changed and before the COMMIT leaves an upload's bytes with no row,
    /// or a removal's rows with some or all of their bytes gone. A panic in
    /// `files` is like a crash, and leaves the same: `undo` does not run,
    /// and the transaction rolls back as it is dropped. An older Obeya that
    /// shares the store does not change its files under this lock, so
    /// nothing here holds against its calls.
    fn write_with_files<T>(
        &self,
        rows: impl FnOnce(&Connection) -> Result<T, StoreFail>,
        files: impl FnOnce(&T) -> Result<(), StoreFail>,
        undo: impl FnOnce(),
    ) -> Result<T, StoreFail> {
        self.write(|db| {
            // Dropped with the transaction open, it tries to roll back.
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let done = rows(&tx).and_then(|out| files(&out).map(|()| out));
            if done.is_err() {
                return Ok(done);
            }
            #[cfg(test)]
            self.points.committing(&tx)?;
            // Not `tx.commit()`, which rolls back a failed COMMIT as it
            // drops and does not say whether that worked.
            if let Err(e) = tx.execute_batch("COMMIT") {
                if self.rolled_back(&tx) {
                    undo();
                }
                return Err(e);
            }
            Ok(done)
        })?
    }

    /// A read of the person's database, its failure named, so a caller can
    /// tell a failure from an empty answer.
    fn read<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, StoreFail> {
        let mut db = self.conn().ok_or(StoreFail::Unreadable)?;
        f(&mut db).map_err(|e| StoreFail::of(&e))
    }

    /// Whether this connection deletes for real and holds foreign keys, as
    /// (secure delete, foreign keys): both are set per connection, so only
    /// the store can say.
    pub fn safeguards(&self) -> Result<(bool, bool), StoreFail> {
        self.read(|db| {
            let on = |p: &str| db.query_row(&format!("PRAGMA {p}"), [], |r| r.get::<_, i64>(0));
            Ok((on("secure_delete")? == 1, on("foreign_keys")? == 1))
        })
    }

    /// Where the person's other files live (attachments, a vipune store).
    pub fn root(&self) -> &Path {
        &self.root
    }
}
