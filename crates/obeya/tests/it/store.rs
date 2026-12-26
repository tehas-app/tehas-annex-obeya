use std::os::unix::fs::PermissionsExt as _;
use std::time::{Duration, Instant};

use obeya_core::asks::DraftKind;
use obeya_port::memory::{Doc, Find, Index as _};
use obeya_port::store::Shared;
use obeya_port::store::{
    Action, Chat, ChatKind, Chats, Choices, Command, Draft, Fail as StoreFail, Given, Holding,
    Line, LineData, Queued, RecordData, RecordKind, Records, Refused, Removal, Rest, Sent, Speaker,
    Stale, StoredDraft, Use,
};
use obeya_store::{PERSON_VERSION, Person, SHARED_VERSION, SqliteStore, StoreFailOf};

use crate::common::{FakeStore, TestDir, own};

// The adapter's contract test is the one place a test reads or writes the
// stores' files as SQL. It opens them beside the store's own connection;
// other tests ask for a failure play or an old file by name below.

/// A person's file, opened beside the store's own connection.
fn raw(p: &Person) -> rusqlite::Connection {
    let c = rusqlite::Connection::open(p.root().with_extension("db")).unwrap();
    c.busy_timeout(Duration::from_secs(5)).unwrap();
    c
}

/// The shared file under `root`, opened beside the store's own connection.
fn raw_shared(root: &std::path::Path) -> rusqlite::Connection {
    let c = rusqlite::Connection::open(root.join("obeya.db")).unwrap();
    c.busy_timeout(Duration::from_secs(5)).unwrap();
    c
}

