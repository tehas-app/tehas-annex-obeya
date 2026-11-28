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

use obeya_core::asks::AsCame;
use obeya_port::memory::Index;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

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

/// One record of a chat's debug output (D17): when (ms), its kind, and
/// what it holds. Data that does not read as its kind's, or a kind this
/// Obeya does not know, is none, so what shows it can say it is unread.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub at: i64,
    pub kind: RecordKind,
    pub data: Option<RecordData>,
}

/// A debug record's kind (D17): what a turn gave the helper, or a press
/// as sent. A word this Obeya does not know is kept as it was stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordKind {
    Given,
    Sent,
    Other(String),
}

/// What a debug record holds, by its kind. It is stored as its fields.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum RecordData {
    Given(Given),
    Sent(Sent),
}

/// What a turn gave the helper of ticket `n` (D17): the ticket's row as
/// the pages list it, and the brief's state. Both pass through as they
/// were given, verbatim, as the debug output shows them (R4's
/// pass-through list in docs/architecture.md).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Given {
    pub n: u64,
    #[serde(default)]
    row: Value,
    #[serde(default)]
    state: Value,
}

/// A press sent on ticket `n` (D17): the press as the page sent it, and
/// what came of it, "accepted" or "refused (409)" with the refusal's
/// sentence. A refused press always keeps `refused`, verbatim: the
/// refusal's `error` as it came, a sentence or any other value, and null
/// where the refusal said no sentence, as it has always been stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    pub n: u64,
    pub press: AsCame,
    pub answer: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "kept_as_null"
    )]
    pub refused: Option<Option<Value>>,
}

/// A field that is there, if null, as `Some(None)`; one left out is none.
/// Generic over the field's type, as `answers`' `present` is.
fn kept_as_null<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// A use the limits count: a message sent, or the model's tokens. Stored
/// by its word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Message,
    Tokens,
}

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

/// Why the store gave no answer. A read that fails says so, and is never
/// taken for an empty answer; a write that fails says so, and is never
/// taken for one kept (AGENTS rule 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreFail {
    /// Another writer held the file past the busy wait.
    Busy,
    /// The file is damaged, or is not a database.
    Corrupt,
    /// Any other failure of a read: it gave nothing that can be trusted.
    Unreadable,
    /// Any other failure of a write: nothing of it can be taken as kept.
    Unwritable,
}

impl StoreFail {
    /// The named outcome of a database error.
    pub fn of(e: &rusqlite::Error) -> StoreFail {
        use rusqlite::ErrorCode;
        match e.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => StoreFail::Busy,
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => StoreFail::Corrupt,
            _ => StoreFail::Unreadable,
        }
    }

    /// The named outcome of a database error in a write.
    fn of_write(e: &rusqlite::Error) -> StoreFail {
        match StoreFail::of(e) {
            StoreFail::Unreadable => StoreFail::Unwritable,
            f => f,
        }
    }
}

impl std::fmt::Display for StoreFail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StoreFail::Busy => "the store failed: it is busy",
            StoreFail::Corrupt => "the store failed: it is damaged",
            StoreFail::Unreadable => "the store failed: it cannot be read",
            StoreFail::Unwritable => "the store failed: it cannot be written",
        })
    }
}

impl From<StoreFail> for String {
    fn from(f: StoreFail) -> String {
        f.to_string()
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

/// One chat's row.
#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    pub cid: String,
    pub factory: String,
    pub helper: String,
    pub title: Option<String>,
    pub kind: ChatKind,
    pub ticket: Option<u64>,
    pub draft: Option<Draft>,
    pub kept: bool,
    pub filed: Option<u64>,
    pub pinned_at: Option<i64>,
    pub unread: Option<String>,
    pub at: i64,
    pub version: u32,
}

/// What a chat is about: a new ticket to shape (the wizard's), or one
/// ticket or epic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatKind {
    Wizard,
    Ticket,
    Epic,
}

