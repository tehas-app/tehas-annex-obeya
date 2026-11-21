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

/// One record of a chat's debug output (D17): when (ms), its kind, its data.
pub type Record = (i64, String, Value);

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
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

impl From<String> for OpenError {
    fn from(why: String) -> OpenError {
        OpenError { newer: false, why }
    }
}

/// Uses are kept two days: enough for a day's count.
const USES_KEPT_MS: i64 = 2 * 86_400_000;

/// The file key of a login: the first 32 hex digits of SHA-256 of the
/// lower-cased login.
pub fn key_of(login: &str) -> String {
    let digest = crate::sha256(login.to_lowercase().as_bytes());
    crate::hex(&digest)[..32].to_owned()
}

fn lock(m: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn err(e: impl std::fmt::Display) -> String {
    format!("the store failed: {e}")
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
    let db = Connection::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    db.busy_timeout(Duration::from_secs(5)).map_err(err)?;
    db.pragma_update(None, "journal_mode", "WAL").map_err(err)?;
    db.pragma_update(None, "foreign_keys", "ON").map_err(err)?;
    db.pragma_update(None, "secure_delete", "ON").map_err(err)?;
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
    )
    .map_err(err)?;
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
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    let have: i64 = tx
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(err)?;
    if have > want {
        return Err(OpenError {
            newer: true,
            why: format!(
                "{}: the store is at schema {have}, newer than this Obeya's {want}; run the newer Obeya",
                path.display()
            ),
        });
    }
    let from = usize::try_from(have.max(0)).unwrap_or(0);
    for step in &steps[from..] {
        step(&tx).map_err(err)?;
    }
    if have != want {
        tx.pragma_update(None, "user_version", want).map_err(err)?;
    }
    tx.commit().map_err(err)?;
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

pub struct Stores {
    root: PathBuf,
    shared: Mutex<Connection>,
    people: Mutex<HashMap<String, Arc<Person>>>,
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
    pub fn as_str(self) -> &'static str {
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

impl Chat {
    /// `none`, `open`, `kept` or `filed`.
    pub fn draft_state(&self) -> &'static str {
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
    pub fn joined(&self) -> bool {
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

impl Serialize for Line {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.page().serialize(s)
    }
}

impl Line {
    /// The line as the page reads it: its data's fields beside its own,
    /// as stored. A choice's action and Obeya's own marks stay here.
    fn page(&self) -> Value {
        let mut v = json!({"seq": self.seq, "at": self.at, "who": self.who, "text": self.text});
        if let Value::Object(fields) = self.data.value() {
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
        v
    }

    /// The helper's choices in it, not yet chosen and not an offer.
    pub fn open_question(&self) -> bool {
        self.data
            .choices
            .as_ref()
            .is_some_and(|c| c.chosen.is_none() && !c.offer)
    }
}

/// Who said a line: the person, their helper, Obeya's note, or a status
/// change of a ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    Person,
    Helper,
    Note,
    Status,
}

impl Speaker {
    pub fn as_str(self) -> &'static str {
        match self {
            Speaker::Person => "person",
            Speaker::Helper => "helper",
            Speaker::Note => "note",
            Speaker::Status => "status",
        }
    }

    fn of(word: &str) -> Option<Speaker> {
        Some(match word {
            "person" => Speaker::Person,
            "helper" => Speaker::Helper,
            "note" => Speaker::Note,
            "status" => Speaker::Status,
            _ => return None,
        })
    }
}

/// What a line carries beside its text. Each field is kept only when it is
/// there, in this order, as the lines have always been stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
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
}

/// Stored data this Obeya does not read: keys it does not know, or a line's
/// data that does not read as [`LineData`], kept as stored so that writing
/// the line again loses nothing and the page is shown it as before.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rest(Map<String, Value>);

fn is_false(b: &bool) -> bool {
    !*b
}

impl LineData {
    /// Stored data read: as its type, or, when it does not read so, kept
    /// whole as it was, with no field read from it. Data that is not a JSON
    /// object reads as none, as unreadable data always has.
    fn of(stored: Option<&str>) -> LineData {
        let Some(Ok(Value::Object(map))) = stored.map(serde_json::from_str) else {
            return LineData::default();
        };
        serde_json::from_value(Value::Object(map.clone())).unwrap_or_else(|_| LineData {
            rest: Rest(map),
            ..LineData::default()
        })
    }

    fn value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({}))
    }

    /// The data as stored: none when there is none.
    fn stored(&self) -> Option<String> {
        (*self != LineData::default()).then(|| self.value().to_string())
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
    pub from: Option<crate::decide::Stage>,
    pub to: Option<crate::decide::Stage>,
    pub by: String,
    pub from_name: String,
    pub to_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    #[serde(default, rename = "try", skip_serializing_if = "Option::is_none")]
    pub try_it: Option<crate::decide::TryIt>,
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
    pub fn joined(&self) -> bool {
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

/// A command, as the page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub text: String,
    pub by: Option<String>,
    pub cid: Option<String>,
    pub shared: bool,
    pub builtin: bool,
}

impl Command {
    pub fn json(&self) -> Value {
        json!({"name": self.name, "text": self.text, "by": self.by, "cid": self.cid,
               "shared": self.shared, "builtin": self.builtin})
    }
}

/// What clearing a person's history removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleared {
    pub chats: u64,
    pub drafts: u64,
    pub pins: u64,
    pub recent: u64,
}