/// SQL on a person's file, for the contract tests below.
trait Raw {
    fn with<T>(
        &self,
        f: impl FnOnce(&mut rusqlite::Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T>;
}

impl Raw for Person {
    fn with<T>(
        &self,
        f: impl FnOnce(&mut rusqlite::Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        f(&mut raw(self))
    }
}

/// A failure play: lines whose text is `boom` cannot be kept in `login`'s
/// file.
pub(crate) fn break_lines(stores: &SqliteStore, login: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute_batch(
            "CREATE TRIGGER boom BEFORE INSERT ON lines WHEN NEW.text = 'boom'
             BEGIN SELECT RAISE(ABORT, 'boom'); END;",
        )
        .unwrap();
}

/// An old file the other way round: the stores under `state`, with alice's
/// file in them, as a newer Obeya left them. `shared` marks `obeya.db` as
/// at a later schema, else alice's own file.
pub(crate) fn newer_store(state: &std::path::Path, shared: bool) {
    let s = SqliteStore::open(state, obeya::clock::now_ms).unwrap();
    s.person(&own("alice")).unwrap();
    drop(s);
    let path = if shared {
        state.join("obeya.db")
    } else {
        person_file(state, "alice")
    };
    rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
}

/// A failure play: the write lock on `login`'s file under `state`, held
/// until it is dropped, so each write to the file waits out its busy time.
pub(crate) fn write_locked(state: &std::path::Path, login: &str) -> impl Sized + use<> {
    let c = rusqlite::Connection::open(person_file(state, login)).unwrap();
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    c
}

/// When the tour was offered to `login`, every row of it, from a file that
/// SQLite finds whole.
pub(crate) fn toured_rows(state: &std::path::Path, login: &str) -> Vec<i64> {
    let c = rusqlite::Connection::open(person_file(state, login)).unwrap();
    let whole: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(whole, "ok");
    c.prepare("SELECT at FROM toured")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// A failure play: chat `cid` in `login`'s file has a row that cannot be
/// read, while new chats can still be kept beside it.
pub(crate) fn garble_chat(stores: &SqliteStore, login: &str, cid: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute("UPDATE chats SET at = 'soon' WHERE cid = ?1", [cid])
        .unwrap();
}

/// A failure play: the lines of chat `cid` in `login`'s file cannot be
/// read.
pub(crate) fn garble_lines(stores: &SqliteStore, login: &str, cid: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute("UPDATE lines SET at = 'soon' WHERE cid = ?1", [cid])
        .unwrap();
}

/// A failure play: one of `login`'s own commands in `factory` has a row
/// that cannot be read.
pub(crate) fn garble_commands(stores: &SqliteStore, login: &str, factory: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute(
            "INSERT INTO commands (factory, name, text, shared, cid, at) VALUES (?1, 'weekly', 'x', 'yes', NULL, 1)",
            [factory],
        )
        .unwrap();
}

/// A failure play: one of `login`'s recently opened tickets in `factory`
/// has a row that cannot be read.
pub(crate) fn garble_recent(stores: &SqliteStore, login: &str, factory: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute(
            "INSERT INTO recent (factory, issue, at) VALUES (?1, 431, 'soon')",
            [factory],
        )
        .unwrap();
}

/// A failure play: file `id` of chat `cid` in `login`'s file has a row
/// that cannot be read.
pub(crate) fn garble_file(stores: &SqliteStore, login: &str, cid: &str, id: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute(
            "INSERT INTO files (id, cid, name, kind, size, at) VALUES (?1, ?2, 'a.txt', 'text/plain', 'big', 1)",
            [id, cid],
        )
        .unwrap();
}

/// A failure play: chat `cid` in `login`'s file is pinned under an id that
/// cannot be read, so the person's pins cannot be read.
pub(crate) fn garble_pin(stores: &SqliteStore, login: &str, cid: &str) {
    let db = raw(&stores.person(&own(login)).unwrap());
    db.execute_batch("PRAGMA foreign_keys = OFF").unwrap();
    db.execute(
        "UPDATE chats SET cid = X'00', pinned_at = 1 WHERE cid = ?1",
        [cid],
    )
    .unwrap();
}

/// A failure play: `login`'s file takes everything but a chat kept,
/// pinned or unpinned.
pub(crate) fn refuse_marks(stores: &SqliteStore, login: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute_batch(
            "CREATE TRIGGER marks_full BEFORE UPDATE OF kept, pinned_at ON chats BEGIN SELECT RAISE(FAIL, 'full'); END;",
        )
        .unwrap();
}

/// A failure play: `login`'s file takes everything but a chat's draft or
/// its filed number.
pub(crate) fn refuse_filed(stores: &SqliteStore, login: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute_batch(
            "CREATE TRIGGER filed_full BEFORE UPDATE OF draft, filed ON chats BEGIN SELECT RAISE(FAIL, 'full'); END;",
        )
        .unwrap();
}

/// A failure play: `login`'s file takes everything but a note line.
pub(crate) fn refuse_notes(stores: &SqliteStore, login: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute_batch(
            "CREATE TRIGGER notes_full BEFORE INSERT ON lines WHEN NEW.who = 'note' BEGIN SELECT RAISE(FAIL, 'full'); END;",
        )
        .unwrap();
}

/// A failure play: `login`'s file takes no change to a line's data.
pub(crate) fn refuse_line_data(stores: &SqliteStore, login: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute_batch(
            "CREATE TRIGGER line_data_full BEFORE UPDATE OF data ON lines BEGIN SELECT RAISE(FAIL, 'full'); END;",
        )
        .unwrap();
}

/// A failure play: `login`'s file has lost its count of uses.
pub(crate) fn lose_uses(stores: &SqliteStore, login: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute_batch("DROP TABLE uses")
        .unwrap();
}

/// How many chats `login`'s file keeps, whether they read or not.
pub(crate) fn chats_kept(stores: &SqliteStore, login: &str) -> i64 {
    raw(&stores.person(&own(login)).unwrap())
        .query_row("SELECT count(*) FROM chats", [], |r| r.get(0))
        .unwrap()
}

/// A failure play: `login`'s file takes everything but a use.
pub(crate) fn refuse_uses(stores: &SqliteStore, login: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute_batch(
            "CREATE TRIGGER uses_full BEFORE INSERT ON uses BEGIN SELECT RAISE(FAIL, 'full'); END;",
        )
        .unwrap();
}

/// A failure play: `login`'s file no longer has its files table, so the
/// kept totals cannot be read. The rows stay as `files_old`.
pub(crate) fn break_files(stores: &SqliteStore, login: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute_batch("ALTER TABLE files RENAME TO files_old")
        .unwrap();
}

/// How many file rows `login`'s broken file still keeps.
pub(crate) fn files_rows_kept(stores: &SqliteStore, login: &str) -> i64 {
    raw(&stores.person(&own(login)).unwrap())
        .query_row("SELECT COUNT(*) FROM files_old", [], |r| r.get(0))
        .unwrap()
}

/// A line kept by a later Obeya: a kind and fields this one does not know.
pub(crate) fn later_line(stores: &SqliteStore, login: &str, cid: &str, data: &str) {
    raw(&stores.person(&own(login)).unwrap())
        .execute(
            "INSERT INTO lines (cid, seq, at, who, text, data) VALUES (?1, 1, 5, 'card', 'Two builds this week.', ?2)",
            [cid, data],
        )
        .unwrap();
}

/// `n` chats of six lines each in `login`'s file, each line in the memory
/// index too, written in one go.
pub(crate) fn many_chats(stores: &SqliteStore, login: &str, n: i64) {
    let mut db = raw(&stores.person(&own(login)).unwrap());
    let tx = db.transaction().unwrap();
    for i in 0..n {
        let cid = format!("c{i:08}");
        tx.execute(
            "INSERT INTO chats (cid, factory, helper, title, kind, at) VALUES (?1, 'acme', 'Puolukka', ?2, 'wizard', ?3)",
            rusqlite::params![cid, format!("Chat {i} about the footer"), i],
        )
        .unwrap();
        for seq in 1..=6_i64 {
            let (who, text) = if seq % 2 == 1 {
                (
                    "person",
                    format!(
                        "How do the rate limits work for release {i}, and the footer on phones? Item {seq}."
                    ),
                )
            } else {
                (
                    "helper",
                    format!(
                        "The limits count messages per person; ticket {} waits for a plan. Step {seq}.",
                        400 + i % 60
                    ),
                )
            };
            tx.execute(
                "INSERT INTO lines (cid, seq, at, who, text) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![cid, seq, i, who, text],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO memory (text, factory, cid, seq, at, who) VALUES (?1, 'acme', ?2, ?3, ?4, ?5)",
                rusqlite::params![text, cid, seq, i, who],
            )
            .unwrap();
        }
    }
    tx.commit().unwrap();
}

/// A failure play: the shared file's commands cannot be read.
pub(crate) fn break_shared_commands(root: &std::path::Path) {
    raw_shared(root)
        .execute_batch("DROP TABLE commands;")
        .unwrap();
}

/// The chat alice's shared command `check` was made in, as the shared file
/// keeps it.
pub(crate) fn shared_cid(root: &std::path::Path) -> Option<String> {
    raw_shared(root)
        .query_row(
            "SELECT cid FROM commands WHERE by = 'alice' AND name = 'check'",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

/// Every row of every table in each database under `root`, as its table and
/// its cells, and every file and folder beside them with its size.
pub(crate) fn everything(root: &std::path::Path) -> Vec<(String, Vec<String>)> {
    use rusqlite::types::Value;
    let mut out = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            if path.is_dir() {
                out.push((name, vec!["folder".to_owned()]));
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "db") {
                let db = rusqlite::Connection::open(&path).unwrap();
                let tables: Vec<String> = db
                    .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
                    .unwrap()
                    .query_map([], |r| r.get(0))
                    .unwrap()
                    .collect::<Result<_, _>>()
                    .unwrap();
                for table in tables {
                    let sql = format!("SELECT * FROM \"{table}\"");
                    let mut all = db.prepare(&sql).unwrap();
                    let columns = all.column_count();
                    let mut rows = all.query([]).unwrap();
                    while let Some(row) = rows.next().unwrap() {
                        let cells = (0..columns).map(|c| match row.get(c).unwrap() {
                            Value::Text(t) => t,
                            other => format!("{other:?}"),
                        });
                        out.push((format!("{name} {table}"), cells.collect()));
                    }
                }
            } else if !name.ends_with("-wal") && !name.ends_with("-shm") {
                let size = path.metadata().unwrap().len();
                out.push((name, vec![format!("{size} bytes")]));
            }
        }
    }
    out.sort();
    out
}

/// The store answers memory's port in each person's own file (re-homed
/// from tests/it/memory.rs in OB-77f: these are the adapter's own words
/// about its index, that a word with FTS syntax in it is only a word,
/// and that `home` names the person's own folder).
#[test]
fn the_store_answers_memorys_port_with_words_never_fts_syntax() {
    let dir = TestDir::new();
    let s = SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("aaaaaaaa1", "acme")).unwrap();
    let doc = Doc {
        factory: "acme".into(),
        cid: "aaaaaaaa1".into(),
        seq: 1,
        at: 1,
        who: "person".into(),
        text: "the console is sluggish".into(),
    };
    s.keep(&own("alice"), &doc).unwrap();
    for word in ["slu\"g", "\"", "text:*", "OR"] {
        let find = Find::Prefixes(vec![word.to_owned()]);
        assert_eq!(s.find(&own("alice"), &find, 5), Ok(vec![]), "{word}");
    }
    let found = s
        .find(&own("alice"), &Find::AnyWord(vec!["console".to_owned()]), 5)
        .unwrap();
    assert_eq!(found, vec![doc]);
    assert_eq!(
        s.home(&own("alice")).unwrap(),
        s.person(&own("alice")).unwrap().root()
    );
}

fn chat(cid: &str, factory: &str) -> Chat {
    Chat {
        cid: cid.to_owned(),
        factory: factory.to_owned(),
        helper: "Puolukka".to_owned(),
        title: None,
        kind: ChatKind::Wizard,
        ticket: None,
        draft: None,
        kept: false,
        filed: None,
        pinned_at: None,
        unread: None,
        at: 1,
        version: 1,
    }
}

#[test]
fn a_login_is_never_in_a_file_name() {
    assert_eq!(obeya_store::key_of("Alice"), obeya_store::key_of("alice"));
    assert_eq!(obeya_store::key_of("alice").len(), 32);
    let dir = TestDir::new();
    let s = SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap();
    s.person(&own("alice")).unwrap();
    let names: Vec<String> = std::fs::read_dir(dir.path().join("state/people"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.iter().all(|n| !n.contains("alice")), "{names:?}");
    assert!(names.contains(&format!("{}.db", obeya_store::key_of("alice"))));
}

#[test]
fn files_are_the_owners_alone() {
    let dir = TestDir::new();
    let root = dir.path().join("state");
    let s = SqliteStore::open(&root, obeya::clock::now_ms).unwrap();
    s.person(&own("alice")).unwrap();
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&root), 0o700);
    assert_eq!(mode(&root.join("people")), 0o700);
    assert_eq!(mode(&root.join("obeya.db")), 0o600);
    assert_eq!(
        mode(&root.join(format!("people/{}.db", obeya_store::key_of("alice")))),
        0o600
    );
    let p = s.person(&own("alice")).unwrap();
    assert_eq!(p.safeguards().unwrap(), (true, true));
}

#[test]
fn lines_versions_and_stale_writes() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    let (l, v) = p
        .append(
            "k7m2q9x4a",
            5,
            Speaker::Person,
            "hello",
            LineData::default(),
        )
        .unwrap();
    assert_eq!((l.seq, v), (1, 2));
    let (l, _) = p
        .append(
            "k7m2q9x4a",
            6,
            Speaker::Helper,
            "hi",
            LineData {
                choices: Some(Choices {
                    offer: false,
                    items: vec![],
                    chosen: None,
                }),
                ..LineData::default()
            },
        )
        .unwrap();
    assert_eq!(l.seq, 2);
    assert!(l.open_question());
    assert_eq!(p.bump("k7m2q9x4a", 1).unwrap(), Err(Stale::Changed(3)));
    assert_eq!(p.bump("k7m2q9x4a", 3).unwrap(), Ok(4));
    assert_eq!(p.bump("aaaaaaaa2", 1).unwrap(), Err(Stale::Gone));
    let c = p.chat("acme", "k7m2q9x4a").unwrap().unwrap();
    assert_eq!(c.at, 6);
    assert!(p.chat("beta", "k7m2q9x4a").unwrap().is_none());
    assert_eq!(p.lines("k7m2q9x4a").unwrap().len(), 2);
}

#[test]
fn removing_a_chat_takes_everything_of_it() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.append(
        "k7m2q9x4a",
        5,
        Speaker::Person,
        "hello",
        LineData::default(),
    )
    .unwrap();
    p.add_file("k7m2q9x4a", "f1", "a.txt", "text/plain", b"abc", 5)
        .unwrap();
    p.with(|db| db.execute("INSERT INTO memory (text, factory, cid, seq, at, who) VALUES ('hello', 'acme', 'k7m2q9x4a', 1, 5, 'person')", []))
        .unwrap();
    s.watch(&own("alice"), "acme", 431, "k7m2q9x4a").unwrap();
    assert!(
        !s.remove_chat(&own("alice"), "beta", "k7m2q9x4a")
            .unwrap()
            .done
    );
    assert!(
        s.remove_chat(&own("alice"), "acme", "k7m2q9x4a")
            .unwrap()
            .done
    );
    assert!(p.lines("k7m2q9x4a").unwrap().is_empty());
    let left: i64 = p
        .with(|db| db.query_row("SELECT COUNT(*) FROM memory", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(left, 0);
    assert!(s.watchers("acme", 431).unwrap().is_empty());
    assert!(p.files("k7m2q9x4a", &["f1".to_owned()]).unwrap().is_empty());
}

/// The audit's proof, flipped (OB-77g, hard rule 4): with the person's
/// files folder 0500 the removal cannot take the bytes it is responsible
/// for, so it says failure and nothing is deleted; a retry after the
/// folder opens again takes the chat, its rows and its bytes together.
#[test]
fn a_removal_that_cannot_take_its_files_fails_and_a_retry_takes_everything() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.add_file("k7m2q9x4a", "f1", "a.txt", "text/plain", b"abc", 5)
        .unwrap();
    let files = dir
        .path()
        .join("people")
        .join(obeya_store::key_of("alice"))
        .join("files");
    assert!(files.join("f1").is_file());
    std::fs::set_permissions(&files, std::fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(
        s.remove_chat(&own("alice"), "acme", "k7m2q9x4a"),
        Err(StoreFail::Unwritable)
    );
    // The chat, its file's row and its bytes all stand: a removal whose
    // bytes stay behind says nothing was removed.
    assert!(p.chat("acme", "k7m2q9x4a").unwrap().is_some());
    assert_eq!(p.files("k7m2q9x4a", &["f1".to_owned()]).unwrap().len(), 1);
    assert!(files.join("f1").is_file());
    std::fs::set_permissions(&files, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        s.remove_chat(&own("alice"), "acme", "k7m2q9x4a")
            .unwrap()
            .done
    );
    assert!(p.chat("acme", "k7m2q9x4a").unwrap().is_none());
    assert!(!files.join("f1").exists());
}

/// The same for a clearing (OB-77g): with the person's files folder 0500
/// the clearing cannot take the bytes, so it says failure and the history
/// stands; a retry after the folder opens again clears everything, bytes
/// included.
#[test]
fn a_clearing_that_cannot_take_its_files_fails_and_a_retry_clears_it() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.add_chat(&chat("k7m2q9x4b", "beta")).unwrap();
    p.add_file("k7m2q9x4a", "f1", "a.txt", "text/plain", b"abc", 5)
        .unwrap();
    let files = dir
        .path()
        .join("people")
        .join(obeya_store::key_of("alice"))
        .join("files");
    std::fs::set_permissions(&files, std::fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(s.clear(&own("alice"), None), Err(StoreFail::Unwritable));
    // Nothing went: both chats and the bytes stand for a retry.
    assert_eq!(p.chats("acme").unwrap().len(), 1);
    assert_eq!(p.chats("beta").unwrap().len(), 1);
    assert!(files.join("f1").is_file());
    std::fs::set_permissions(&files, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(s.clear(&own("alice"), None).unwrap().done.chats, 2);
    assert!(p.chats("acme").unwrap().is_empty() && p.chats("beta").unwrap().is_empty());
    assert!(!files.join("f1").exists());
}

#[test]
fn clearing_keeps_anchors_commands_and_the_tour() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    let mut c = chat("k7m2q9x4a", "acme");
    c.pinned_at = Some(1);
    c.draft = Some(StoredDraft::Draft(Draft {
        kind: DraftKind::Idea,
        title: "x".into(),
        body: String::new(),
        epic: None,
        split: false,
        subs: vec![],
        filed: None,
        shaped: None,
    }));
    p.add_chat(&c).unwrap();
    p.add_chat(&chat("k7m2q9x4b", "beta")).unwrap();
    p.opened("acme", 431, 1).unwrap();
    p.set_anchors("acme", true, false).unwrap();
    p.set_toured(Some(1)).unwrap();
    let cmd = Command {
        name: "weekly".into(),
        text: "t".into(),
        by: Some("alice".into()),
        cid: None,
        shared: false,
        builtin: false,
    };
    p.save_command("acme", &cmd, 1).unwrap();
    let out = s.clear(&own("alice"), None).unwrap().done;
    assert_eq!((out.chats, out.drafts, out.pins, out.recent), (2, 1, 1, 1));
    assert!(p.chats("acme").unwrap().is_empty() && p.chats("beta").unwrap().is_empty());
    assert_eq!(p.anchors("acme").unwrap(), (true, false));
    assert_eq!(p.commands("acme").unwrap().len(), 1);
    // The tour is not offered again after clearing one's history.
    assert!(p.toured().unwrap());
}

#[test]
fn the_tour_is_offered_once_per_person() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    assert!(!p.toured().unwrap());
    p.set_toured(Some(5)).unwrap();
    p.set_toured(Some(6)).unwrap();
    assert!(p.toured().unwrap());
    assert!(!s.person(&own("bob")).unwrap().toured().unwrap());
    p.set_toured(None).unwrap();
    assert!(!p.toured().unwrap());
}

#[test]
fn recent_tickets_keep_fifty() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    for n in 1..=60 {
        p.opened("acme", n, i64::try_from(n).unwrap()).unwrap();
    }
    let r = p.recent("acme").unwrap();
    assert_eq!(r.len(), 50);
    assert_eq!(r[0].0, 60);
}