/// A chat as the pages list it, and as the live stream says it changed:
/// its own fields, and whether helper work runs in it and whether a choice
/// in it waits for the person.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub cid: String,
    pub helper: String,
    pub title: Option<String>,
    pub kind: ChatKind,
    pub ticket: Option<u64>,
    pub draft: &'static str,
    pub filed: Option<u64>,
    pub joined: bool,
    pub pinned: bool,
    pub unread: Option<String>,
    pub busy: bool,
    pub waiting: bool,
    pub at: i64,
    pub version: u32,
}

/// One line of a chat. It serialises as the page reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub seq: u64,
    pub at: i64,
    pub who: Speaker,
    pub text: String,
    /// Files, choices, a press, a draft, a status change, a queued mark.
    pub data: LineData,
}

/// Who said a line: the person, their helper, Obeya's note, or a status
/// change of a ticket. A word this Obeya does not know, as a later one may
/// store, is kept as it was: the line is read, written back and sent to the
/// page as it was stored, and the page draws it as its text (D31).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Speaker {
    Person,
    Helper,
    Note,
    Status,
    Other(String),
}

/// What a line carries beside its text. Each field is kept only when it is
/// there, in this order, as the lines have always been stored. It
/// serialises as it is written: the typed fields, then what was kept
/// unread, where a field set wins over the same key kept as stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct LineData {
    /// The line a turn that could not answer leaves: no later turn is
    /// given it as an answer.
    #[serde(default, skip_serializing_if = "is_false")]
    pub failed: bool,
    /// The files the person attached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<File>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Choices>,
    /// The press the line offers on its own, beside its choices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<Press>,
    /// The point "Add to the ticket" would add, shown above its button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adds: Option<Adds>,
    /// The change "Change the ticket" would make, shown above its button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit: Option<Edit>,
    /// The plugins' labels of a shaped line (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaped: Option<Vec<String>>,
    /// The draft card the line shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<Draft>,
    /// A request kept while the ticket was frozen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued: Option<Queued>,
    /// The press a note records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressed: Option<Pressed>,
    /// The move a status line tells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    /// Obeya's own marks, never shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal: Option<Internal>,
    /// What the store read and this Obeya does not know, kept as it was.
    #[serde(flatten)]
    pub rest: Rest,
    /// Stored data that is no JSON object, kept as it was stored. Obeya
    /// writes only objects, so it comes only from damage: it is never read
    /// and never sent to the page, and [`LineData::unread`] says so.
    #[serde(skip)]
    pub damaged: Option<String>,
}

/// Stored data this Obeya does not read: keys it does not know, or a line's
/// data that does not read as [`LineData`], kept as stored so that writing
/// the line again loses nothing and the page is shown it as before.
/// It passes through as it was stored (R4's pass-through list in
/// docs/architecture.md).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rest {
    kept: Map<String, Value>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A file attached to a line, as the line lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub size: u64,
}

/// The helper's choices in a line: a question (`offer` false) or buttons
/// that may be left (`offer` true), and the one chosen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    pub offer: bool,
    pub items: Vec<Choice>,
    pub chosen: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub why: Option<String>,
    /// What a press on it does. Never shown to the page.
    pub action: Action,
}

/// What a choice does when pressed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Action {
    /// Its label is the person's answer, and the helper answers it.
    Reply,
    /// The helper tries a failed turn again.
    Again,
    /// The helper answers the chat as it stands.
    Keep,
    /// The releases open with a plan.
    Plan,
    /// The change shown in the line is made to ticket `n`'s text.
    Change { n: u64 },
    /// A press on ticket `n`.
    Press { n: u64, act: Act },
    /// A point added to ticket `n`'s text.
    Text { n: u64, point: String },
    /// Ticket `n`, held by `pin`, moved to release `to`.
    Move { pin: Pin, to: String, n: u64 },
    /// A chat about ticket `n` opens.
    Open { n: u64 },
    /// The talk goes on in chat `cid`, with the person's line `seq`.
    Continue {
        cid: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seq: Option<u64>,
    },
    /// The person's line `seq` is sent to chat `cid`.
    Sendto { cid: String, seq: u64 },
    /// The person's command `name` is shared.
    Share { name: String },
}