impl Stores {
    /// The stores under `root`, made 0700. Every file is brought to this
    /// Obeya's schema now, so a store a newer Obeya wrote stops it before it
    /// serves a page, not on some person's first visit.
    pub fn open(root: &Path) -> Result<Stores, OpenError> {
        dir(root)?;
        let people = root.join("people");
        dir(&people)?;
        let shared = open(&root.join("obeya.db"), &SHARED_STEPS)?;
        let files = std::fs::read_dir(&people).map_err(|e| format!("{}: {e}", people.display()))?;
        for f in files {
            let path = f.map_err(|e| format!("{}: {e}", people.display()))?.path();
            if path.extension().is_some_and(|x| x == "db") && path.is_file() {
                open_person(&path)?;
            }
        }
        Ok(Stores {
            root: root.to_owned(),
            shared: Mutex::new(shared),
            people: Mutex::new(HashMap::new()),
        })
    }

    /// The store of `login`, opened on first use.
    pub fn person(&self, login: &str) -> Result<Arc<Person>, String> {
        let login = login.to_lowercase();
        let key = key_of(&login);
        let mut people = self.people.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = people.get(&key) {
            return Ok(Arc::clone(p));
        }
        let path = self.root.join("people").join(format!("{key}.db"));
        let conn = open_person(&path).map_err(|e| e.why)?;
        let files = self.root.join("people").join(&key).join("files");
        let p = Arc::new(Person {
            key: key.clone(),
            login: login.clone(),
            conn: Mutex::new(conn),
            files,
            root: self.root.join("people").join(&key),
        });
        lock(&self.shared)
            .execute(
                "INSERT INTO people (key, login, seen) VALUES (?1, ?2, ?3)
                 ON CONFLICT (key) DO UPDATE SET seen = excluded.seen",
                params![key, login, crate::now_ms()],
            )
            .map_err(err)?;
        people.insert(key, Arc::clone(&p));
        Ok(p)
    }

