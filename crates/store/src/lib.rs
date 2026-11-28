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

use std::collections::{BTreeSet, HashMap};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use obeya_port::memory::Index;
use rusqlite::Connection;

/// The answer types live in the store port now (OB-77a, R2: the SQLite
/// files are an outside system, and the port speaks Obeya's terms).
/// During the expand (R9) they are re-exported here so every path still
/// resolves; the lanes that move each caller group to the port's parts
/// contract this list away.
pub use obeya_port::store::{
    Act, Action, Adds, Anchors, Chat, ChatKind, Choice, Choices, Claim, Cleared, Command, Draft,
    Edit, EditState, Fail as StoreFail, File, Filed, Given, Internal, Line, LineData, Pin, Press,
    Pressed, Queued, Record, RecordData, RecordKind, Removal, Rest, Sent, Shaped, Speaker, Stale,
    Status, Sub, Summary, Use,
};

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
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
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

/// The store as the shell and a turn use it: a person's own store, and
/// the file every person shares. Every store keeps memory's index too,
/// through memory's port, which is all memory's adapters see of it.
/// `SqliteStore` is its adapter; the tests' `FakeStore` plays its failures.
pub trait Store: Index + Send + Sync {
    /// The store of `login`, opened on first use.
    fn person(&self, login: &str) -> Result<Arc<Person>, StoreFail>;
    /// The login of a file key, for a person who has been here.
    fn login_of(&self, key: &str) -> Result<Option<String>, StoreFail>;
    /// Notes that chat `cid` of `login` is about `issue`.
    fn watch(&self, login: &str, factory: &str, issue: u64, cid: &str) -> Result<(), StoreFail>;
    /// The chats about `issue`: (file key, chat id).
    fn watchers(&self, factory: &str, issue: u64) -> Result<Vec<(String, String)>, StoreFail>;
    /// The tickets `login` has a chat about in `factory`.
    fn watched(&self, login: &str, factory: &str) -> Result<BTreeSet<u64>, StoreFail>;
    /// The commands shared in `factory`.
    fn shared_commands(&self, factory: &str) -> Result<Vec<Command>, StoreFail>;
    /// Shares a command, or stops sharing it when `text` is None.
    fn share_command(
        &self,
        factory: &str,
        name: &str,
        by: &str,
        text: Option<&str>,
        at: i64,
    ) -> Result<(), StoreFail>;
    /// Removes one chat of `login` and everything of it. False when it is
    /// not theirs. A failure is a removal that did not happen.
    fn remove_chat(
        &self,
        login: &str,
        factory: &str,
        cid: &str,
    ) -> Result<Removal<bool>, StoreFail>;
    /// Clears `login`'s history in every factory. A failure is a clearing
    /// that did not happen.
    fn clear(&self, login: &str) -> Result<Removal<Cleared>, StoreFail>;
    /// Who has been here, as (key, login).
    fn people(&self) -> Result<Vec<(String, String)>, StoreFail>;
}

pub struct Person {
    pub key: String,
    pub login: String,
    conn: Mutex<Connection>,
    files: PathBuf,
    root: PathBuf,
}

fn i(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl Person {
    /// A write to the person's database, one statement or transaction, its
    /// failure named. The memory index lives here too. It stays inside the
    /// store: everything else asks by method.
    fn write<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, StoreFail> {
        let mut db = lock(&self.conn);
        f(&mut db).map_err(|e| StoreFail::of_write(&e))
    }

    /// A read of the person's database, its failure named, so a caller can
    /// tell a failure from an empty answer.
    fn read<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, StoreFail> {
        let mut db = lock(&self.conn);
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