/// A press as industry takes it: its kind, and a hold's reason, an
/// answer's choice or a reply's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// What a move in the releases holds: one ticket, or an epic as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pin {
    Issue(u64),
    Epic(u64),
}

/// The press a line offers: its act on ticket `n`, and its label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Press {
    pub action: Act,
    pub label: String,
    pub n: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adds {
    pub n: u64,
    pub point: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaped: Option<Vec<String>>,
}

/// A change to ticket `n`'s text: its title and text before and after, the
/// base it was made on, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    pub n: u64,
    pub title_was: String,
    pub title: String,
    pub was: String,
    pub body: String,
    pub base: String,
    pub state: EditState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaped: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditState {
    Open,
    /// A later change to the same ticket took its place.
    Replaced,
    /// The text changed since.
    Stale,
    Made,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Queued {
    Waiting,
    Answered,
}

/// A press a person made on ticket `n`: its kind, an answer's choice, and
/// when (ms).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pressed {
    pub n: u64,
    pub kind: String,
    pub choice: Option<String>,
    pub at: i64,
}

/// Ticket `n` moved from one stage to another, by a person or the factory;
/// the factory's words for it, where to try it (A22), and whether only its
/// preview came up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub n: u64,
    pub from: Option<obeya_core::decide::state::Stage>,
    pub to: Option<obeya_core::decide::state::Stage>,
    pub by: String,
    pub from_name: String,
    pub to_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    #[serde(default, rename = "try", skip_serializing_if = "Option::is_none")]
    pub try_it: Option<obeya_core::decide::tickets::TryIt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_up: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Internal {
    /// The millwright's action told in the line, so it is told once.
    pub millwright: String,
}

/// A ticket the helper drafted, as its card shows it: one ticket, or an
/// epic of sub-tickets, each of which may be left out; and what was filed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    /// `idea` or `problem`.
    pub kind: String,
    pub title: String,
    pub body: String,
    /// The epic its sub-tickets join, when they join one.
    pub epic: Option<u64>,
    pub split: bool,
    pub subs: Vec<Sub>,
    pub filed: Option<Filed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaped: Option<Shaped>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sub {
    pub title: String,
    pub body: String,
    pub on: bool,
}

/// What filing a draft made: the ticket, or the epic joined, and the
/// sub-tickets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filed {
    pub number: u64,
    pub subs: Vec<u64>,
}

/// The plugin skills that shaped a draft, and their labels (D14).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shaped {
    pub skills: Vec<String>,
    pub labels: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stale {
    /// Another change came first; the version now.
    Changed(u32),
    Gone,
}

/// Why a choice was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// The chat changed since the caller saw it, in a way that touches the
    /// choice; the version now.
    Stale(u32),
    /// The caller saw the chat as it is, and the choice is not open.
    Closed,
    /// No such chat.
    Gone,
}

/// A command, as the page lists it: written in this order, the page's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Command {
    pub name: String,
    pub text: String,
    pub by: Option<String>,
    pub cid: Option<String>,
    pub shared: bool,
    pub builtin: bool,
}

/// A removal that was committed: `done` is what it removed, and `after`
/// a step after the commit that failed (the watch rows, the checkpoint,
/// the vacuum). The removal stands either way, so a caller tells the
/// pages it is gone and says the step's failure apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Removal<T> {
    pub done: T,
    pub after: Option<StoreFail>,
}

/// What clearing a person's history removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleared {
    pub chats: u64,
    pub drafts: u64,
    pub pins: u64,
    pub recent: u64,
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
