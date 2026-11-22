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
    /// `wizard`, `ticket` or `epic`.
    pub kind: String,
    pub ticket: Option<u64>,
    pub draft: Option<Value>,
    pub kept: bool,
    pub filed: Option<u64>,
    pub pinned_at: Option<i64>,
    pub unread: Option<String>,
    pub at: i64,
    pub version: u32,
}

impl Chat {
    /// `none`, `open`, `kept` or `filed`.
    pub fn draft_state(&self) -> &'static str {
        match &self.draft {
            None => "none",
            Some(d) if !d["filed"].is_null() => "filed",
            Some(_) if self.kept => "kept",
            Some(_) => "open",
        }
    }

    /// The draft's sub-tickets were filed into an existing epic, with no
    /// parent of their own: `filed` is then the epic, and the chat is about
    /// it.
    pub fn joined(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| {
            let f = &d["filed"];
            !f["number"].is_null()
                && f["number"] == d["epic"]
                && f["subs"].as_array().is_some_and(|s| !s.is_empty())
        })
    }
}

/// One line of a chat.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub seq: u64,
    pub at: i64,
    /// `person`, `helper`, `note` or `status`.
    pub who: String,
    pub text: String,
    /// Files, choices, a press, a draft, a status change, a queued mark.
    pub data: Value,
}

