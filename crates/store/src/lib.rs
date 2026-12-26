//! Obeya's stores. One shared database holds who has been here, which
//! person has a chat about which ticket (so a change reaches those chats)
//! and the commands people shared. Each person's chats, lines, drafts, pins,
//! anchors, recently opened tickets, own commands, uses, memory index and
//! whether the tour was offered
//! are in a database of their own, named by a key: a hash of the account at
//! the code host, or of the login where the file is from before accounts
//! were kept or industry names none. So a person's words are never in a file
//! another person's are in, and no file name shows a login.
//!
//! Every file is created mode 0600 before SQLite opens it. `secure_delete`
//! is on, so a removed line does not stay readable in the file.
//!
//! The crate root holds the stores' types, as the rest of Obeya names
//! them, and how a file is opened and brought to its schema. What each
//! part keeps, and how it is read and written, is a module of its own:
//! `shared` (the file every person shares, and the `Store` port's
//! adapter), `accounts` (whose file is whose), `copy` (the copy of the
//! shared file from before its last change), `chats` and `lines` (a
//! person's chats and lines), `index` (memory's index), `records` (the
//! debug records) and `person` (the rest of a person's own file).

mod accounts;
mod chats;
mod copy;
mod index;
mod lines;
mod person;
mod records;
mod shared;

use std::collections::{BTreeSet, HashMap};
use std::fs::TryLockError;
use std::os::unix::fs::{
    DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _, PermissionsExt as _,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rusqlite::{Connection, TransactionBehavior};

// The answer types are owned by the store port (OB-77a, R2); this adapter
// names them at the crate that owns them, and so does every caller (PM
// ruling of 2026-11-28, shape B: no re-export, the import lines moved).
// OB-77f: the port's `Store` is the one store trait; what is left here is
// the adapter's own `SqliteStore` and `Person`, named by no one but it.
use obeya_port::store::{Cleared, Command, Fail as StoreFail, ForAll, Owner, Removal};

pub use accounts::OPEN_DAYS;
pub use accounts::by_hand::{Here, No, Older, Stopped, serves};
pub use copy::{Note, Went};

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
pub const SHARED_VERSION: i64 = 2;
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

/// How long a call waits for a person's files lock, then answers Busy: as
/// long as SQLite waits for its own lock. A judgement, not a measurement.
const FILES_WAIT: Duration = Duration::from_secs(5);

/// How often a call that waits for the files lock tries it again.
const FILES_TRY: Duration = Duration::from_millis(10);

/// How long a call waits for another process that writes the same file.
const OTHERS_WAIT: Duration = Duration::from_secs(5);

/// A person's connection held for a call that sets how long it waits.
struct Held<'a>(MutexGuard<'a, Connection>);

impl std::ops::Deref for Held<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.0
    }
}

impl std::ops::DerefMut for Held<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.0
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let _ = self.0.busy_timeout(OTHERS_WAIT);
    }
}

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
/// lower-cased login. A file without an account always has this key.
pub fn key_of(login: &str) -> String {
    hashed(&login.to_lowercase())
}

/// The first 32 hex digits of SHA-256 of `text`.
fn hashed(text: &str) -> String {
    let digest = obeya_core::digest::sha256(text.as_bytes());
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
/// foreign keys and secure delete, then its schema brought to `steps.len()`,
/// with `before` as [`migrate`] calls it.
fn open(
    path: &Path,
    steps: &[Step],
    before: impl FnOnce(&Connection, i64) -> Result<(), OpenError>,
) -> Result<Connection, OpenError> {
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
    db.busy_timeout(OTHERS_WAIT)?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "foreign_keys", "ON")?;
    db.pragma_update(None, "secure_delete", "ON")?;
    let mut db = db;
    migrate(&mut db, path, steps, before)?;
    Ok(db)
}

/// A person's database. Its memory index deletes for real: without FTS5's
/// own secure delete, a removed line's words stay in the index's segments
/// after the row is gone (AGENTS rule 3).
fn open_person(path: &Path) -> Result<Connection, OpenError> {
    let db = open(path, &PERSON_STEPS, |_, _| Ok(()))?;
    db.execute(
        "INSERT INTO memory (memory, rank) VALUES ('secure-delete', 1)",
        [],
    )?;
    Ok(db)
}