/// Whether any file of the person's store still holds `word`.
fn on_disk(dir: &std::path::Path, word: &[u8]) -> Vec<String> {
    std::fs::read_dir(dir.join("people"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .filter(|p| {
            std::fs::read(p)
                .unwrap()
                .windows(word.len())
                .any(|w| w == word)
        })
        .map(|p| p.display().to_string())
        .collect()
}

#[test]
fn removed_words_are_not_left_in_any_file() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    for (cid, word) in [
        ("k7m2q9x4a", "quixoticzebrafish"),
        ("k7m2q9x4b", "wobblyaardvark"),
    ] {
        p.add_chat(&chat(cid, "acme")).unwrap();
        p.append(cid, 5, Speaker::Person, word, LineData::default())
            .unwrap();
        p.with(|db| {
            db.execute(
                "INSERT INTO memory (text, factory, cid, seq, at, who) VALUES (?1, 'acme', ?2, 1, 5, 'person')",
                [word, cid],
            )
        })
        .unwrap();
    }
    assert!(!on_disk(dir.path(), b"quixoticzebrafish").is_empty());
    assert!(
        s.remove_chat(&own("alice"), "acme", "k7m2q9x4a")
            .unwrap()
            .done
    );
    assert_eq!(
        on_disk(dir.path(), b"quixoticzebrafish"),
        Vec::<String>::new()
    );
    assert!(!on_disk(dir.path(), b"wobblyaardvark").is_empty());
    s.clear(&own("alice"), None).unwrap();
    assert_eq!(on_disk(dir.path(), b"wobblyaardvark"), Vec::<String>::new());
}

/// A line stored with `data` as its JSON column, as an older or this Obeya
/// wrote it: the line read, and the column after the store writes the line
/// back.
fn stored_again(data: Option<&str>) -> (Line, Option<String>) {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.with(|db| {
        db.execute(
            "INSERT INTO lines (cid, seq, at, who, text, data) VALUES ('k7m2q9x4a', 1, 5, 'helper', 'hi', ?1)",
            [data],
        )
    })
    .unwrap();
    let l = p.line("k7m2q9x4a", 1).unwrap().unwrap();
    p.set_line_data("k7m2q9x4a", 1, &l.data).unwrap();
    let back = p
        .with(|db| {
            db.query_row(
                "SELECT data FROM lines WHERE cid = 'k7m2q9x4a' AND seq = 1",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    (l, back)
}

/// The shapes the writers store, each read as its type with nothing left
/// over, and written back as it was.
#[test]
fn stored_lines_read_as_their_types_and_write_back_the_same() {
    let stored = [
        // A helper's answer: a question, a press, a point and a change,
        // shaped (turn.rs).
        r#"{"choices":{"offer":false,"items":[{"id":"c1","label":"Yes","enabled":true,"why":null,"action":{"kind":"reply"}},{"id":"c2","label":"Hold it","enabled":false,"why":"It is frozen.","action":{"kind":"press","n":431,"act":{"kind":"hold","reason":"Waits on the design"}}}],"chosen":null},"press":{"action":{"kind":"hold","reason":"Waits on the design"},"label":"Hold it","n":431},"adds":{"n":431,"point":"Say when.","shaped":["Spec interview"]},"edit":{"n":431,"titleWas":"Old","title":"New","was":"Was.","body":"Is.","base":"b1","state":"open","shaped":["Spec interview"]},"shaped":["Spec interview"]}"#,
        // Every action a choice has had.
        r#"{"choices":{"offer":true,"items":[{"id":"c1","label":"a","enabled":true,"why":null,"action":{"kind":"again"}},{"id":"c2","label":"b","enabled":true,"why":null,"action":{"kind":"keep"}},{"id":"c3","label":"c","enabled":true,"why":null,"action":{"kind":"plan"}},{"id":"c4","label":"d","enabled":true,"why":null,"action":{"kind":"change","n":5}},{"id":"c5","label":"e","enabled":true,"why":null,"action":{"kind":"text","n":5,"point":"P."}},{"id":"c6","label":"f","enabled":true,"why":null,"action":{"kind":"move","pin":{"epic":421},"to":"next","n":422}},{"id":"c7","label":"g","enabled":true,"why":null,"action":{"kind":"move","pin":{"issue":7},"to":"backlog","n":7}},{"id":"c8","label":"h","enabled":true,"why":null,"action":{"kind":"open","n":9}},{"id":"c9","label":"i","enabled":true,"why":null,"action":{"kind":"continue","cid":"k7m2q9x4a"}},{"id":"c10","label":"j","enabled":true,"why":null,"action":{"kind":"continue","cid":"k7m2q9x4a","seq":3}},{"id":"c11","label":"k","enabled":true,"why":null,"action":{"kind":"sendto","cid":"k7m2q9x4a","seq":3}},{"id":"c12","label":"l","enabled":true,"why":null,"action":{"kind":"share","name":"standup"}},{"id":"c13","label":"m","enabled":true,"why":null,"action":{"kind":"press","n":3,"act":{"kind":"answer","choice":"Yes"}}},{"id":"c14","label":"n","enabled":true,"why":null,"action":{"kind":"press","n":3,"act":{"kind":"reply","text":"Fine."}}}],"chosen":"c2"}}"#,
        // The draft card (turn.rs, web/api/files.rs), filed.
        r#"{"draft":{"kind":"idea","title":"T","body":"B","epic":null,"split":true,"subs":[{"title":"a","body":"b","on":false}],"filed":{"number":436,"subs":[437]},"shaped":{"skills":["p@c:i"],"labels":["Spec"]}}}"#,
        r#"{"draft":{"kind":"problem","title":"T","body":"B","epic":421,"split":false,"subs":[],"filed":null}}"#,
        // The person's line with files, kept for later (web/api/chats.rs, tools.rs).
        r#"{"files":[{"id":"f1","name":"a.png","kind":"image/png","size":12}],"queued":"waiting"}"#,
        r#"{"shaped":["Spec"],"queued":"answered"}"#,
        // Notes (web/chat/presses.rs for a press, web/chat/news.rs for the
        // millwright mark).
        r#"{"pressed":{"n":431,"kind":"answer","choice":"Yes","at":5}}"#,
        r#"{"pressed":{"n":431,"kind":"top","choice":null,"at":5}}"#,
        r#"{"internal":{"millwright":"m-1"}}"#,
        // Status lines (web/chat/news.rs).
        r#"{"status":{"n":440,"from":"build","to":"review","by":"person","fromName":"Being built","toName":"Ready to merge","says":"Waits on a review","try":{"url":"https://p.test/440","host":"p.test"}}}"#,
        r#"{"status":{"n":440,"from":"review","to":"review","by":"factory","fromName":"Ready to merge","toName":"Ready to merge","try":{"url":"https://p.test/440","host":"p.test"},"previewUp":true}}"#,
        r#"{"status":{"n":440,"from":null,"to":"queue","by":"factory","fromName":"Somewhere","toName":"In the queue"}}"#,
    ];
    for s in stored {
        let (l, back) = stored_again(Some(s));
        assert_eq!(l.data.rest, Rest::default(), "all of it read: {s}");
        assert_eq!(back.as_deref(), Some(s));
    }
}

/// A failed turn's line was written with `chosen` before `items`: it reads
/// the same, and is written back in the order of the others.
#[test]
fn a_failed_line_reads_and_writes_its_choices_in_one_order() {
    let (l, back) = stored_again(Some(
        r#"{"failed":true,"choices":{"offer":true,"chosen":null,"items":[{"id":"c1","label":"Try again","enabled":true,"why":null,"action":{"kind":"again"}}]}}"#,
    ));
    assert!(l.data.failed);
    assert_eq!(
        l.data.choices.map(|c| c.items[0].action.clone()),
        Some(Action::Again)
    );
    assert_eq!(
        back.as_deref(),
        Some(
            r#"{"failed":true,"choices":{"offer":true,"items":[{"id":"c1","label":"Try again","enabled":true,"why":null,"action":{"kind":"again"}}],"chosen":null}}"#
        )
    );
}

/// A key this Obeya does not know is kept; data that does not read is kept
/// whole and none of it is read; data that is no JSON object is kept as
/// damaged, told apart from no data.
#[test]
fn what_does_not_read_is_kept_as_it_was() {
    let (l, back) = stored_again(Some(r#"{"queued":"waiting","later":{"x":1}}"#));
    assert_eq!(l.data.queued, Some(Queued::Waiting));
    assert!(!l.data.unread());
    assert_eq!(
        back.as_deref(),
        Some(r#"{"queued":"waiting","later":{"x":1}}"#)
    );
    for odd in [
        r#"{"choices":{"offer":"no"},"queued":"waiting"}"#,
        r#"{"choices":{"offer":true,"items":[{"id":"c1","label":"a","enabled":true,"why":null,"action":{"kind":"dance"}}],"chosen":null}}"#,
        r#"{"failed":"yes"}"#,
    ] {
        let (l, back) = stored_again(Some(odd));
        assert_eq!(l.data.queued, None);
        assert!(l.data.choices.is_none() && !l.data.failed);
        assert_eq!(back.as_deref(), Some(odd));
    }
    // A field set on data that did not read is what is stored.
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.with(|db| {
        db.execute(
            "INSERT INTO lines (cid, seq, at, who, text, data) VALUES ('k7m2q9x4a', 1, 5, 'person', 'hi', ?1)",
            [r#"{"files":[{"id":"f1"}],"queued":"answered"}"#],
        )
    })
    .unwrap();
    let mut l = p.line("k7m2q9x4a", 1).unwrap().unwrap();
    assert_eq!(l.data.queued, None);
    assert!(l.data.unread());
    l.data.queued = Some(Queued::Waiting);
    p.set_line_data("k7m2q9x4a", 1, &l.data).unwrap();
    let back: String = p
        .with(|db| {
            db.query_row(
                "SELECT data FROM lines WHERE cid = 'k7m2q9x4a' AND seq = 1",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    assert_eq!(back, r#"{"queued":"waiting","files":[{"id":"f1"}]}"#);
    assert_eq!(
        p.line("k7m2q9x4a", 1).unwrap().unwrap().data.queued,
        None,
        "the line still does not read, so its fields read as absent"
    );
    let (l, back) = stored_again(None);
    assert_eq!(l.data, LineData::default());
    assert!(!l.data.unread());
    assert_eq!(back.as_deref(), Some("{}"));
    for damaged in ["{", "[1]", "null", "7"] {
        let (l, back) = stored_again(Some(damaged));
        assert!(l.data.unread(), "{damaged} is never no data");
        assert_ne!(l.data, LineData::default());
        assert_eq!(back.as_deref(), Some(damaged), "kept as it was stored");
        assert_eq!(
            serde_json::to_string(&l).unwrap(),
            r#"{"seq":1,"at":5,"who":"helper","text":"hi"}"#,
            "never sent to the page"
        );
    }
    // A field set on damaged data is what is stored.
    let (mut l, _) = stored_again(Some("[1]"));
    l.data.queued = Some(Queued::Waiting);
    assert!(l.data.unread());
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.with(|db| {
        db.execute(
            "INSERT INTO lines (cid, seq, at, who, text, data) VALUES ('k7m2q9x4a', 1, 5, 'person', 'hi', '[1]')",
            [],
        )
    })
    .unwrap();
    p.set_line_data("k7m2q9x4a", 1, &l.data).unwrap();
    let l = p.line("k7m2q9x4a", 1).unwrap().unwrap();
    assert_eq!(l.data.queued, Some(Queued::Waiting));
    assert!(!l.data.unread());
}

/// Rule 4, the charter's O1: a kept draft whose text does not parse is
/// kept as it was stored and reads unreadable, never no draft. The chat
/// still reads, forgets and takes a new draft across it.
#[test]
fn a_damaged_draft_is_kept_and_reads_unreadable() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    let broken = "{ not json";
    p.with(|db| {
        db.execute(
            "UPDATE chats SET draft = ?1 WHERE cid = 'k7m2q9x4a'",
            [broken],
        )
    })
    .unwrap();
    let c = p.chat("acme", "k7m2q9x4a").unwrap().unwrap();
    assert!(c.draft_unreadable(), "a damaged draft is never no draft");
    assert_eq!(c.draft(), None, "and its users read it as none");
    assert_eq!(c.summary(false, false).draft, "unreadable");
    let kept: Option<String> = p
        .with(|db| {
            db.query_row("SELECT draft FROM chats WHERE cid = 'k7m2q9x4a'", [], |r| {
                r.get(0)
            })
        })
        .unwrap();
    assert_eq!(kept.as_deref(), Some(broken), "kept as it was stored");
    // The chat's other reads and writes still work across it.
    assert_eq!(p.chats("acme").unwrap().len(), 1);
    s.forget(&own("alice"), "acme", "k7m2q9x4a").unwrap();
    let d = Draft {
        kind: DraftKind::Idea,
        title: "x".into(),
        body: String::new(),
        epic: None,
        split: false,
        subs: vec![],
        filed: None,
        shaped: None,
    };
    p.set_draft("k7m2q9x4a", Some(&d)).unwrap();
    let c = p.chat("acme", "k7m2q9x4a").unwrap().unwrap();
    assert_eq!(c.draft, Some(StoredDraft::Draft(d)));
    assert_eq!(c.summary(false, false).draft, "open");
    p.set_draft("k7m2q9x4a", None).unwrap();
    let c = p.chat("acme", "k7m2q9x4a").unwrap().unwrap();
    assert_eq!(c.draft, None);
    assert_eq!(c.summary(false, false).draft, "none");
}

/// The page is sent a line's data beside its own fields, as stored, without
/// a choice's action or Obeya's own marks; data kept unread is sent as it
/// was.
#[test]
fn a_line_is_sent_to_the_page_as_it_was_stored() {
    let (l, _) = stored_again(Some(
        r#"{"choices":{"offer":false,"items":[{"id":"c1","label":"Yes","enabled":true,"why":null,"action":{"kind":"reply"}}],"chosen":null},"shaped":["Spec"],"internal":{"millwright":"m-1"},"later":1}"#,
    ));
    assert_eq!(
        serde_json::to_string(&l).unwrap(),
        r#"{"seq":1,"at":5,"who":"helper","text":"hi","choices":{"offer":false,"items":[{"id":"c1","label":"Yes","enabled":true,"why":null}],"chosen":null},"shaped":["Spec"],"later":1}"#
    );
    let (l, _) = stored_again(Some(
        r#"{"choices":{"offer":"no","items":[{"id":"c1","action":{}}]},"internal":1}"#,
    ));
    assert_eq!(
        serde_json::to_string(&l).unwrap(),
        r#"{"seq":1,"at":5,"who":"helper","text":"hi","choices":{"offer":"no","items":[{"id":"c1"}]}}"#
    );
    let (l, _) = stored_again(None);
    assert_eq!(
        serde_json::to_string(&l).unwrap(),
        r#"{"seq":1,"at":5,"who":"helper","text":"hi"}"#
    );
}

/// A chat with a kind its column never holds does not read. A line of a
/// kind this Obeya does not know, with fields it does not know, `blocks`
/// among them, reads, is written back and is sent to the page as it was
/// stored (D31).
#[test]
fn a_chat_of_an_unknown_kind_does_not_read_and_a_line_of_one_does() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    let data = r#"{"blocks":[{"type":"chart","series":[1,2]}],"later":{"x":1}}"#;
    p.with(|db| {
        db.execute(
            "INSERT INTO lines (cid, seq, at, who, text, data) VALUES ('k7m2q9x4a', 1, 5, 'card', 'Two builds this week.', ?1)",
            [data],
        )?;
        db.execute_batch(
            "INSERT INTO chats (cid, factory, helper, kind, at) VALUES ('k7m2q9x4b', 'acme', 'P', 'room', 1);",
        )
    })
    .unwrap();
    assert!(p.chat("acme", "k7m2q9x4b").is_err());
    let lines = p.lines("k7m2q9x4a").unwrap();
    assert_eq!(lines.len(), 1);
    let l = &lines[0];
    assert_eq!(l.who, Speaker::Other("card".to_owned()));
    assert!(
        !l.data.unread(),
        "the keys it does not know are kept beside"
    );
    p.set_line_data("k7m2q9x4a", 1, &l.data).unwrap();
    let back: String = p
        .with(|db| {
            db.query_row(
                "SELECT who || ' ' || data FROM lines WHERE cid = 'k7m2q9x4a' AND seq = 1",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    assert_eq!(back, format!("card {data}"));
    assert_eq!(
        serde_json::to_string(&p.line("k7m2q9x4a", 1).unwrap().unwrap()).unwrap(),
        r#"{"seq":1,"at":5,"who":"card","text":"Two builds this week.","blocks":[{"type":"chart","series":[1,2]}],"later":{"x":1}}"#
    );
    // A line of a known kind carries `blocks` the same way.
    let (l, back) = stored_again(Some(r#"{"queued":"waiting","blocks":[{"type":"table"}]}"#));
    assert_eq!(l.data.queued, Some(Queued::Waiting));
    assert_eq!(
        back.as_deref(),
        Some(r#"{"queued":"waiting","blocks":[{"type":"table"}]}"#)
    );
}

// ----------------------------------------------------- the schema's steps

fn user_version(path: &std::path::Path) -> i64 {
    rusqlite::Connection::open(path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn person_file(root: &std::path::Path, login: &str) -> std::path::PathBuf {
    root.join("people")
        .join(format!("{}.db", obeya_store::key_of(login)))
}

#[test]
fn a_new_store_is_at_this_obeyas_schema() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    s.person(&own("alice")).unwrap();
    drop(s);
    assert_eq!(user_version(&dir.path().join("obeya.db")), SHARED_VERSION);
    assert_eq!(
        user_version(&person_file(dir.path(), "alice")),
        PERSON_VERSION
    );
}

#[test]
fn an_older_store_moves_forward_on_start() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join("people")).unwrap();
    // A person's file as it was before the version was kept: version 0,
    // and no `kept` column.
    let path = person_file(dir.path(), "alice");
    let old = rusqlite::Connection::open(&path).unwrap();
    old.execute_batch(
        "CREATE TABLE chats (cid TEXT PRIMARY KEY, factory TEXT NOT NULL, helper TEXT NOT NULL,
           title TEXT, kind TEXT NOT NULL, ticket INTEGER, draft TEXT, filed INTEGER, pinned_at INTEGER,
           unread TEXT, waiting INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL, version INTEGER NOT NULL DEFAULT 1);
         INSERT INTO chats (cid, factory, helper, kind, at) VALUES ('k7m2q9x4a', 'acme', 'Puolukka', 'wizard', 5);",
    )
    .unwrap();
    drop(old);
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    // Moved forward on start, before anyone asked for the person.
    assert_eq!(user_version(&path), PERSON_VERSION);
    let p = s.person(&own("alice")).unwrap();
    let c = p.chat("acme", "k7m2q9x4a").unwrap().unwrap();
    assert!(!c.kept);
    p.set_kept("k7m2q9x4a", true).unwrap();
}

#[test]
fn a_failed_migration_leaves_the_file_as_it_was() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join("people")).unwrap();
    let path = person_file(dir.path(), "alice");
    let old = rusqlite::Connection::open(&path).unwrap();
    // A table where the schema wants an index of the same name: the step
    // fails part way.
    old.execute_batch("CREATE TABLE uses_at (x INTEGER);")
        .unwrap();
    drop(old);
    let e = SqliteStore::open(dir.path(), obeya::clock::now_ms)
        .err()
        .unwrap();
    assert!(!e.newer);
    let db = rusqlite::Connection::open(&path).unwrap();
    let tables: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name IN ('chats', 'lines', 'memory')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0, "nothing of the step stays");
    assert_eq!(user_version(&path), 0);
}

#[test]
fn a_store_a_newer_obeya_wrote_is_refused() {
    for which in ["shared", "person"] {
        let dir = TestDir::new();
        let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
        s.person(&own("alice")).unwrap();
        drop(s);
        let path = if which == "shared" {
            dir.path().join("obeya.db")
        } else {
            person_file(dir.path(), "alice")
        };
        rusqlite::Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        let e = SqliteStore::open(dir.path(), obeya::clock::now_ms)
            .err()
            .unwrap();
        assert!(e.newer, "{which}: {e}");
        assert!(e.why.contains("newer"), "{e}");
        assert!(!e.why.contains("alice"), "no login in the message: {e}");
        // Left as it was.
        assert_eq!(user_version(&path), 99);
    }
}

#[test]
fn a_store_a_newer_obeya_wrote_stops_the_program_with_78() {
    let dir = TestDir::new();
    let state = dir.path().join("state");
    drop(SqliteStore::open(&state, obeya::clock::now_ms).unwrap());
    rusqlite::Connection::open(state.join("obeya.db"))
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_tehas-obeya"))
        .args([
            "serve",
            "--fixture",
            "--state",
            state.to_str().unwrap(),
            "--listen",
            "127.0.0.1:0",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if started.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            panic!("it served a store a newer Obeya wrote");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(status.code(), Some(78));
    let mut err = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut err).unwrap();
    assert!(err.contains("newer"), "{err}");
}

#[test]
fn a_shared_store_an_older_obeya_wrote_keeps_no_chat_once_opened() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    s.share_command(
        "acme",
        "check",
        &own("alice"),
        Some("Check what merged."),
        1,
    )
    .unwrap();
    drop(s);
    // As an Obeya before 0.6.4 left it: the chat the command was made in
    // kept beside it.
    raw_shared(dir.path())
        .execute("UPDATE commands SET cid = 'j1i2j3123'", [])
        .unwrap();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let cid: Option<String> = raw_shared(dir.path())
        .query_row("SELECT cid FROM commands", [], |r| r.get(0))
        .unwrap();
    assert_eq!(cid, None);
    let shared = s.shared_commands("acme").unwrap();
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].by.as_deref(), Some("alice"));
}

// ------------------------------------------------- reads that fail say so

/// A shared read whose table cannot be read is Unreadable, never empty.
#[test]
fn a_shared_read_that_fails_is_unreadable_not_empty() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    s.person(&own("alice")).unwrap();
    s.watch(&own("alice"), "acme", 431, "k7m2q9x4a").unwrap();
    s.share_command(
        "acme",
        "check",
        &own("alice"),
        Some("Check what merged."),
        1,
    )
    .unwrap();
    raw_shared(dir.path())
        .execute_batch("DROP TABLE watch; DROP TABLE commands; DROP TABLE people;")
        .unwrap();
    assert_eq!(s.watchers("acme", 431), Err(StoreFail::Unreadable));
    assert_eq!(s.shared_commands("acme"), Err(StoreFail::Unreadable));
}

/// A file another writer holds past the busy wait is Busy, and a damaged
/// one is Corrupt: each read names which.
#[test]
fn a_busy_or_damaged_file_is_named() {
    use rusqlite::ffi::{self, Error};
    let of = |code| StoreFail::of(&rusqlite::Error::SqliteFailure(Error::new(code), None));
    assert_eq!(of(ffi::SQLITE_BUSY), StoreFail::Busy);
    assert_eq!(of(ffi::SQLITE_LOCKED), StoreFail::Busy);
    assert_eq!(of(ffi::SQLITE_CORRUPT), StoreFail::Corrupt);
    assert_eq!(of(ffi::SQLITE_NOTADB), StoreFail::Corrupt);
    assert_eq!(of(ffi::SQLITE_ERROR), StoreFail::Unreadable);
    assert_eq!(
        StoreFail::of(&rusqlite::Error::QueryReturnedNoRows),
        StoreFail::Unreadable
    );
}

/// A write that fails names its failure, and is never taken for one kept.
#[test]
fn a_write_that_fails_is_named() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    break_lines(&s, "alice");
    assert_eq!(
        p.append("k7m2q9x4a", 5, Speaker::Person, "boom", LineData::default())
            .map(drop),
        Err(StoreFail::Unwritable)
    );
    assert!(p.lines("k7m2q9x4a").unwrap().is_empty());
    refuse_marks(&s, "alice");
    assert_eq!(
        p.set_pinned("k7m2q9x4a", Some(1)),
        Err(StoreFail::Unwritable)
    );
    raw_shared(dir.path())
        .execute_batch("DROP TABLE watch; DROP TABLE commands;")
        .unwrap();
    assert_eq!(
        s.watch(&own("alice"), "acme", 431, "k7m2q9x4a"),
        Err(StoreFail::Unwritable)
    );
    assert_eq!(
        s.share_command("acme", "check", &own("alice"), Some("Check."), 1),
        Err(StoreFail::Unwritable)
    );
    // The chat goes, its watch rows cannot: the removal stands, and the
    // step after it is said apart.
    assert_eq!(
        s.remove_chat(&own("alice"), "acme", "k7m2q9x4a"),
        Ok(Removal {
            done: true,
            after: Some(StoreFail::Unwritable)
        })
    );
    assert!(p.chats("acme").unwrap().is_empty());
}

/// A clearing whose watch rows cannot go stands, and says the step after
/// it apart; a second clearing finds nothing left.
#[test]
fn a_clearing_that_fails_after_its_commit_is_still_done() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    raw_shared(dir.path())
        .execute_batch("DROP TABLE watch;")
        .unwrap();
    let r = s.clear(&own("alice"), None).unwrap();
    assert_eq!(r.done.chats, 1);
    assert_eq!(r.after, Some(StoreFail::Unwritable));
    assert!(p.chats("acme").unwrap().is_empty());
    assert_eq!(s.clear(&own("alice"), None).unwrap().done.chats, 0);
}

/// A taken chat id makes no chat, and is no failure of the store.
#[test]
fn a_chat_id_taken_makes_no_chat() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    let made = p
        .make_chat("acme", "k7m2q9x4a", ChatKind::Wizard, None, None, 1)
        .unwrap();
    assert_eq!(made.map(|c| c.cid).as_deref(), Some("k7m2q9x4a"));
    for cid in ["k7m2q9x4a", "not an id"] {
        assert_eq!(
            p.make_chat("acme", cid, ChatKind::Wizard, None, None, 2),
            Ok(None)
        );
    }
}

/// An attachment whose folder cannot be made is a write that failed.
#[test]
fn a_file_that_cannot_be_kept_is_named() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    std::fs::write(p.root(), b"not a folder").unwrap();
    assert_eq!(
        p.add_file("k7m2q9x4a", "f1", "a.txt", "text/plain", b"hi", 1),
        Err(StoreFail::Unwritable)
    );
    assert_eq!(p.files("k7m2q9x4a", &["f1".to_owned()]), Ok(vec![]));
}

/// A person's file that is not a store is Corrupt when it is opened, never
/// an empty store.
#[test]
fn a_person_store_that_is_not_a_store_is_named() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    std::fs::write(person_file(dir.path(), "bob"), [7u8; 4096]).unwrap();
    assert_eq!(s.person(&own("bob")).map(drop), Err(StoreFail::Corrupt));
}

/// The three reads that answered the database's words name their failure.
#[test]
fn pins_and_memory_that_cannot_be_read_are_a_failure_never_none() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    assert_eq!(p.pins("acme"), Ok(vec![]));
    assert_eq!(p.remembered(), Ok(vec![]));
    assert_eq!(p.recall("\"hi\"", 5), Ok(vec![]));
    garble_pin(&s, "alice", "k7m2q9x4a");
    assert_eq!(p.pins("acme"), Err(StoreFail::Unreadable));
    raw(&p).execute_batch("DROP TABLE memory").unwrap();
    assert_eq!(p.remembered(), Err(StoreFail::Unreadable));
    assert_eq!(p.recall("\"hi\"", 5), Err(StoreFail::Unreadable));
}

/// A debug record is written as it always was (D17): its kind's word in
/// its column, its fields in their order, the brief and the press as they
/// came. Rows written before read as their kind's; one that does not, or of
/// a kind this Obeya does not know, reads as unread, never guessed.
#[test]
fn records_are_stored_as_they_always_were() {
    let dir = TestDir::new();
    let stores = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = stores.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    let given = RecordData::Given(Given::new(431, None, Some(r#"{"says":"Waits on you"}"#)));
    let unread = RecordData::Given(Given::new(431, None, Some("not JSON")));
    let sent_as = |press: &str, answer: &str, refused: Option<Refused>| {
        RecordData::Sent(Sent {
            n: 431,
            press: obeya_core::asks::AsCame::of(serde_json::json!({"kind": press})),
            answer: answer.to_owned(),
            refused,
        })
    };
    // The three states a refusal has: not carried, carried null, and the
    // JSON text the refusal said.
    let sent = |press: &str, answer: &str, refused: Option<Option<&str>>| {
        sent_as(
            press,
            answer,
            refused.map(|r| match r {
                Some(text) => Refused::of_sentence(text),
                None => Refused::carried_null(),
            }),
        )
    };
    let accepted = sent("retry", "accepted", None);
    let refused = sent(
        "retry",
        "refused (409)",
        Some(Some("That press does not fit now.")),
    );
    // A refusal whose `error` is no sentence: the typed record must keep
    // it verbatim, as the untyped record always did.
    let odd = sent_as(
        "close",
        "refused (409)",
        Refused::of_json(serde_json::json!({"why": "busy", "codes": [409, 503]}).to_string()),
    );
    for (at, data) in [
        (1, &given),
        (2, &unread),
        (3, &accepted),
        (4, &refused),
        (5, &odd),
    ] {
        p.record("k7m2q9x4a", at, data).unwrap();
    }
    let db = raw(&p);
    let rows: Vec<(String, String)> = db
        .prepare("SELECT kind, data FROM records ORDER BY at")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let words = |k: &str, d: &str| (k.to_owned(), d.to_owned());
    assert_eq!(
        rows,
        [
            words(
                "given",
                r#"{"n":431,"row":null,"state":{"says":"Waits on you"}}"#
            ),
            words(
                "given",
                r#"{"n":431,"row":null,"state":{"unread":"The ticket could not be read for this turn."}}"#
            ),
            words(
                "sent",
                r#"{"n":431,"press":{"kind":"retry"},"answer":"accepted"}"#
            ),
            words(
                "sent",
                r#"{"n":431,"press":{"kind":"retry"},"answer":"refused (409)","refused":"That press does not fit now."}"#
            ),
            words(
                "sent",
                r#"{"n":431,"press":{"kind":"close"},"answer":"refused (409)","refused":{"why":"busy","codes":[409,503]}}"#
            ),
        ]
    );
    // Rows an older Obeya wrote: a refusal with no sentence, a given with
    // no row; then one that does not read, and a kind not known here.
    for (at, kind, data) in [
        (
            6,
            "sent",
            r#"{"n":431,"press":{"kind":"start"},"answer":"refused (502)","refused":null}"#,
        ),
        (7, "given", r#"{"n":431,"state":{"says":"x"}}"#),
        (8, "sent", "not JSON"),
        (9, "given", r#"{"state":{}}"#),
        (10, "later", r#"{"n":431}"#),
    ] {
        db.execute(
            "INSERT INTO records (cid, at, kind, data) VALUES ('k7m2q9x4a', ?1, ?2, ?3)",
            rusqlite::params![at, kind, data],
        )
        .unwrap();
    }
    let back = p.records("k7m2q9x4a").unwrap();
    let data: Vec<Option<RecordData>> = back.iter().map(|r| r.data.clone()).collect();
    assert_eq!(
        &data[..4],
        [Some(given), Some(unread), Some(accepted), Some(refused)]
    );
    // The refusal whose error was no sentence reads back verbatim.
    assert_eq!(data[4], Some(odd));
    assert_eq!(data[5], Some(sent("start", "refused (502)", Some(None))));
    // Written again, the refusal with no sentence keeps its null.
    let again = data[5].clone().unwrap();
    p.record("k7m2q9x4a", 11, &again).unwrap();
    let written: String = db
        .query_row("SELECT data FROM records WHERE at = 11", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        written,
        r#"{"n":431,"press":{"kind":"start"},"answer":"refused (502)","refused":null}"#
    );
    assert!(matches!(&data[6], Some(RecordData::Given(g)) if g.n == 431));
    assert_eq!(data[7..], [None, None, None]);
    let kinds: Vec<&str> = back.iter().map(|r| r.kind.word()).collect();
    assert_eq!(
        kinds,
        [
            "given", "given", "sent", "sent", "sent", "sent", "given", "sent", "given", "later"
        ]
    );
    assert_eq!(back[9].kind, RecordKind::Other("later".to_owned()));
}

/// One sent record for each state a refusal has: no field at all, the
/// carried null that said no sentence, and a sentence as it was said.
fn sent_each_state() -> Vec<RecordData> {
    [
        None,
        Some(Refused::carried_null()),
        Some(Refused::of_sentence("That press does not fit now.")),
    ]
    .into_iter()
    .map(|refused| {
        RecordData::Sent(Sent {
            n: 431,
            press: obeya_core::asks::AsCame::of(serde_json::json!({"kind": "retry"})),
            answer: if refused.is_none() {
                "accepted"
            } else {
                "refused (409)"
            }
            .to_owned(),
            refused,
        })
    })
    .collect()
}

/// The three states read back through the typed field: not carried; a
/// carried null that is no sentence and never the word "null"; and the
/// sentence, as it was said.
fn assert_refused_states(sents: &[Sent]) {
    assert_eq!(sents.len(), 3, "{sents:?}");
    assert!(
        sents[0].refused.is_none(),
        "a field never written is not carried"
    );
    let null = sents[1].refused.as_ref().unwrap();
    assert!(null.is_null(), "the refusal said no sentence, kept as null");
    assert_eq!(null.sentence(), None, "a carried null is no sentence");
    let said = sents[2].refused.as_ref().unwrap();
    assert!(!said.is_null());
    assert_eq!(said.sentence(), Some("That press does not fit now."));
}

/// Each state of a refusal round-trips through the real store: the bytes
/// as they have always been stored, the typed field read back whole, the
/// carried null answering no sentence rather than quoting "null".
#[test]
fn a_refusal_round_trips_through_the_store_as_text() {
    let dir = TestDir::new();
    let stores = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = stores.person(&own("alice")).unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    for (at, data) in (1_i64..).zip(&sent_each_state()) {
        p.record("k7m2q9x4a", at, data).unwrap();
    }
    let sents: Vec<Sent> = p
        .records("k7m2q9x4a")
        .unwrap()
        .into_iter()
        .map(|r| match r.data {
            Some(RecordData::Sent(s)) => s,
            other => panic!("a sent record, not {other:?}"),
        })
        .collect();
    assert_refused_states(&sents);
}

/// The fake keeps its rows through the same written JSON, so it round-trips
/// the three states as the real store does.
#[test]
fn a_refusal_round_trips_through_the_fake_as_the_store_does() {
    let dir = TestDir::new();
    let fake = FakeStore::new(dir.path());
    fake.add_chat(&own("alice"), &chat("k7m2q9x4a", "acme"))
        .unwrap();
    for (at, data) in (1_i64..).zip(&sent_each_state()) {
        fake.record(&own("alice"), "k7m2q9x4a", at, data).unwrap();
    }
    let sents: Vec<Sent> = fake
        .records(&own("alice"), "k7m2q9x4a")
        .unwrap()
        .into_iter()
        .map(|r| match r.data {
            Some(RecordData::Sent(s)) => s,
            other => panic!("a sent record, not {other:?}"),
        })
        .collect();
    assert_refused_states(&sents);
}

/// A use is kept under its word, as it always was, so the uses counted
/// before count still.
#[test]
fn uses_are_stored_under_their_words() {
    let dir = TestDir::new();
    let stores = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = stores.person(&own("alice")).unwrap();
    let now = obeya::clock::now_ms();
    p.used(Use::Message, 1, now).unwrap();
    p.used(Use::Tokens, 40, now).unwrap();
    raw(&p)
        .execute(
            "INSERT INTO uses (at, what, amount) VALUES (?1, 'tokens', 2)",
            [now],
        )
        .unwrap();
    let words: Vec<String> = raw(&p)
        .prepare("SELECT what FROM uses ORDER BY amount")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(words, ["message", "tokens", "tokens"]);
    assert_eq!(p.uses_since(Use::Message, 0), Ok(1));
    assert_eq!(p.uses_since(Use::Tokens, 0), Ok(42));
}

#[test]
fn uses_that_cannot_be_counted_are_a_failure_never_none() {
    let dir = TestDir::new();
    let stores = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = stores.person(&own("alice")).unwrap();
    assert_eq!(p.uses_since(Use::Tokens, 0), Ok(0));
    lose_uses(&stores, "alice");
    assert_eq!(p.uses_since(Use::Tokens, 0), Err(StoreFail::Unreadable));
}

#[test]
fn own_commands_that_cannot_be_read_are_a_failure_never_none() {
    let dir = TestDir::new();
    let stores = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = stores.person(&own("alice")).unwrap();
    assert_eq!(p.commands("acme").map(|c| c.len()), Ok(0));
    garble_commands(&stores, "alice", "acme");
    assert_eq!(
        p.commands("acme").map(|c| c.len()),
        Err(StoreFail::Unreadable)
    );
}

/// The kept totals are the rows: they count every file of every chat,
/// fall when a chat's removal takes its rows and bytes, and read the
/// same from a store opened again on the same folder (#346).
#[test]
fn holding_counts_the_persons_files_and_falls_with_them() {
    let dir = TestDir::new();
    let stores = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = stores.person(&own("alice")).unwrap();
    assert_eq!(p.holding(), Ok(Holding::default()));
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.add_chat(&chat("k7m2q9x4b", "acme")).unwrap();
    p.add_file("k7m2q9x4a", "f1", "a.txt", "text/plain", b"abc", 5)
        .unwrap();
    p.add_file("k7m2q9x4a", "f2", "b.txt", "text/plain", b"de", 5)
        .unwrap();
    p.add_file("k7m2q9x4b", "f3", "c.txt", "text/plain", b"hello", 5)
        .unwrap();
    assert_eq!(
        p.holding(),
        Ok(Holding {
            files: 3,
            bytes: 10
        })
    );
    assert!(
        stores
            .remove_chat(&own("alice"), "acme", "k7m2q9x4a")
            .unwrap()
            .done
    );
    assert_eq!(p.holding(), Ok(Holding { files: 1, bytes: 5 }));
    let again = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    assert_eq!(
        again.person(&own("alice")).unwrap().holding(),
        Ok(Holding { files: 1, bytes: 5 })
    );
}