    /// The login of a file key, for a person who has been here.
    pub fn login_of(&self, key: &str) -> Option<String> {
        lock(&self.shared)
            .query_row("SELECT login FROM people WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()
            .ok()
            .flatten()
    }

    pub fn watch(&self, login: &str, factory: &str, issue: u64, cid: &str) -> Result<(), String> {
        lock(&self.shared)
            .execute(
                "INSERT OR IGNORE INTO watch (key, factory, issue, cid) VALUES (?1, ?2, ?3, ?4)",
                params![key_of(login), factory, i(issue), cid],
            )
            .map(drop)
            .map_err(err)
    }

    /// The chats about `issue`: (file key, chat id).
    pub fn watchers(&self, factory: &str, issue: u64) -> Vec<(String, String)> {
        let db = lock(&self.shared);
        let Ok(mut s) = db.prepare("SELECT key, cid FROM watch WHERE factory = ?1 AND issue = ?2")
        else {
            return Vec::new();
        };
        s.query_map(params![factory, i(issue)], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    /// The tickets `login` has a chat about in `factory`.
    pub fn watched(&self, login: &str, factory: &str) -> BTreeSet<u64> {
        let db = lock(&self.shared);
        let Ok(mut s) = db.prepare("SELECT issue FROM watch WHERE key = ?1 AND factory = ?2")
        else {
            return BTreeSet::new();
        };
        s.query_map(params![key_of(login), factory], |r| r.get::<_, i64>(0))
            .map(|rows| {
                rows.filter_map(Result::ok)
                    .filter_map(|n| u64::try_from(n).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn unwatch(&self, login: &str, cid: Option<&str>) -> Result<(), String> {
        let db = lock(&self.shared);
        match cid {
            Some(cid) => db.execute(
                "DELETE FROM watch WHERE key = ?1 AND cid = ?2",
                params![key_of(login), cid],
            ),
            None => db.execute("DELETE FROM watch WHERE key = ?1", [key_of(login)]),
        }
        .map(drop)
        .map_err(err)
    }

    /// The commands others shared in `factory`.
    pub fn shared_commands(&self, factory: &str) -> Vec<Command> {
        let db = lock(&self.shared);
        let Ok(mut s) =
            db.prepare("SELECT name, text, by, cid FROM commands WHERE factory = ?1 ORDER BY at")
        else {
            return Vec::new();
        };
        s.query_map([factory], |r| {
            Ok(Command {
                name: r.get(0)?,
                text: r.get(1)?,
                by: Some(r.get(2)?),
                cid: r.get(3)?,
                shared: true,
                builtin: false,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    /// Shares a command, or stops sharing it when `text` is None.
    pub fn share_command(
        &self,
        factory: &str,
        name: &str,
        by: &str,
        text: Option<(&str, Option<&str>)>,
        at: i64,
    ) -> Result<(), String> {
        let db = lock(&self.shared);
        match text {
            Some((text, cid)) => db.execute(
                "INSERT INTO commands (factory, name, text, by, cid, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (factory, name, by) DO UPDATE SET text = excluded.text, cid = excluded.cid",
                params![factory, name, text, by, cid, at],
            ),
            None => db.execute(
                "DELETE FROM commands WHERE factory = ?1 AND name = ?2 AND by = ?3",
                params![factory, name, by],
            ),
        }
        .map(drop)
        .map_err(err)
    }

    /// Removes one chat of `login` and everything of it: lines, memory
    /// rows, files, pin, draft, then its watch rows. False when it is not
    /// theirs.
    pub fn remove_chat(&self, login: &str, factory: &str, cid: &str) -> Result<bool, String> {
        let p = self.person(login)?;
        let gone = p.remove_chat(factory, cid)?;
        if gone {
            self.unwatch(login, Some(cid))?;
        }
        Ok(gone)
    }

    /// Clears `login`'s history in every factory: chats, lines, drafts,
    /// pins, recently opened tickets, files and memory, then the watch rows,
    /// then the file is vacuumed. Anchors and own commands stay.
    pub fn clear(&self, login: &str) -> Result<Cleared, String> {
        let p = self.person(login)?;
        let out = p.clear()?;
        self.unwatch(login, None)?;
        Ok(out)
    }

    /// Who has been here, as (key, login).
    pub fn people(&self) -> Vec<(String, String)> {
        let db = lock(&self.shared);
        let Ok(mut s) = db.prepare("SELECT key, login FROM people") else {
            return Vec::new();
        };
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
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
    let who = Speaker::of(&who).ok_or_else(|| unknown(2, &who))?;
    Ok(Line {
        seq: u64::try_from(r.get::<_, i64>(0)?).unwrap_or(0),
        at: r.get(1)?,
        who,
        text: r.get(3)?,
        data: LineData::of(data.as_deref()),
    })
}

fn i(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl Person {
    /// The person's database, for one statement or transaction. The memory
    /// index lives here too.
    pub fn with<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, String> {
        let mut db = lock(&self.conn);
        f(&mut db).map_err(err)
    }

    /// Where the person's other files live (attachments, a vipune store).
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn chats(&self, factory: &str) -> Result<Vec<Chat>, String> {
        self.with(|db| {
            let mut s = db.prepare(&format!(
                "SELECT {CHAT_COLUMNS} FROM chats WHERE factory = ?1 ORDER BY at DESC, rowid DESC"
            ))?;
            let rows = s.query_map([factory], chat_of)?;
            rows.collect()
        })
    }

    pub fn chat(&self, factory: &str, cid: &str) -> Result<Option<Chat>, String> {
        self.with(|db| {
            db.query_row(
                &format!("SELECT {CHAT_COLUMNS} FROM chats WHERE factory = ?1 AND cid = ?2"),
                params![factory, cid],
                chat_of,
            )
            .optional()
        })
    }

    /// The person's chat about ticket or epic `n`.
    pub fn chat_about(&self, factory: &str, n: u64) -> Result<Option<Chat>, String> {
        self.with(|db| {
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
    pub fn has_cid(&self, cid: &str) -> Result<bool, String> {
        self.with(|db| {
            db.prepare("SELECT 1 FROM chats WHERE cid = ?1")?
                .exists([cid])
        })
    }

    pub fn add_chat(&self, c: &Chat) -> Result<(), String> {
        self.with(|db| {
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

    pub fn lines(&self, cid: &str) -> Result<Vec<Line>, String> {
        self.with(|db| {
            let mut s = db.prepare(
                "SELECT seq, at, who, text, data FROM lines WHERE cid = ?1 ORDER BY seq",
            )?;
            let rows = s.query_map([cid], line_of)?;
            rows.collect()
        })
    }

    pub fn line(&self, cid: &str, seq: u64) -> Result<Option<Line>, String> {
        self.with(|db| {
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
    ) -> Result<(Line, u32), String> {
        self.with(|db| {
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
    pub fn set_line_data(&self, cid: &str, seq: u64, data: &LineData) -> Result<u32, String> {
        self.with(|db| {
            db.execute(
                "UPDATE lines SET data = ?3 WHERE cid = ?1 AND seq = ?2",
                params![cid, i(seq), data.value().to_string()],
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
    ) -> Result<Vec<Line>, String> {
        self.with(|db| {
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
                    who: *who,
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
    pub fn turn_started(&self, cid: &str) -> Result<(), String> {
        self.with(|db| {
            db.execute(
                "UPDATE chats SET waiting = waiting + 1 WHERE cid = ?1",
                [cid],
            )
            .map(drop)
        })
    }

    pub fn turn_ended(&self, cid: &str) -> Result<(), String> {
        self.with(|db| {
            db.execute(
                "UPDATE chats SET waiting = MAX(waiting - 1, 0) WHERE cid = ?1",
                [cid],
            )
            .map(drop)
        })
    }

    /// The chats with a turn under way, as the file says.
    pub fn turns_under_way(&self) -> Result<Vec<String>, String> {
        self.with(|db| {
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
    ) -> Result<Vec<String>, String> {
        let (who, text, data) = line;
        self.with(|db| {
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
                    params![cid, at, who.as_str(), text, data.value().to_string()],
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
    pub fn bump(&self, cid: &str, seen: u32) -> Result<Result<u32, Stale>, String> {
        self.with(|db| {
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
    /// `decide::choice_press` on the version the caller saw and the chat as
    /// it is. Checked and marked in one transaction, so two presses never
    /// both take it. The line as marked and the chat's new version.
    pub fn claim_choice(
        &self,
        cid: &str,
        seen: u32,
        seq: u64,
        choice: &str,
    ) -> Result<Result<(Line, u32), Claim>, String> {
        self.with(|db| {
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
            let facts: Vec<crate::decide::LineFacts> = lines
                .iter()
                .map(|l| crate::decide::LineFacts {
                    seq: l.seq,
                    who: l.who.as_str(),
                    choices: l.data.choices.is_some(),
                    chosen: l.data.choices.as_ref().is_some_and(|c| c.chosen.is_some()),
                })
                .collect();
            let at = crate::decide::choice_now(&facts, seq);
            match crate::decide::choice_press(seen, now, at) {
                crate::decide::ChoicePress::Go => {}
                crate::decide::ChoicePress::Closed => return Ok(Err(Claim::Closed)),
                crate::decide::ChoicePress::Stale => return Ok(Err(Claim::Stale(now))),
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
                params![cid, i(seq), line.data.value().to_string()],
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
    fn set(&self, cid: &str, column: &str, value: &dyn rusqlite::ToSql) -> Result<u32, String> {
        self.with(|db| {
            db.execute(
                &format!("UPDATE chats SET {column} = ?2, version = version + 1 WHERE cid = ?1"),
                params![cid, value],
            )?;
            db.query_row("SELECT version FROM chats WHERE cid = ?1", [cid], |r| {
                r.get(0)
            })
        })
    }

    pub fn set_title(&self, cid: &str, title: &str) -> Result<u32, String> {
        self.set(cid, "title", &title)
    }

    pub fn set_unread(&self, cid: &str, unread: Option<&str>) -> Result<u32, String> {
        self.set(cid, "unread", &unread)
    }

    pub fn set_draft(&self, cid: &str, draft: Option<&Draft>) -> Result<u32, String> {
        self.set(cid, "draft", &draft.map(|d| json!(d).to_string()))
    }

    pub fn set_kept(&self, cid: &str, kept: bool) -> Result<u32, String> {
        self.set(cid, "kept", &i64::from(kept))
    }

    pub fn set_filed(&self, cid: &str, n: u64) -> Result<u32, String> {
        self.set(cid, "filed", &i(n))
    }

    pub fn set_pinned(&self, cid: &str, at: Option<i64>) -> Result<u32, String> {
        self.set(cid, "pinned_at", &at)
    }

    /// The chat moved to the top without a new line.
    pub fn touch(&self, cid: &str, at: i64) -> Result<u32, String> {
        self.set(cid, "at", &at)
    }

    /// Pinned chats of `factory`, in pin order.
    pub fn pins(&self, factory: &str) -> Result<Vec<String>, String> {
        self.with(|db| {
            let mut s = db.prepare(
                "SELECT cid FROM chats WHERE factory = ?1 AND pinned_at IS NOT NULL ORDER BY pinned_at",
            )?;
            let rows = s.query_map([factory], |r| r.get(0))?;
            rows.collect()
        })
    }

    fn remove_chat(&self, factory: &str, cid: &str) -> Result<bool, String> {
        let ids: Vec<String> = self.with(|db| {
            let mut s = db.prepare("SELECT id FROM files WHERE cid = ?1")?;
            let rows = s.query_map([cid], |r| r.get(0))?;
            rows.collect()
        })?;
        let gone = self.with(|db| {
            let tx = db.transaction()?;
            let n = tx.execute(
                "DELETE FROM chats WHERE factory = ?1 AND cid = ?2",
                params![factory, cid],
            )?;
            tx.execute("DELETE FROM memory WHERE cid = ?1", [cid])?;
            tx.commit()?;
            checkpoint(db)?;
            Ok(n > 0)
        })?;
        for id in ids {
            let _ = std::fs::remove_file(self.files.join(&id));
        }
        Ok(gone)
    }

    fn clear(&self) -> Result<Cleared, String> {
        let out = self.with(|db| {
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
                 DELETE FROM memory; DELETE FROM recent;",
            )?;
            tx.commit()?;
            Ok(out)
        })?;
        self.with(|db| {
            db.execute_batch("VACUUM")?;
            checkpoint(db)
        })?;
        let _ = std::fs::remove_dir_all(&self.files);
        Ok(out)
    }

    /// Keeps one record of chat `cid` for its debug output (D17): `kind`
    /// "given" or "sent", at `at` ms.
    pub fn record(&self, cid: &str, at: i64, kind: &str, data: &Value) -> Result<(), String> {
        self.with(|db| {
            db.execute(
                "INSERT INTO records (cid, at, kind, data) VALUES (?1, ?2, ?3, ?4)",
                params![cid, at, kind, data.to_string()],
            )
            .map(drop)
        })
    }

    /// The records of chat `cid`, oldest first.
    pub fn records(&self, cid: &str) -> Result<Vec<Record>, String> {
        self.with(|db| {
            let mut s =
                db.prepare("SELECT at, kind, data FROM records WHERE cid = ?1 ORDER BY at, rowid")?;
            let rows = s.query_map([cid], |r| {
                let data: String = r.get(2)?;
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    // A row that does not parse is kept as unread, so
                    // what shows it can say so.
                    serde_json::from_str(&data).unwrap_or_else(|_| json!({"unread": true})),
                ))
            })?;
            rows.collect()
        })
    }

    pub fn anchors(&self, factory: &str) -> Result<(bool, bool), String> {
        self.with(|db| {
            db.query_row(
                "SELECT tasks, milestones FROM anchors WHERE factory = ?1",
                [factory],
                |r| Ok((r.get::<_, i64>(0)? != 0, r.get::<_, i64>(1)? != 0)),
            )
            .optional()
            .map(Option::unwrap_or_default)
        })
    }

    pub fn set_anchors(&self, factory: &str, tasks: bool, milestones: bool) -> Result<(), String> {
        self.with(|db| {
            db.execute(
                "INSERT INTO anchors (factory, tasks, milestones) VALUES (?1, ?2, ?3)
                 ON CONFLICT (factory) DO UPDATE SET tasks = excluded.tasks, milestones = excluded.milestones",
                params![factory, i64::from(tasks), i64::from(milestones)],
            )
            .map(drop)
        })
    }

    /// Whether the tour was offered to the person.
    pub fn toured(&self) -> Result<bool, String> {
        self.with(|db| db.query_row("SELECT EXISTS (SELECT 1 FROM toured)", [], |r| r.get(0)))
    }

    /// Marks the tour offered at `at`, or, with `None`, not yet offered.
    pub fn set_toured(&self, at: Option<i64>) -> Result<(), String> {
        self.with(|db| {
            db.execute("DELETE FROM toured", [])?;
            if let Some(at) = at {
                db.execute("INSERT INTO toured (at) VALUES (?1)", [at])?;
            }
            Ok(())
        })
    }

    /// Recently opened tickets, newest first, at most 50.
    pub fn recent(&self, factory: &str) -> Result<Vec<(u64, i64)>, String> {
        self.with(|db| {
            let mut s = db.prepare(
                "SELECT issue, at FROM recent WHERE factory = ?1 ORDER BY at DESC LIMIT 50",
            )?;
            let rows = s.query_map([factory], |r| {
                Ok((u64::try_from(r.get::<_, i64>(0)?).unwrap_or(0), r.get(1)?))
            })?;
            rows.collect()
        })
    }

    pub fn opened(&self, factory: &str, issue: u64, at: i64) -> Result<(), String> {
        self.with(|db| {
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
    pub fn commands(&self, factory: &str) -> Result<Vec<Command>, String> {
        let login = self.login.clone();
        self.with(|db| {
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

    pub fn save_command(&self, factory: &str, c: &Command, at: i64) -> Result<(), String> {
        self.with(|db| {
            db.execute(
                "INSERT INTO commands (factory, name, text, shared, cid, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (factory, name) DO UPDATE SET text = excluded.text, shared = excluded.shared,
                 cid = excluded.cid",
                params![factory, c.name, c.text, i64::from(c.shared), c.cid, at],
            )
            .map(drop)
        })
    }

    pub fn remove_command(&self, factory: &str, name: &str) -> Result<bool, String> {
        self.with(|db| {
            db.execute(
                "DELETE FROM commands WHERE factory = ?1 AND name = ?2",
                params![factory, name],
            )
            .map(|n| n > 0)
        })
    }

    /// Records a use (`message` or `tokens`) and forgets old ones.
    pub fn used(&self, what: &str, amount: u64, at: i64) -> Result<(), String> {
        self.with(|db| {
            db.execute(
                "INSERT INTO uses (at, what, amount) VALUES (?1, ?2, ?3)",
                params![at, what, i(amount)],
            )?;
            db.execute("DELETE FROM uses WHERE at < ?1", [at - USES_KEPT_MS])
                .map(drop)
        })
    }

    /// Forgets every use, so the limits count from now. Only the fixture's
    /// reset does this.
    pub fn forget_uses(&self) -> Result<(), String> {
        self.with(|db| db.execute("DELETE FROM uses", []).map(drop))
    }

    /// The sum of `what` since `since`. A count that cannot be read is more
    /// than any limit, never 0.
    pub fn uses_since(&self, what: &str, since: i64) -> u64 {
        self.with(|db| {
            db.query_row(
                "SELECT COALESCE(SUM(amount), 0) FROM uses WHERE what = ?1 AND at >= ?2",
                params![what, since],
                |r| r.get::<_, i64>(0),
            )
        })
        .map_or(u64::MAX, |n| u64::try_from(n).unwrap_or(u64::MAX))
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
    ) -> Result<(), String> {
        dir(&self.files)?;
        let path = self.files.join(id);
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, bytes))
            .map_err(|e| format!("a file could not be kept: {:?}", e.kind()))?;
        self.with(|db| {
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
    pub fn files(&self, cid: &str, ids: &[String]) -> Result<Vec<File>, String> {
        let mut out = Vec::new();
        for id in ids {
            let row = self.with(|db| {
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

    /// A line's data as stored, read and written again.
    fn again(stored: &str) -> (LineData, String) {
        let data = LineData::of(Some(stored));
        let back = data.stored().unwrap_or_default();
        (data, back)
    }

    /// The shapes the writers store, each read as its type with nothing
    /// left over, and written back as it was.
    #[test]
    fn stored_lines_read_as_their_types_and_write_back_the_same() {
        let stored = [
            // A helper's answer: a question, a press, a point and a change,
            // shaped (turn.rs).
            r#"{"choices":{"offer":false,"items":[{"id":"c1","label":"Yes","enabled":true,"why":null,"action":{"kind":"reply"}},{"id":"c2","label":"Hold it","enabled":false,"why":"It is frozen.","action":{"kind":"press","n":431,"act":{"kind":"hold","reason":"Waits on the design"}}}],"chosen":null},"press":{"action":{"kind":"hold","reason":"Waits on the design"},"label":"Hold it","n":431},"adds":{"n":431,"point":"Say when.","shaped":["Spec interview"]},"edit":{"n":431,"titleWas":"Old","title":"New","was":"Was.","body":"Is.","base":"b1","state":"open","shaped":["Spec interview"]},"shaped":["Spec interview"]}"#,
            // Every action a choice has had.
            r#"{"choices":{"offer":true,"items":[{"id":"c1","label":"a","enabled":true,"why":null,"action":{"kind":"again"}},{"id":"c2","label":"b","enabled":true,"why":null,"action":{"kind":"keep"}},{"id":"c3","label":"c","enabled":true,"why":null,"action":{"kind":"plan"}},{"id":"c4","label":"d","enabled":true,"why":null,"action":{"kind":"change","n":5}},{"id":"c5","label":"e","enabled":true,"why":null,"action":{"kind":"text","n":5,"point":"P."}},{"id":"c6","label":"f","enabled":true,"why":null,"action":{"kind":"move","pin":{"epic":421},"to":"next","n":422}},{"id":"c7","label":"g","enabled":true,"why":null,"action":{"kind":"move","pin":{"issue":7},"to":"backlog","n":7}},{"id":"c8","label":"h","enabled":true,"why":null,"action":{"kind":"open","n":9}},{"id":"c9","label":"i","enabled":true,"why":null,"action":{"kind":"continue","cid":"k7m2q9x4a"}},{"id":"c10","label":"j","enabled":true,"why":null,"action":{"kind":"continue","cid":"k7m2q9x4a","seq":3}},{"id":"c11","label":"k","enabled":true,"why":null,"action":{"kind":"sendto","cid":"k7m2q9x4a","seq":3}},{"id":"c12","label":"l","enabled":true,"why":null,"action":{"kind":"share","name":"standup"}},{"id":"c13","label":"m","enabled":true,"why":null,"action":{"kind":"press","n":3,"act":{"kind":"answer","choice":"Yes"}}},{"id":"c14","label":"n","enabled":true,"why":null,"action":{"kind":"press","n":3,"act":{"kind":"reply","text":"Fine."}}}],"chosen":"c2"}}"#,
            // The draft card (turn.rs, web/api.rs), filed.
            r#"{"draft":{"kind":"idea","title":"T","body":"B","epic":null,"split":true,"subs":[{"title":"a","body":"b","on":false}],"filed":{"number":436,"subs":[437]},"shaped":{"skills":["p@c:i"],"labels":["Spec"]}}}"#,
            r#"{"draft":{"kind":"problem","title":"T","body":"B","epic":421,"split":false,"subs":[],"filed":null}}"#,
            // The person's line with files, kept for later (web/api.rs, tools.rs).
            r#"{"files":[{"id":"f1","name":"a.png","kind":"image/png","size":12}],"queued":"waiting"}"#,
            r#"{"shaped":["Spec"],"queued":"answered"}"#,
            // Notes (web/chat.rs).
            r#"{"pressed":{"n":431,"kind":"answer","choice":"Yes","at":5}}"#,
            r#"{"pressed":{"n":431,"kind":"top","choice":null,"at":5}}"#,
            r#"{"internal":{"millwright":"m-1"}}"#,
            // Status lines (web/chat.rs).
            r#"{"status":{"n":440,"from":"build","to":"review","by":"person","fromName":"Being built","toName":"Ready to merge","says":"Waits on a review","try":{"url":"https://p.test/440","host":"p.test"}}}"#,
            r#"{"status":{"n":440,"from":"review","to":"review","by":"factory","fromName":"Ready to merge","toName":"Ready to merge","try":{"url":"https://p.test/440","host":"p.test"},"previewUp":true}}"#,
            r#"{"status":{"n":440,"from":null,"to":"queue","by":"factory","fromName":"Somewhere","toName":"In the queue"}}"#,
        ];
        for s in stored {
            let (data, back) = again(s);
            assert_eq!(data.rest, Rest::default(), "all of it read: {s}");
            assert_eq!(back, s);
        }
    }

    /// A failed turn's line was written with `chosen` before `items`: it
    /// reads the same, and is written back in the order of the others.
    #[test]
    fn a_failed_line_reads_and_writes_its_choices_in_one_order() {
        let (data, back) = again(
            r#"{"failed":true,"choices":{"offer":true,"chosen":null,"items":[{"id":"c1","label":"Try again","enabled":true,"why":null,"action":{"kind":"again"}}]}}"#,
        );
        assert!(data.failed);
        assert_eq!(
            data.choices.map(|c| c.items[0].action.clone()),
            Some(Action::Again)
        );
        assert_eq!(
            back,
            r#"{"failed":true,"choices":{"offer":true,"items":[{"id":"c1","label":"Try again","enabled":true,"why":null,"action":{"kind":"again"}}],"chosen":null}}"#
        );
    }

    /// A key this Obeya does not know is kept; data that does not read is
    /// kept whole and none of it is read, as unreadable.
    #[test]
    fn what_does_not_read_is_kept_as_it_was() {
        let (data, back) = again(r#"{"queued":"waiting","later":{"x":1}}"#);
        assert_eq!(data.queued, Some(Queued::Waiting));
        assert_eq!(back, r#"{"queued":"waiting","later":{"x":1}}"#);
        for odd in [
            r#"{"choices":{"offer":"no"},"queued":"waiting"}"#,
            r#"{"choices":{"offer":true,"items":[{"id":"c1","label":"a","enabled":true,"why":null,"action":{"kind":"dance"}}],"chosen":null}}"#,
            r#"{"failed":"yes"}"#,
        ] {
            let (data, back) = again(odd);
            assert_eq!(data.queued, None);
            assert!(data.choices.is_none() && !data.failed);
            assert_eq!(back, odd);
        }
        assert_eq!(LineData::default().stored(), None);
        for unread in [None, Some("{"), Some("[1]"), Some("null")] {
            assert_eq!(LineData::of(unread), LineData::default());
        }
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
            assert_eq!(Speaker::of(w.as_str()), Some(w));
            assert_eq!(json!(w), json!(w.as_str()));
        }
        assert_eq!(Speaker::of("Person"), None);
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