/// Brings a file's schema forward to `steps.len()` in one transaction, so
/// a failed step leaves the file as it was. A file at a higher version is
/// refused. When there is a step to make, `before` is called first in the
/// same transaction, which keeps every other writer out, with the version
/// the file has; when it fails, no step is made.
fn migrate(
    db: &mut Connection,
    path: &Path,
    steps: &[Step],
    before: impl FnOnce(&Connection, i64) -> Result<(), OpenError>,
) -> Result<(), OpenError> {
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
    if have != want {
        before(&tx, have)?;
    }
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
    shared: Arc<Mutex<Connection>>,
    people: Mutex<HashMap<String, Arc<Person>>>,
    /// The files being opened, by key: whoever wants one waits for that one
    /// alone, and nobody opens one with `people` held.
    opening: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    /// Stamps when a person was last seen, in milliseconds.
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    /// Held while a file is given to an account, and while a sign-in notes its
    /// row: one at a time. Nothing waits there for a person's file (`ForAll`).
    giving: Mutex<()>,
    /// The copy from before the shared file's last change.
    copy: Arc<copy::Copy>,
    /// What the files that were taken over say of whose they are.
    marks: Mutex<accounts::mark::Marks>,
    /// The files that the log said of that they wait.
    said: Mutex<BTreeSet<String>>,
    /// What waits to be said to whoever keeps the store.
    to_log: Mutex<Vec<String>>,
    notes: Vec<Note>,
    /// The copy that the start removed, if it did.
    copy_went: Option<Went>,
}

pub struct Person {
    owner: Owner,
    conn: Mutex<Connection>,
    files: PathBuf,
    /// The file whose lock a call holds while it changes `files`
    /// (`lock_files`). It is beside the person's database and outside
    /// `files`, so no removal takes it: a new file of its name would be
    /// another lock. It holds nothing.
    files_lock: PathBuf,
    root: PathBuf,
    /// The file was given up for another one of the person's: nothing more
    /// is written to it (`is_open`).
    given_up: AtomicBool,
    #[cfg(test)]
    points: Points,
}

/// Where the store's own tests step into one person's calls. Each point is
/// one `Person`'s, so tests that run side by side never share one, and each
/// pause acts once.
#[cfg(test)]
#[derive(Default)]
struct Points {
    /// `add_file` is about to take the files lock.
    locking: Pause,
    /// A call has found the files lock held, and is to wait for it.
    waiting: Pause,
    /// How long a call waits for the files lock, when not `FILES_WAIT`.
    files_wait: Mutex<Option<Duration>>,
    /// A removal's bytes are gone, and its rows are not.
    bytes_gone: Pause,
    /// `add_file`'s bytes are written, and its row is not.
    bytes_written: Pause,
    /// `add_file` is about to delete the file it made.
    taking_back: Pause,
    /// `add_file`'s write fails after its first byte.
    cut_write: AtomicBool,
    /// `add_file`'s bytes are whole, and it is about to sync them.
    syncing: Pause,
    /// `add_file`'s next sync of its file fails.
    cut_sync: AtomicBool,
    /// `add_file`'s next sync of a folder fails.
    cut_dir_sync: AtomicBool,
    /// Each folder that `add_file` is about to sync, in order.
    synced_dirs: Mutex<Vec<PathBuf>>,
    /// SQLite refuses the next COMMIT that follows a file step.
    refuse_commit: AtomicBool,
    /// While set, SQLite refuses what is sent for a ROLLBACK.
    refuse_rollback: AtomicBool,
    /// A take-over has found this file empty, and the shared file does not
    /// say so yet.
    found_empty: Pause,
    /// This file says whose it is from now on, and the shared file does not
    /// say so yet.
    marked: Pause,
    /// The shared file says that this file is given up, and it is not closed.
    given: Pause,
    /// The uses of a file given up are counted in this one, and that file is
    /// not closed.
    uses_counted: Pause,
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

    /// Before the sync of `add_file`'s file: it fails, once, when set to.
    fn syncing_file(&self) -> std::io::Result<()> {
        self.syncing.reach();
        Points::cut(&self.cut_sync)
    }

