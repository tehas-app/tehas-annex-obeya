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

use std::collections::{BTreeSet, HashMap};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use obeya_core::asks::AsCame;
use obeya_core::decide::tickets::Ticket;
use obeya_port::memory::{Doc, Fail, Find, Index};
use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

const SHARED_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS people (key TEXT PRIMARY KEY, login TEXT NOT NULL, seen INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS watch (key TEXT NOT NULL, factory TEXT NOT NULL, issue INTEGER NOT NULL,
  cid TEXT NOT NULL, PRIMARY KEY (key, factory, issue, cid)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS watch_issue ON watch (factory, issue);
CREATE TABLE IF NOT EXISTS commands (factory TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
  by TEXT NOT NULL, cid TEXT, at INTEGER NOT NULL, PRIMARY KEY (factory, name, by)) WITHOUT ROWID;
";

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

/// What a debug record holds, by its kind. It is stored as its fields.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum RecordData {
    Given(Given),
    Sent(Sent),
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

impl Use {
    fn word(self) -> &'static str {
        match self {
            Use::Message => "message",
            Use::Tokens => "tokens",
        }
    }
}

/// The schema version of the shared file and of each person's file, kept
/// in SQLite's `user_version`. A file at a higher version was written by a
/// newer Obeya, and this one refuses it rather than guess at it.
pub const SHARED_VERSION: i64 = 1;
pub const PERSON_VERSION: i64 = 3;

/// One step forward: from version `i` to `i + 1` is `steps[i]`.
type Step = fn(&rusqlite::Transaction) -> rusqlite::Result<()>;

const SHARED_STEPS: [Step; 1] = [|tx| tx.execute_batch(SHARED_SCHEMA)];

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

/// Uses are kept two days: enough for a day's count.
const USES_KEPT_MS: i64 = 2 * 86_400_000;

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

/// Writes the log back into the file and empties it, so words just removed
/// are not left readable in the write-ahead log.
fn checkpoint(db: &Connection) -> rusqlite::Result<()> {
    db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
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

impl ChatKind {
    fn as_str(self) -> &'static str {
        match self {
            ChatKind::Wizard => "wizard",
            ChatKind::Ticket => "ticket",
            ChatKind::Epic => "epic",
        }
    }

    fn of(word: &str) -> Option<ChatKind> {
        Some(match word {
            "wizard" => ChatKind::Wizard,
            "ticket" => ChatKind::Ticket,
            "epic" => ChatKind::Epic,
            _ => return None,
        })
    }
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

impl Chat {
    /// The chat as the pages list it.
    pub fn summary(&self, busy: bool, waiting: bool) -> Summary {
        Summary {
            cid: self.cid.clone(),
            helper: self.helper.clone(),
            title: self.title.clone(),
            kind: self.kind,
            ticket: self.ticket,
            draft: self.draft_state(),
            filed: self.filed,
            joined: self.joined(),
            pinned: self.pinned_at.is_some(),
            unread: self.unread.clone(),
            busy,
            waiting,
            at: self.at,
            version: self.version,
        }
    }

    /// `none`, `open`, `kept` or `filed`.
    fn draft_state(&self) -> &'static str {
        match &self.draft {
            None => "none",
            Some(d) if d.filed.is_some() => "filed",
            Some(_) if self.kept => "kept",
            Some(_) => "open",
        }
    }

    /// The draft's sub-tickets were filed into an existing epic, with no
    /// parent of their own: `filed` is then the epic, and the chat is about
    /// it.
    fn joined(&self) -> bool {
        self.draft.as_ref().is_some_and(Draft::joined)
    }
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

fn is_false(b: &bool) -> bool {
    !*b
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

impl Draft {
    /// The draft's sub-tickets were filed into an existing epic, with no
    /// parent of their own: `filed` is then the epic.
    fn joined(&self) -> bool {
        self.filed
            .as_ref()
            .is_some_and(|f| Some(f.number) == self.epic && !f.subs.is_empty())
    }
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

impl SqliteStore {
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

    fn unwatch(&self, login: &str, cid: Option<&str>) -> Result<(), StoreFail> {
        write_shared(&self.shared, |db| match cid {
            Some(cid) => db.execute(
                "DELETE FROM watch WHERE key = ?1 AND cid = ?2",
                params![key_of(login), cid],
            ),
            None => db.execute("DELETE FROM watch WHERE key = ?1", [key_of(login)]),
        })
        .map(drop)
    }
}

impl Store for SqliteStore {
    /// The store of `login`, opened on first use.
    fn person(&self, login: &str) -> Result<Arc<Person>, StoreFail> {
        let login = login.to_lowercase();
        let key = key_of(&login);
        let mut people = self.people.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = people.get(&key) {
            return Ok(Arc::clone(p));
        }
        let path = self.root.join("people").join(format!("{key}.db"));
        let conn = open_person(&path).map_err(|e| e.fail)?;
        let files = self.root.join("people").join(&key).join("files");
        let p = Arc::new(Person {
            key: key.clone(),
            login: login.clone(),
            conn: Mutex::new(conn),
            files,
            root: self.root.join("people").join(&key),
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
            && let Err(e) = self.unwatch(login, Some(cid))
        {
            out.after = Some(e);
        }
        Ok(out)
    }

    /// Clears `login`'s history in every factory: chats, lines, drafts,
    /// pins, recently opened tickets, files and memory, then the watch rows,
    /// then the file is vacuumed. Anchors and own commands stay, without
    /// the chats they were made in.
    fn clear(&self, login: &str) -> Result<Removal<Cleared>, StoreFail> {
        let p = self.person(login)?;
        let mut out = p.clear()?;
        if let Err(e) = self.unwatch(login, None) {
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

/// A store's own failures, each named, are memory's index out of reach: a
/// busy, damaged or unreadable file is no index to search or keep in.
fn down(_: StoreFail) -> Fail {
    Fail::Down
}

/// Memory's index in each person's own file.
impl Index for SqliteStore {
    fn keep(&self, login: &str, doc: &Doc) -> Result<(), Fail> {
        self.person(login)
            .and_then(|p| p.remember(doc))
            .map_err(down)
    }

    fn find(&self, login: &str, find: &Find, limit: usize) -> Result<Vec<Doc>, Fail> {
        self.person(login)
            .and_then(|p| p.recall(&fts_of(find), limit))
            .map_err(down)
    }

    fn kept(&self, login: &str) -> Result<Vec<Doc>, Fail> {
        self.person(login)
            .and_then(|p| p.remembered())
            .map_err(down)
    }

    fn forget(&self, login: &str, factory: &str, cid: &str) -> Result<(), Fail> {
        self.person(login)
            .and_then(|p| p.forget(factory, cid))
            .map_err(down)
    }

    fn forget_all(&self, login: &str) -> Result<(), Fail> {
        self.person(login)
            .and_then(|p| p.forget_all())
            .map_err(down)
    }

    fn home(&self, login: &str) -> Result<PathBuf, Fail> {
        Ok(self.person(login).map_err(down)?.root().to_owned())
    }
}

pub struct Person {
    pub key: String,
    pub login: String,
    conn: Mutex<Connection>,
    files: PathBuf,
    root: PathBuf,
}

/// A word in a row that names none of the words its column holds.
fn unknown(column: usize, word: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        rusqlite::types::Type::Text,
        format!("no such word {word:?}").into(),
    )
}

fn chat_of(r: &rusqlite::Row) -> rusqlite::Result<Chat> {
    let draft: Option<String> = r.get(6)?;
    let kind: String = r.get(4)?;
    Ok(Chat {
        cid: r.get(0)?,
        factory: r.get(1)?,
        helper: r.get(2)?,
        title: r.get(3)?,
        kind: ChatKind::of(&kind).ok_or_else(|| unknown(4, &kind))?,
        ticket: r
            .get::<_, Option<i64>>(5)?
            .and_then(|n| u64::try_from(n).ok()),
        draft: draft.and_then(|d| serde_json::from_str(&d).ok()),
        filed: r
            .get::<_, Option<i64>>(7)?
            .and_then(|n| u64::try_from(n).ok()),
        pinned_at: r.get(8)?,
        unread: r.get(9)?,
        at: r.get(10)?,
        version: r.get(11)?,
        kept: r.get::<_, i64>(12)? != 0,
    })
}

const CHAT_COLUMNS: &str =
    "cid, factory, helper, title, kind, ticket, draft, filed, pinned_at, unread, at, version, kept";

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

/// A line of the person's memory index, as memory's port names it.
fn doc_of(r: &rusqlite::Row) -> rusqlite::Result<Doc> {
    Ok(Doc {
        factory: r.get(0)?,
        cid: r.get(1)?,
        seq: u64::try_from(r.get::<_, i64>(2)?).unwrap_or(0),
        at: r.get(3)?,
        who: r.get(4)?,
        text: r.get(5)?,
    })
}

/// FTS5's expression for `find`: each word quoted, its quotes doubled, so
/// no word is read as FTS syntax.
fn fts_of(find: &Find) -> String {
    let quoted = |w: &String| format!("\"{}\"", w.replace('"', "\"\""));
    match find {
        Find::Prefixes(words) => words
            .iter()
            .map(|w| format!("{}*", quoted(w)))
            .collect::<Vec<_>>()
            .join(" AND "),
        Find::AnyWord(words) => words.iter().map(quoted).collect::<Vec<_>>().join(" OR "),
    }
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

    /// Keeps `doc` in the memory index, only while its chat is there: a
    /// line kept just before its chat was removed is not remembered after
    /// the removal (AGENTS rule 3).
    fn remember(&self, doc: &Doc) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO memory (text, factory, cid, seq, at, who)
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6
                 WHERE EXISTS (SELECT 1 FROM chats WHERE factory = ?2 AND cid = ?3)",
                params![
                    doc.text,
                    doc.factory,
                    doc.cid,
                    i64::try_from(doc.seq).unwrap_or(0),
                    doc.at,
                    doc.who
                ],
            )
            .map(drop)
        })
    }

    /// The lines of the memory index that FTS5's `expr` matches, best
    /// first, at most `limit`.
    pub fn recall(&self, expr: &str, limit: usize) -> Result<Vec<Doc>, StoreFail> {
        let limit = i64::try_from(limit).unwrap_or(50);
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT factory, cid, seq, at, who, text FROM memory WHERE memory MATCH ?1
                 ORDER BY rank LIMIT ?2",
            )?;
            let rows = s.query_map(params![expr, limit], doc_of)?;
            rows.collect()
        })
    }

    /// Every line of the memory index.
    pub fn remembered(&self) -> Result<Vec<Doc>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare("SELECT factory, cid, seq, at, who, text FROM memory")?;
            let rows = s.query_map([], doc_of)?;
            rows.collect()
        })
    }

    /// The memory index without chat `cid` of `factory`.
    fn forget(&self, factory: &str, cid: &str) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "DELETE FROM memory WHERE factory = ?1 AND cid = ?2",
                params![factory, cid],
            )
            .map(drop)
        })
    }

    /// The memory index emptied.
    fn forget_all(&self) -> Result<(), StoreFail> {
        self.write(|db| db.execute("DELETE FROM memory", []).map(drop))
    }

    pub fn chats(&self, factory: &str) -> Result<Vec<Chat>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare(&format!(
                "SELECT {CHAT_COLUMNS} FROM chats WHERE factory = ?1 ORDER BY at DESC, rowid DESC"
            ))?;
            let rows = s.query_map([factory], chat_of)?;
            rows.collect()
        })
    }

    pub fn chat(&self, factory: &str, cid: &str) -> Result<Option<Chat>, StoreFail> {
        self.read(|db| {
            db.query_row(
                &format!("SELECT {CHAT_COLUMNS} FROM chats WHERE factory = ?1 AND cid = ?2"),
                params![factory, cid],
                chat_of,
            )
            .optional()
        })
    }

    /// The person's chat about ticket or epic `n`.
    pub fn chat_about(&self, factory: &str, n: u64) -> Result<Option<Chat>, StoreFail> {
        self.read(|db| {
            db.query_row(
                &format!(
                    "SELECT {CHAT_COLUMNS} FROM chats WHERE factory = ?1 AND ticket = ?2
                     AND kind IN ('ticket', 'epic') ORDER BY at DESC LIMIT 1"
                ),
                params![factory, i(n)],
                chat_of,
            )
            .optional()
        })
    }

    /// Whether a chat id is taken in any of the person's factories.
    pub fn has_cid(&self, cid: &str) -> Result<bool, StoreFail> {
        self.read(|db| {
            db.prepare("SELECT 1 FROM chats WHERE cid = ?1")?
                .exists([cid])
        })
    }

    /// A new chat of `kind` with the id `cid`, which no chat of the
    /// person's has yet, made at `at` (ms), with a helper whose name none
    /// of the person's chats in `factory` uses yet, while any is free.
    /// None when `cid` is no chat id or is taken.
    pub fn make_chat(
        &self,
        factory: &str,
        cid: &str,
        kind: ChatKind,
        ticket: Option<u64>,
        title: Option<String>,
        at: i64,
    ) -> Result<Option<Chat>, StoreFail> {
        if !obeya_core::decide::refs::is_chat_id(cid) || self.has_cid(cid)? {
            return Ok(None);
        }
        let cid = cid.to_owned();
        let chats = self.chats(factory)?;
        let used: Vec<&str> = chats.iter().map(|c| c.helper.as_str()).collect();
        let c = Chat {
            helper: obeya_core::decide::naming::helper_name(&cid, &used).to_owned(),
            cid,
            factory: factory.to_owned(),
            title,
            kind,
            ticket,
            draft: None,
            kept: false,
            filed: None,
            pinned_at: None,
            unread: None,
            at,
            version: 1,
        };
        self.add_chat(&c)?;
        Ok(Some(c))
    }

    pub fn add_chat(&self, c: &Chat) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO chats (cid, factory, helper, title, kind, ticket, draft, filed, pinned_at,
                 unread, at, version, kept) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    c.cid,
                    c.factory,
                    c.helper,
                    c.title,
                    c.kind.as_str(),
                    c.ticket.map(i),
                    c.draft.as_ref().map(|d| json!(d).to_string()),
                    c.filed.map(i),
                    c.pinned_at,
                    c.unread,
                    c.at,
                    c.version,
                    i64::from(c.kept)
                ],
            )
            .map(drop)
        })
    }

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

    /// A turn starts in the chat: kept in the file, so a restart that cuts
    /// it short can say so. Not a change the page draws, so no new version.
    pub fn turn_started(&self, cid: &str) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "UPDATE chats SET waiting = waiting + 1 WHERE cid = ?1",
                [cid],
            )
            .map(drop)
        })
    }

    pub fn turn_ended(&self, cid: &str) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "UPDATE chats SET waiting = MAX(waiting - 1, 0) WHERE cid = ?1",
                [cid],
            )
            .map(drop)
        })
    }

    /// The chats with a turn under way, as the file says.
    pub fn turns_under_way(&self) -> Result<Vec<String>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare("SELECT cid FROM chats WHERE waiting > 0 ORDER BY cid")?;
            let rows = s.query_map([], |r| r.get(0))?;
            rows.collect()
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

    /// The chat's version up, when the caller saw `seen`.
    pub fn bump(&self, cid: &str, seen: u32) -> Result<Result<u32, Stale>, StoreFail> {
        self.write(|db| {
            let now: Option<u32> = db
                .query_row("SELECT version FROM chats WHERE cid = ?1", [cid], |r| {
                    r.get(0)
                })
                .optional()?;
            let Some(now) = now else {
                return Ok(Err(Stale::Gone));
            };
            if now != seen {
                return Ok(Err(Stale::Changed(now)));
            }
            db.execute(
                "UPDATE chats SET version = version + 1 WHERE cid = ?1",
                [cid],
            )?;
            Ok(Ok(now + 1))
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

    /// One field of a chat set, and its version up.
    fn set(&self, cid: &str, column: &str, value: &dyn rusqlite::ToSql) -> Result<u32, StoreFail> {
        self.write(|db| {
            db.execute(
                &format!("UPDATE chats SET {column} = ?2, version = version + 1 WHERE cid = ?1"),
                params![cid, value],
            )?;
            db.query_row("SELECT version FROM chats WHERE cid = ?1", [cid], |r| {
                r.get(0)
            })
        })
    }

    pub fn set_title(&self, cid: &str, title: &str) -> Result<u32, StoreFail> {
        self.set(cid, "title", &title)
    }

    pub fn set_unread(&self, cid: &str, unread: Option<&str>) -> Result<u32, StoreFail> {
        self.set(cid, "unread", &unread)
    }

    pub fn set_draft(&self, cid: &str, draft: Option<&Draft>) -> Result<u32, StoreFail> {
        self.set(cid, "draft", &draft.map(|d| json!(d).to_string()))
    }

    pub fn set_kept(&self, cid: &str, kept: bool) -> Result<u32, StoreFail> {
        self.set(cid, "kept", &i64::from(kept))
    }

    pub fn set_filed(&self, cid: &str, n: u64) -> Result<u32, StoreFail> {
        self.set(cid, "filed", &i(n))
    }

    pub fn set_pinned(&self, cid: &str, at: Option<i64>) -> Result<u32, StoreFail> {
        self.set(cid, "pinned_at", &at)
    }

    /// Pinned chats of `factory`, in pin order.
    pub fn pins(&self, factory: &str) -> Result<Vec<String>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT cid FROM chats WHERE factory = ?1 AND pinned_at IS NOT NULL ORDER BY pinned_at",
            )?;
            let rows = s.query_map([factory], |r| r.get(0))?;
            rows.collect()
        })
    }

    fn remove_chat(&self, factory: &str, cid: &str) -> Result<Removal<bool>, StoreFail> {
        let ids: Vec<String> = self.read(|db| {
            let mut s = db.prepare("SELECT id FROM files WHERE cid = ?1")?;
            let rows = s.query_map([cid], |r| r.get(0))?;
            rows.collect()
        })?;
        let gone = self.write(|db| {
            let tx = db.transaction()?;
            let n = tx.execute(
                "DELETE FROM chats WHERE factory = ?1 AND cid = ?2",
                params![factory, cid],
            )?;
            tx.execute("DELETE FROM memory WHERE cid = ?1", [cid])?;
            tx.execute("UPDATE commands SET cid = NULL WHERE cid = ?1", [cid])?;
            tx.commit()?;
            Ok(n > 0)
        })?;
        // A removal of nothing has nothing to checkpoint.
        let after = gone.then(|| self.write(|db| checkpoint(db)).err());
        let after = after.flatten();
        for id in ids {
            let _ = std::fs::remove_file(self.files.join(&id));
        }
        Ok(Removal { done: gone, after })
    }

    fn clear(&self) -> Result<Removal<Cleared>, StoreFail> {
        let out = self.write(|db| {
            let tx = db.transaction()?;
            let count = |sql: &str| tx.query_row(sql, [], |r| r.get::<_, i64>(0));
            let n = |v: i64| u64::try_from(v).unwrap_or(0);
            let out = Cleared {
                chats: n(count("SELECT COUNT(*) FROM chats")?),
                drafts: n(count(
                    "SELECT COUNT(*) FROM chats WHERE draft IS NOT NULL AND filed IS NULL",
                )?),
                pins: n(count(
                    "SELECT COUNT(*) FROM chats WHERE pinned_at IS NOT NULL",
                )?),
                recent: n(count("SELECT COUNT(*) FROM recent")?),
            };
            tx.execute_batch(
                "DELETE FROM records; DELETE FROM lines; DELETE FROM files; DELETE FROM chats;
                 DELETE FROM memory; DELETE FROM recent; UPDATE commands SET cid = NULL;",
            )?;
            tx.commit()?;
            Ok(out)
        })?;
        let after = self
            .write(|db| {
                db.execute_batch("VACUUM")?;
                checkpoint(db)
            })
            .err();
        let _ = std::fs::remove_dir_all(&self.files);
        Ok(Removal { done: out, after })
    }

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

    pub fn anchors(&self, factory: &str) -> Result<(bool, bool), StoreFail> {
        self.read(|db| {
            db.query_row(
                "SELECT tasks, milestones FROM anchors WHERE factory = ?1",
                [factory],
                |r| Ok((r.get::<_, i64>(0)? != 0, r.get::<_, i64>(1)? != 0)),
            )
            .optional()
            .map(Option::unwrap_or_default)
        })
    }

    pub fn set_anchors(
        &self,
        factory: &str,
        tasks: bool,
        milestones: bool,
    ) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO anchors (factory, tasks, milestones) VALUES (?1, ?2, ?3)
                 ON CONFLICT (factory) DO UPDATE SET tasks = excluded.tasks, milestones = excluded.milestones",
                params![factory, i64::from(tasks), i64::from(milestones)],
            )
            .map(drop)
        })
    }

    /// Whether the tour was offered to the person.
    pub fn toured(&self) -> Result<bool, StoreFail> {
        self.read(|db| db.query_row("SELECT EXISTS (SELECT 1 FROM toured)", [], |r| r.get(0)))
    }

    /// Marks the tour offered at `at`, or, with `None`, not yet offered.
    pub fn set_toured(&self, at: Option<i64>) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute("DELETE FROM toured", [])?;
            if let Some(at) = at {
                db.execute("INSERT INTO toured (at) VALUES (?1)", [at])?;
            }
            Ok(())
        })
    }

    /// Recently opened tickets, newest first, at most 50.
    pub fn recent(&self, factory: &str) -> Result<Vec<(u64, i64)>, StoreFail> {
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT issue, at FROM recent WHERE factory = ?1 ORDER BY at DESC LIMIT 50",
            )?;
            let rows = s.query_map([factory], |r| {
                Ok((u64::try_from(r.get::<_, i64>(0)?).unwrap_or(0), r.get(1)?))
            })?;
            rows.collect()
        })
    }

    pub fn opened(&self, factory: &str, issue: u64, at: i64) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO recent (factory, issue, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (factory, issue) DO UPDATE SET at = excluded.at",
                params![factory, i(issue), at],
            )?;
            db.execute(
                "DELETE FROM recent WHERE factory = ?1 AND issue NOT IN
                 (SELECT issue FROM recent WHERE factory = ?1 ORDER BY at DESC LIMIT 50)",
                [factory],
            )
            .map(drop)
        })
    }

    /// The person's own commands in `factory`.
    pub fn commands(&self, factory: &str) -> Result<Vec<Command>, StoreFail> {
        let login = self.login.clone();
        self.read(|db| {
            let mut s = db.prepare(
                "SELECT name, text, shared, cid FROM commands WHERE factory = ?1 ORDER BY at",
            )?;
            let rows = s.query_map([factory], |r| {
                Ok(Command {
                    name: r.get(0)?,
                    text: r.get(1)?,
                    shared: r.get::<_, i64>(2)? != 0,
                    cid: r.get(3)?,
                    by: Some(login.clone()),
                    builtin: false,
                })
            })?;
            rows.collect()
        })
    }

    pub fn save_command(&self, factory: &str, c: &Command, at: i64) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO commands (factory, name, text, shared, cid, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (factory, name) DO UPDATE SET text = excluded.text, shared = excluded.shared,
                 cid = excluded.cid",
                params![factory, c.name, c.text, i64::from(c.shared), c.cid, at],
            )
            .map(drop)
        })
    }

    pub fn remove_command(&self, factory: &str, name: &str) -> Result<bool, StoreFail> {
        self.write(|db| {
            db.execute(
                "DELETE FROM commands WHERE factory = ?1 AND name = ?2",
                params![factory, name],
            )
            .map(|n| n > 0)
        })
    }

    /// Records a use and forgets old ones.
    pub fn used(&self, what: Use, amount: u64, at: i64) -> Result<(), StoreFail> {
        self.write(|db| {
            db.execute(
                "INSERT INTO uses (at, what, amount) VALUES (?1, ?2, ?3)",
                params![at, what.word(), i(amount)],
            )?;
            db.execute("DELETE FROM uses WHERE at < ?1", [at - USES_KEPT_MS])
                .map(drop)
        })
    }

    /// Forgets every use, so the limits count from now. Only the fixture's
    /// reset does this.
    pub fn forget_uses(&self) -> Result<(), StoreFail> {
        self.write(|db| db.execute("DELETE FROM uses", []).map(drop))
    }

    /// The sum of `what` since `since`. A count that cannot be read is a
    /// failure, never 0: the caller decides what it means.
    pub fn uses_since(&self, what: Use, since: i64) -> Result<u64, StoreFail> {
        self.read(|db| {
            db.query_row(
                "SELECT COALESCE(SUM(amount), 0) FROM uses WHERE what = ?1 AND at >= ?2",
                params![what.word(), since],
                |r| r.get::<_, i64>(0),
            )
        })
        .map(|n| u64::try_from(n).unwrap_or(u64::MAX))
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
    fn a_summary_writes_the_fields_in_the_order_the_page_has_read_them() {
        let c = Chat {
            cid: "k7m2q9x4a".to_owned(),
            factory: "acme".to_owned(),
            helper: "millwright".to_owned(),
            title: Some("Fix the login".to_owned()),
            kind: ChatKind::Ticket,
            ticket: Some(431),
            draft: None,
            kept: false,
            filed: None,
            pinned_at: Some(5),
            unread: Some("a reply".to_owned()),
            at: 1_700_000_000_000,
            version: 3,
        };
        assert_eq!(
            serde_json::to_string(&c.summary(true, false)).unwrap(),
            concat!(
                r#"{"cid":"k7m2q9x4a","helper":"millwright","title":"Fix the login","kind":"ticket","#,
                r#""ticket":431,"draft":"none","filed":null,"joined":false,"pinned":true,"#,
                r#""unread":"a reply","busy":true,"waiting":false,"at":1700000000000,"version":3}"#
            )
        );
    }

    #[test]
    fn a_chat_kind_reads_as_it_is_written() {
        for k in [ChatKind::Wizard, ChatKind::Ticket, ChatKind::Epic] {
            assert_eq!(ChatKind::of(k.as_str()), Some(k));
            assert_eq!(json!(k), json!(k.as_str()));
        }
        assert_eq!(ChatKind::of("Wizard"), None);
    }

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

    #[test]
    fn a_draft_joined_an_epic_when_its_subs_were_filed_into_it() {
        let mut d: Draft = serde_json::from_str(
            r#"{"kind":"idea","title":"T","body":"B","epic":421,"split":true,"subs":[],"filed":{"number":421,"subs":[425]}}"#,
        )
        .unwrap();
        assert!(d.joined());
        d.filed = Some(Filed {
            number: 426,
            subs: vec![427],
        });
        assert!(!d.joined());
        d.filed = Some(Filed {
            number: 421,
            subs: vec![],
        });
        assert!(!d.joined());
    }
}