impl Line {
    /// The line as the page reads it. A choice's action stays here.
    pub fn json(&self) -> Value {
        let mut v = json!({"seq": self.seq, "at": self.at, "who": self.who, "text": self.text});
        if let Value::Object(fields) = &self.data {
            for (k, field) in fields {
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
        let c = &self.data["choices"];
        c.is_object() && c["chosen"].is_null() && c["offer"] != json!(true)
    }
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

    /// The commands shared in `factory`. They carry nothing of their
    /// authors' own chats (AGENTS rule 3).
    pub fn shared_commands(&self, factory: &str) -> Vec<Command> {
        let db = lock(&self.shared);
        let Ok(mut s) =
            db.prepare("SELECT name, text, by FROM commands WHERE factory = ?1 ORDER BY at")
        else {
            return Vec::new();
        };
        s.query_map([factory], |r| {
            Ok(Command {
                name: r.get(0)?,
                text: r.get(1)?,
                by: Some(r.get(2)?),
                cid: None,
                shared: true,
                builtin: false,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    /// Shares a command, or stops sharing it when `text` is None. The chat
    /// it was made in stays the author's own, so it is not kept here.
    pub fn share_command(
        &self,
        factory: &str,
        name: &str,
        by: &str,
        text: Option<&str>,
        at: i64,
    ) -> Result<(), String> {
        let db = lock(&self.shared);
        match text {
            Some(text) => db.execute(
                "INSERT INTO commands (factory, name, text, by, cid, at) VALUES (?1, ?2, ?3, ?4, NULL, ?5)
                 ON CONFLICT (factory, name, by) DO UPDATE SET text = excluded.text, cid = NULL",
                params![factory, name, text, by, at],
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
    /// rows, files, pin, draft, the commands' note of it, then its watch
    /// rows and any shared command's. False when it is not theirs.
    pub fn remove_chat(&self, login: &str, factory: &str, cid: &str) -> Result<bool, String> {
        let p = self.person(login)?;
        let gone = p.remove_chat(factory, cid)?;
        if gone {
            self.unwatch(login, Some(cid))?;
            self.unnote(login, Some(cid))?;
        }
        Ok(gone)
    }

    /// Forgets the chat a shared command of `login` was made in: `cid`, or
    /// every one. An older Obeya kept it with the command.
    fn unnote(&self, login: &str, cid: Option<&str>) -> Result<(), String> {
        let db = lock(&self.shared);
        match cid {
            Some(cid) => db.execute(
                "UPDATE commands SET cid = NULL WHERE by = ?1 AND cid = ?2",
                params![login, cid],
            ),
            None => db.execute(
                "UPDATE commands SET cid = NULL WHERE by = ?1 AND cid IS NOT NULL",
                [login],
            ),
        }
        .map(drop)
        .map_err(err)
    }

    /// Clears `login`'s history in every factory: chats, lines, drafts,
    /// pins, recently opened tickets, files and memory, then the watch rows,
    /// then the file is vacuumed. Anchors and own commands stay, without
    /// the chats they were made in, here and in what is shared.
    pub fn clear(&self, login: &str) -> Result<Cleared, String> {
        let p = self.person(login)?;
        let out = p.clear()?;
        self.unwatch(login, None)?;
        self.unnote(login, None)?;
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

fn chat_of(r: &rusqlite::Row) -> rusqlite::Result<Chat> {
    let draft: Option<String> = r.get(6)?;
    Ok(Chat {
        cid: r.get(0)?,
        factory: r.get(1)?,
        helper: r.get(2)?,
        title: r.get(3)?,
        kind: r.get(4)?,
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
    Ok(Line {
        seq: u64::try_from(r.get::<_, i64>(0)?).unwrap_or(0),
        at: r.get(1)?,
        who: r.get(2)?,
        text: r.get(3)?,
        data: data
            .and_then(|d| serde_json::from_str(&d).ok())
            .unwrap_or_else(|| json!({})),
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
                    c.kind,
                    c.ticket.map(i),
                    c.draft.as_ref().map(Value::to_string),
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
        who: &str,
        text: &str,
        data: Value,
    ) -> Result<(Line, u32), String> {
        self.with(|db| {
            let tx = db.transaction()?;
            let seq: i64 = tx.query_row(
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM lines WHERE cid = ?1",
                [cid],
                |r| r.get(0),
            )?;
            let stored = (!data.as_object().is_none_or(Map::is_empty)).then(|| data.to_string());
            tx.execute(
                "INSERT INTO lines (cid, seq, at, who, text, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![cid, seq, at, who, text, stored],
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
                    who: who.to_owned(),
                    text: text.to_owned(),
                    data,
                },
                version,
            ))
        })
    }

    /// A line's data replaced, and the chat's version up.
    pub fn set_line_data(&self, cid: &str, seq: u64, data: &Value) -> Result<u32, String> {
        self.with(|db| {
            db.execute(
                "UPDATE lines SET data = ?3 WHERE cid = ?1 AND seq = ?2",
                params![cid, i(seq), data.to_string()],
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
        lines: &[(&str, &str, Value)],
        draft: Option<(&Value, Option<&str>)>,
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
                let stored =
                    (!data.as_object().is_none_or(Map::is_empty)).then(|| data.to_string());
                tx.execute(
                    "INSERT INTO lines (cid, seq, at, who, text, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![cid, seq, at, who, text, stored],
                )?;
                out.push(Line {
                    seq: u64::try_from(seq).unwrap_or(0),
                    at,
                    who: (*who).to_owned(),
                    text: (*text).to_owned(),
                    data: data.clone(),
                });
            }
            if let Some((d, title)) = draft {
                tx.execute(
                    "UPDATE chats SET draft = ?2, kept = 0, title = COALESCE(?3, title) WHERE cid = ?1",
                    params![cid, d.to_string(), title],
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
    pub fn cut_turns(&self, at: i64, line: (&str, &str, &Value)) -> Result<Vec<String>, String> {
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
                    params![cid, at, who, text, data.to_string()],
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
                    who: &l.who,
                    choices: l.data["choices"].is_object(),
                    chosen: !l.data["choices"]["chosen"].is_null(),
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
            line.data["choices"]["chosen"] = json!(choice);
            tx.execute(
                "UPDATE lines SET data = ?3 WHERE cid = ?1 AND seq = ?2",
                params![cid, i(seq), line.data.to_string()],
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

    pub fn set_draft(&self, cid: &str, draft: Option<&Value>) -> Result<u32, String> {
        self.set(cid, "draft", &draft.map(Value::to_string))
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
            tx.execute("UPDATE commands SET cid = NULL WHERE cid = ?1", [cid])?;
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
                 DELETE FROM memory; DELETE FROM recent; UPDATE commands SET cid = NULL;",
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
    pub fn files(&self, cid: &str, ids: &[String]) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for id in ids {
            let row = self.with(|db| {
                db.query_row(
                    "SELECT id, name, kind, size FROM files WHERE cid = ?1 AND id = ?2",
                    params![cid, id],
                    |r| {
                        Ok(
                            json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
                                  "kind": r.get::<_, String>(2)?, "size": r.get::<_, i64>(3)?}),
                        )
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