    /// Before the sync of a folder by `add_file`: it is noted, and fails,
    /// once, when set to.
    fn syncing_folder(&self, folder: &Path) -> std::io::Result<()> {
        self.synced_dirs.lock().unwrap().push(folder.to_owned());
        Points::cut(&self.cut_dir_sync)
    }

    /// A sync that `cut` says fails fails, once.
    fn cut(cut: &AtomicBool) -> std::io::Result<()> {
        if cut.swap(false, Ordering::SeqCst) {
            return Err(std::io::Error::other("the point cut the sync"));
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
    ///
    /// It waits without an end, so never with a lock that others need.
    fn conn(&self) -> Option<MutexGuard<'_, Connection>> {
        debug_assert!(!ForAll::is_held(), "everybody waits for one person's file");
        let db = lock(&self.conn);
        self.rolled_back(&db).then_some(db)
    }

    /// [`Person::conn`], waited for until `until`, and with it what another
    /// process does in the file. Past that it is taken if it is free.
    fn conn_by(&self, until: Instant) -> Result<Held<'_>, StoreFail> {
        let db = loop {
            match self.conn.try_lock() {
                Ok(db) => break db,
                Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
                Err(std::sync::TryLockError::WouldBlock) => {}
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(StoreFail::Busy);
            }
            debug_assert!(!ForAll::is_held(), "everybody waits for one person's file");
            std::thread::sleep(FILES_TRY.min(left));
        };
        let db = Held(db);
        db.busy_timeout(until.saturating_duration_since(Instant::now()))
            .map_err(|e| StoreFail::of(&e))?;
        self.rolled_back(&db)
            .then_some(db)
            .ok_or(StoreFail::Unwritable)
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

    /// A write to the person's database, in one transaction of its own, its
    /// failure named. The memory index lives here too. It stays inside the
    /// store: everything else asks by method.
    fn write<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, StoreFail> {
        self.transaction(true, |db| f(db).map_err(|e| StoreFail::of_write(&e)))
            .0
    }

    /// What SQLite does outside a transaction alone: a vacuum, a checkpoint.
    /// It keeps nothing new.
    fn tidy(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<()>) -> Result<(), StoreFail> {
        let db = self.conn().ok_or(StoreFail::Unwritable)?;
        f(&db).map_err(|e| StoreFail::of_write(&e))
    }

    /// Whether the file still takes writes, asked in each write's own
    /// transaction. One that was given up for another file of the person's
    /// takes none: nobody opens it again, so what a call kept there would be
    /// lost with a success answered.
    fn is_open(&self, db: &Connection) -> Result<(), StoreFail> {
        let mark = db
            .query_row("PRAGMA application_id", [], |r| r.get::<_, i64>(0))
            .map_err(|e| StoreFail::of_write(&e))?;
        if mark == accounts::GIVEN_UP || self.given_up.load(Ordering::SeqCst) {
            return Err(StoreFail::Unwritable);
        }
        Ok(())
    }

    /// The person's files lock, held until the file it answers is
    /// dropped, by a panic too. Each call opens the lock file for itself,
    /// so the lock holds between two threads and between two processes
    /// that run this code (`flock`, on Unix). It does not hold against an
    /// older Obeya, which never takes it.
    ///
    /// It is taken first, before the connection, and never with another
    /// lock held. It is waited for on the calling thread, for at most
    /// `FILES_WAIT`, so it is not for a runtime's own threads. Who gets it
    /// next is not in the order asked. A lock that cannot be had fails the
    /// call before anything changes (hard rule 4).
    fn lock_files(&self) -> Result<std::fs::File, StoreFail> {
        let wait = FILES_WAIT;
        #[cfg(test)]
        let wait = self.points.files_wait.lock().unwrap().unwrap_or(wait);
        self.lock_files_by(Instant::now() + wait)
    }

    /// [`Person::lock_files`], waited for until `until`. Past that it is
    /// taken if it is free.
    fn lock_files_by(&self, until: Instant) -> Result<std::fs::File, StoreFail> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.files_lock)
            .map_err(|_| StoreFail::Unwritable)?;
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(TryLockError::Error(_)) => return Err(StoreFail::Unwritable),
                Err(TryLockError::WouldBlock) => {}
            }
            #[cfg(test)]
            self.points.waiting.reach();
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(StoreFail::Busy);
            }
            debug_assert!(!ForAll::is_held(), "everybody waits for one person's file");
            std::thread::sleep(FILES_TRY.min(left));
        }
    }

    /// One IMMEDIATE transaction: committed when `keep` and `f` worked,
    /// and otherwise rolled back. `f` runs only in a file that still takes
    /// writes (`is_open`). It says too whether the connection is out
    /// of it. Where it is not, dropping the transaction tries the rollback
    /// once more, and so does the next call (`conn`).
    fn transaction<T>(
        &self,
        keep: bool,
        f: impl FnOnce(&Connection) -> Result<T, StoreFail>,
    ) -> (Result<T, StoreFail>, bool) {
        let Some(mut db) = self.conn() else {
            return (Err(StoreFail::Unwritable), false);
        };
        let tx = match db.transaction_with_behavior(TransactionBehavior::Immediate) {
            Ok(tx) => tx,
            // Nothing was open before this, so nothing is if BEGIN fails.
            Err(e) => return (Err(StoreFail::of_write(&e)), true),
        };
        let mut done = self.is_open(&tx).and_then(|()| f(&tx));
        if keep && done.is_ok() {
            #[cfg(test)]
            let refused = self.points.committing(&tx);
            #[cfg(test)]
            refused.expect("the point's row is taken until the COMMIT");
            // Not `tx.commit()`, which rolls back a failed COMMIT as it
            // drops and does not say whether that worked.
            if let Err(e) = tx.execute_batch("COMMIT") {
                done = Err(StoreFail::of_write(&e));
            }
        }
        let over = self.rolled_back(&tx);
        (done, over)
    }

    /// A change to the person's files and their rows, under the files lock
    /// for all of it, with the connection never held while a byte changes:
    ///
    /// 1. `check`, in a transaction that is always rolled back. Busy, or a
    ///    failure in `check` or the rollback, stops here with nothing
    ///    changed.
    /// 2. `files` changes the bytes. When it fails, what it already did is
    ///    its own to undo.
    /// 3. `check` again, in a transaction of its own, and `apply` after it
    ///    when the answer is the same, then the COMMIT. An upload's
    ///    `check` is its INSERT, which this keeps.
    ///
    /// The first check does not find every failure of the SQL: a statement
    /// of `apply`, a busy database or the COMMIT can fail after the bytes
    /// have changed. The call has failed, its transaction is rolled back,
    /// and `undo` runs, with the connection free, once nothing is open on
    /// it. If the rollback fails too, `undo` does not run. A removal has no
    /// undo: its rows stand without their bytes, and a retry finishes.
    ///
    /// The disk and SQLite have no shared commit. A crash after the bytes
    /// began to change and before the COMMIT leaves an upload's bytes with
    /// no row, or a removal's rows with some or all of their bytes gone. A
    /// panic in `files` leaves the same, with no transaction open, and lets
    /// go of the files lock. An older Obeya that shares the store does not
    /// take the files lock: a file row it has added by step 3 makes a
    /// removal fail, but bytes it has written without a row are not seen.
    ///
    /// It answers what `check` did, and what `apply` did.
    fn change_files<T: PartialEq, U>(
        &self,
        check: impl Fn(&Connection) -> Result<T, StoreFail>,
        files: impl FnOnce(&T) -> Result<(), StoreFail>,
        apply: impl FnOnce(&Connection, &T) -> Result<U, StoreFail>,
        undo: impl FnOnce(),
    ) -> Result<(T, U), StoreFail> {
        let _held = self.lock_files()?;
        let (seen, over) = self.transaction(false, &check);
        let seen = seen?;
        if !over {
            return Err(StoreFail::Unwritable);
        }
        files(&seen)?;
        let (done, over) = self.transaction(true, |db| {
            if check(db)? != seen {
                return Err(StoreFail::Unwritable);
            }
            apply(db, &seen)
        });
        if done.is_err() && over {
            undo();
        }
        done.map(|out| (seen, out))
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
