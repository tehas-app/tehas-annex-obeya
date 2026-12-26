//! A file's bytes and its row, against what can come between them: another
//! call on the same person, another process, and a step that fails. The
//! port sees neither the bytes nor the steps, so these tests step in at the
//! store's own points (`Points`). No test sleeps, and each wait for another
//! thread has a limit, so a test that fails does not hang.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{PoisonError, RwLock, RwLockReadGuard};

use obeya_port::store::{ChatKind, LineData, Lines as _, Shared as _, Speaker, Store as _};

use super::*;

#[path = "../../tests/support/repeat.rs"]
mod repeat;

/// The person who goes by `login`, as the store knows them.
fn own(login: &str) -> Owner {
    Owner::new(key_of(login), login)
}

/// Repeats this module's tests, when asked to.
#[test]
fn repeated() {
    repeat::repeat(&["shared::tests::"]);
}

/// The chat the files are in, of the factory `acme`.
const CID: &str = "aaaaaaaab";

/// The longest a test waits for another thread.
const LIMIT: Duration = Duration::from_secs(30);

/// A temp folder of its own, removed when the test ends.
struct TestDir(PathBuf);

impl TestDir {
    /// Made by this call alone: a name left by an earlier run is passed
    /// over, never used again.
    fn new() -> TestDir {
        static DIRS: AtomicUsize = AtomicUsize::new(0);
        loop {
            let n = DIRS.fetch_add(1, Ordering::SeqCst);
            let name = format!("obeya-store-unit-{}-{n}", std::process::id());
            let p = std::env::temp_dir().join(name);
            match std::fs::create_dir(&p) {
                Ok(()) => return TestDir(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("{}: {e}", p.display()),
            }
        }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// alice's store with one chat, and one file in it, `f1`.
struct World {
    dir: TestDir,
    s: Arc<SqliteStore>,
    p: Arc<Person>,
}

impl World {
    fn new() -> World {
        let dir = TestDir::new();
        let s = SqliteStore::open(&dir.0, || 100).expect("the store opens");
        s.own(&own("alice")).expect("alice's store opens");
        let p = s.person(&own("alice")).expect("alice's store opens");
        p.make_chat("acme", CID, ChatKind::Wizard, None, None, 100)
            .expect("a chat can be made")
            .expect("the chat is made");
        let w = World {
            dir,
            s: Arc::new(s),
            p,
        };
        w.add("f1").expect("the first file is kept");
        assert!(w.bytes("f1").is_file(), "the first file's bytes stand");
        w
    }

    fn bytes(&self, id: &str) -> PathBuf {
        self.p.files.join(id)
    }

    fn add(&self, id: &str) -> Result<(), StoreFail> {
        add(&self.s, CID, id)
    }

    /// The rows of the chat and of its files, read by a connection of the
    /// test's own, so what is not committed is not counted.
    fn rows(&self) -> (i64, Vec<String>) {
        let db = self.other();
        let chats = db
            .query_row("SELECT COUNT(*) FROM chats", [], |r| r.get(0))
            .expect("the chats are counted");
        let files = db
            .prepare("SELECT id FROM files ORDER BY id")
            .and_then(|mut s| s.query_map([], |r| r.get(0))?.collect())
            .expect("the files are listed");
        (chats, files)
    }

    /// Another connection to alice's file, as another process has, with no
    /// busy wait.
    fn other(&self) -> Connection {
        let path = self
            .dir
            .0
            .join("people")
            .join(format!("{}.db", self.p.owner.key()));
        let db = Connection::open(path).expect("a second connection opens");
        db.busy_timeout(Duration::ZERO)
            .expect("a second connection does not wait");
        db
    }

    /// Another connection holding the write lock, with the store's own not
    /// waiting for it.
    fn held_elsewhere(&self) -> Connection {
        lock(&self.p.conn)
            .busy_timeout(Duration::ZERO)
            .expect("the store's connection does not wait");
        let db = self.other();
        db.execute_batch("BEGIN IMMEDIATE")
            .expect("the write lock is taken");
        db
    }
}

fn add(s: &SqliteStore, cid: &str, id: &str) -> Result<(), StoreFail> {
    s.add_file(&own("alice"), cid, id, "a.txt", "text/plain", b"abc", 100)
}

/// Either removal, as whether it was done.
#[derive(Clone, Copy, Debug)]
enum Remove {
    Chat,
    All,
    /// A clearing of the chat's factory alone.
    Factory,
}

impl Remove {
    fn run(self, s: &SqliteStore) -> Result<bool, StoreFail> {
        match self {
            Remove::Chat => s.remove_chat(&own("alice"), "acme", CID).map(|r| r.done),
            Remove::All => s.clear(&own("alice"), None).map(|r| r.done.chats == 1),
            Remove::Factory => s
                .clear(&own("alice"), Some(&["acme"]))
                .map(|r| r.done.chats == 1),
        }
    }
}

/// `f` on a thread of its own; its answer is received, never joined, so a
/// wait for it has a limit.
fn spawn<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx
}

/// An upload that comes while a removal has taken its bytes: it has got as
/// far as it can without the lock before the removal goes on. Whoever takes
/// the lock next, a removal that is done leaves none of its bytes.
fn an_upload_beside_a_removal_leaves_no_bytes(how: Remove) {
    let w = World::new();
    let (gone, is_gone) = channel();
    let (go, may_go) = channel::<()>();
    w.p.points.bytes_gone.set(move || {
        gone.send(()).expect("the test is waiting");
        may_go
            .recv_timeout(LIMIT)
            .expect("the removal is let go on");
    });
    let (locking, is_locking) = channel();
    w.p.points.locking.set(move || {
        locking.send(()).expect("the test is waiting");
    });

    let s = Arc::clone(&w.s);
    let removal = spawn(move || how.run(&s));
    is_gone
        .recv_timeout(LIMIT)
        .expect("the removal's bytes are gone");
    assert!(!w.bytes("f1").exists(), "{how:?}: the first file is gone");
    let s = Arc::clone(&w.s);
    let upload = spawn(move || add(&s, CID, "f2"));
    is_locking
        .recv_timeout(LIMIT)
        .expect("the upload is about to take the lock");
    go.send(()).expect("the removal is waiting");

    let removed = removal.recv_timeout(LIMIT).expect("the removal answers");
    let uploaded = upload.recv_timeout(LIMIT).expect("the upload answers");
    assert_eq!(removed, Ok(true), "{how:?}: the removal is done");
    assert_eq!(w.rows(), (0, vec![]), "{how:?}: no row is left");
    assert!(
        !w.bytes("f2").exists(),
        "{how:?}: the removal is done, the upload answered {uploaded:?}, \
         and its bytes are still on the disk"
    );
    assert_eq!(
        uploaded,
        Err(StoreFail::Unwritable),
        "{how:?}: the upload's chat is gone"
    );
}

#[test]
fn an_upload_beside_a_chats_removal_leaves_no_bytes() {
    an_upload_beside_a_removal_leaves_no_bytes(Remove::Chat);
}

#[test]
fn an_upload_beside_a_clearing_leaves_no_bytes() {
    an_upload_beside_a_removal_leaves_no_bytes(Remove::All);
}

#[test]
fn an_upload_beside_a_factorys_clearing_leaves_no_bytes() {
    an_upload_beside_a_removal_leaves_no_bytes(Remove::Factory);
}

/// A removal that cannot have the write lock has touched nothing: not a
/// row, and not a byte.
fn a_busy_removal_touches_nothing(how: Remove) {
    let w = World::new();
    let held = w.held_elsewhere();
    assert_eq!(how.run(&w.s), Err(StoreFail::Busy), "{how:?}");
    drop(held);
    assert_eq!(
        w.rows(),
        (1, vec!["f1".to_owned()]),
        "{how:?}: every row stands"
    );
    assert!(
        w.bytes("f1").is_file(),
        "{how:?}: the removal answered Busy, and the file's bytes are gone"
    );
}

#[test]
fn a_busy_removal_of_a_chat_touches_nothing() {
    a_busy_removal_touches_nothing(Remove::Chat);
}

#[test]
fn a_busy_clearing_touches_nothing() {
    a_busy_removal_touches_nothing(Remove::All);
}

#[test]
fn a_busy_factorys_clearing_touches_nothing() {
    a_busy_removal_touches_nothing(Remove::Factory);
}

// What each call answers, whatever the order of its steps: these hold the
// answer alone, not what is left behind.

#[test]
fn pin_a_missing_chat() {
    let w = World::new();
    assert_eq!(
        add(&w.s, "aaaaaaaac", "f2"),
        Err(StoreFail::Unwritable),
        "a file needs its chat"
    );
    assert_eq!(
        w.s.remove_chat(&own("alice"), "acme", "aaaaaaaac"),
        Ok(Removal {
            done: false,
            after: None
        }),
        "a removal of no chat is not done, and no failure"
    );
}

#[test]
fn pin_an_id_already_used() {
    let w = World::new();
    assert_eq!(
        w.add("f1"),
        Err(StoreFail::Unwritable),
        "a row and a file have the id"
    );
    std::fs::remove_file(w.bytes("f1")).expect("the first file's bytes go");
    assert_eq!(
        w.add("f1"),
        Err(StoreFail::Unwritable),
        "a row alone has the id"
    );
}

#[test]
fn pin_a_file_that_already_exists() {
    let w = World::new();
    std::fs::write(w.bytes("f2"), b"another's").expect("the file is there first");
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
}

#[test]
fn pin_busy() {
    let w = World::new();
    let held = w.held_elsewhere();
    assert_eq!(w.add("f2"), Err(StoreFail::Busy));
    assert_eq!(Remove::Chat.run(&w.s), Err(StoreFail::Busy));
    assert_eq!(Remove::All.run(&w.s), Err(StoreFail::Busy));
    drop(held);
}

// A transaction that an earlier call left open on the store's own
// connection, as a COMMIT and then its ROLLBACK that both fail would.

impl World {
    /// Leaves a transaction open, with a change in it.
    fn left_open(&self) {
        lock(&self.p.conn)
            .execute_batch("BEGIN IMMEDIATE; UPDATE chats SET title = 'left open';")
            .expect("a transaction is left open");
    }

    /// The same store, its connections closed and opened again.
    fn reopened(self) -> World {
        let World { dir, s, p } = self;
        assert!(Arc::into_inner(s).is_some(), "nothing else holds the store");
        assert!(Arc::into_inner(p).is_some(), "nothing else holds alice's");
        let s = SqliteStore::open(&dir.0, || 100).expect("the store opens again");
        let p = s.person(&own("alice")).expect("alice's store opens again");
        World {
            dir,
            s: Arc::new(s),
            p,
        }
    }

    /// The chat's title and when it was pinned.
    fn chat(&self) -> (Option<String>, Option<i64>) {
        let c = self.p.chat("acme", CID).expect("the chat reads");
        let c = c.expect("the chat is there");
        (c.title, c.pinned_at)
    }
}

#[test]
fn a_read_sees_nothing_of_a_transaction_left_open() {
    let w = World::new();
    w.left_open();
    assert_eq!(w.chat(), (None, None));
}

#[test]
fn a_statement_after_a_transaction_left_open_is_kept() {
    let w = World::new();
    w.left_open();
    assert!(w.p.set_pinned(CID, Some(5)).is_ok(), "the pin is answered");
    let w = w.reopened();
    assert_eq!(w.chat(), (None, Some(5)), "the pin alone is kept");
}

#[test]
fn a_transaction_after_a_transaction_left_open_is_kept() {
    let w = World::new();
    w.left_open();
    let said =
        w.p.append(CID, 100, Speaker::Person, "hello", LineData::default());
    assert_eq!(said.map(|(l, _)| l.seq), Ok(1));
    let w = w.reopened();
    assert_eq!(w.chat(), (None, None), "nothing left open is kept");
    assert_eq!(w.p.lines(CID).map(|l| l.len()), Ok(1), "the line is kept");
}

#[test]
fn an_upload_after_a_transaction_left_open_is_kept() {
    let w = World::new();
    w.left_open();
    assert_eq!(w.add("f2"), Ok(()));
    let w = w.reopened();
    assert_eq!(w.chat(), (None, None), "nothing left open is kept");
    assert_eq!(w.rows().1, ["f1", "f2"], "the upload's row is kept");
    assert!(w.bytes("f2").is_file(), "and its bytes");
}

#[test]
fn a_removal_after_a_transaction_left_open_is_kept() {
    for how in [Remove::Chat, Remove::All, Remove::Factory] {
        let w = World::new();
        w.left_open();
        assert_eq!(how.run(&w.s), Ok(true), "{how:?}");
        let w = w.reopened();
        assert_eq!(w.rows(), (0, vec![]), "{how:?}: no row is left");
        assert!(!w.bytes("f1").exists(), "{how:?}: no bytes are left");
    }
}

/// A ROLLBACK that SQLite refuses, played by the point: nothing else here
/// makes a real one fail. The call fails, its work never runs, and once the
/// rollback works again, the next call is as it should be.
#[test]
fn a_call_fails_while_a_transaction_left_open_cannot_be_rolled_back() {
    let w = World::new();
    w.left_open();
    w.p.points.refuse_rollback.store(true, Ordering::SeqCst);
    assert_eq!(
        w.p.write(|_| -> rusqlite::Result<()> { panic!("the write runs") }),
        Err(StoreFail::Unwritable)
    );
    assert_eq!(
        w.p.read(|_| -> rusqlite::Result<()> { panic!("the read runs") }),
        Err(StoreFail::Unreadable)
    );
    assert_eq!(w.p.set_pinned(CID, Some(5)), Err(StoreFail::Unwritable));
    assert!(
        !lock(&w.p.conn).is_autocommit(),
        "the transaction is still open"
    );
    w.p.points.refuse_rollback.store(false, Ordering::SeqCst);
    assert_eq!(w.chat(), (None, None), "nothing left open is seen");
    assert!(w.p.set_pinned(CID, Some(6)).is_ok(), "a pin is answered");
    let w = w.reopened();
    assert_eq!(w.chat(), (None, Some(6)), "that pin alone is kept");
}

// The race again, with the other order forced: the removal has the lock
// first, and has answered before the upload tries to take it.

fn an_upload_that_locks_after_a_removal_leaves_no_bytes(how: Remove) {
    let w = World::new();
    let (gone, is_gone) = channel();
    let (go, may_go) = channel::<()>();
    w.p.points.bytes_gone.set(move || {
        gone.send(()).expect("the test is waiting");
        may_go
            .recv_timeout(LIMIT)
            .expect("the removal is let go on");
    });
    let (locking, is_locking) = channel();
    let (take, may_take) = channel::<()>();
    w.p.points.locking.set(move || {
        locking.send(()).expect("the test is waiting");
        may_take
            .recv_timeout(LIMIT)
            .expect("the upload is let go on");
    });

    let s = Arc::clone(&w.s);
    let removal = spawn(move || how.run(&s));
    is_gone
        .recv_timeout(LIMIT)
        .expect("the removal's bytes are gone");
    let s = Arc::clone(&w.s);
    let upload = spawn(move || add(&s, CID, "f2"));
    is_locking
        .recv_timeout(LIMIT)
        .expect("the upload is about to take the lock");
    go.send(()).expect("the removal is waiting");
    let removed = removal.recv_timeout(LIMIT).expect("the removal answers");
    assert_eq!(removed, Ok(true), "{how:?}: the removal is done");
    take.send(()).expect("the upload is waiting");
    let uploaded = upload.recv_timeout(LIMIT).expect("the upload answers");

    assert_eq!(
        uploaded,
        Err(StoreFail::Unwritable),
        "{how:?}: the upload's chat is gone"
    );
    assert_eq!(w.rows(), (0, vec![]), "{how:?}: no row is left");
    assert!(
        !w.bytes("f2").exists(),
        "{how:?}: the removal is done, the upload failed after it, \
         and its bytes are still on the disk"
    );
}

#[test]
fn an_upload_that_locks_after_a_chats_removal_leaves_no_bytes() {
    an_upload_that_locks_after_a_removal_leaves_no_bytes(Remove::Chat);
}

#[test]
fn an_upload_that_locks_after_a_clearing_leaves_no_bytes() {
    an_upload_that_locks_after_a_removal_leaves_no_bytes(Remove::All);
}

// Busy comes first: while another process has the write lock, nothing else
// is asked, and nothing changes.

#[test]
fn busy_comes_before_a_missing_chat() {
    let w = World::new();
    let held = w.held_elsewhere();
    let said = w.s.remove_chat(&own("alice"), "acme", "aaaaaaaac");
    assert_eq!(said, Err(StoreFail::Busy));
    drop(held);
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]));
    assert!(w.bytes("f1").is_file());
}

#[test]
fn busy_comes_before_the_wrong_factory() {
    let w = World::new();
    let held = w.held_elsewhere();
    let said = w.s.remove_chat(&own("alice"), "beta", CID);
    assert_eq!(said, Err(StoreFail::Busy));
    drop(held);
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]));
    assert!(w.bytes("f1").is_file());
}

/// Each of those, once the write lock is free: the retry says that the chat
/// is not there, and changes nothing. The chat's own factory still has it.
#[test]
fn a_busy_removal_of_no_chat_of_the_factory_says_so_on_a_retry() {
    for (factory, cid) in [("acme", "aaaaaaaac"), ("beta", CID)] {
        let w = World::new();
        let before = w.kept();
        let held = w.held_elsewhere();
        let said = w.s.remove_chat(&own("alice"), factory, cid);
        assert_eq!(said, Err(StoreFail::Busy), "{factory} {cid}");
        drop(held);
        let said = w.s.remove_chat(&own("alice"), factory, cid);
        let not_there = Removal {
            done: false,
            after: None,
        };
        assert_eq!(said, Ok(not_there), "{factory} {cid}: a retry");
        assert_eq!(w.kept(), before, "{factory} {cid}: nothing changed");
        assert_eq!(Remove::Chat.run(&w.s), Ok(true), "{factory} {cid}");
    }
}

#[test]
fn busy_comes_before_a_file_that_already_exists() {
    let w = World::new();
    std::fs::write(w.bytes("f2"), b"another's").expect("the file is there first");
    let held = w.held_elsewhere();
    assert_eq!(w.add("f2"), Err(StoreFail::Busy));
    drop(held);
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]));
    assert_eq!(
        std::fs::read(w.bytes("f2")).expect("the file reads"),
        b"another's"
    );
}

#[test]
fn busy_comes_before_a_folder_that_cannot_be_made() {
    let w = World::new();
    std::fs::remove_dir_all(&w.p.files).expect("the folder goes");
    std::fs::write(&w.p.files, b"not a folder").expect("a file is in its place");
    let held = w.held_elsewhere();
    assert_eq!(w.add("f2"), Err(StoreFail::Busy));
    drop(held);
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]));
    assert_eq!(
        std::fs::read(&w.p.files).expect("the file reads"),
        b"not a folder"
    );
}

#[test]
fn a_busy_upload_writes_no_bytes() {
    let w = World::new();
    let held = w.held_elsewhere();
    assert_eq!(w.add("f2"), Err(StoreFail::Busy));
    drop(held);
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]));
    assert!(
        !w.bytes("f2").exists(),
        "the upload answered Busy, and its bytes are on the disk"
    );
}

// A step that fails once the files have changed.

/// The point makes a real COMMIT fail: SQLite takes its row and then
/// refuses the COMMIT, and the transaction is still open.
#[test]
fn the_points_row_makes_sqlite_refuse_the_commit() {
    let w = World::new();
    let db = lock(&w.p.conn);
    w.p.points.refuse_commit.store(true, Ordering::SeqCst);
    db.execute_batch("BEGIN IMMEDIATE")
        .expect("a transaction begins");
    w.p.points
        .committing(&db)
        .expect("the row is taken until the COMMIT");
    let e = db
        .execute_batch("COMMIT")
        .expect_err("SQLite refuses the COMMIT");
    assert_eq!(
        e.sqlite_error_code(),
        Some(rusqlite::ErrorCode::ConstraintViolation)
    );
    assert!(!db.is_autocommit(), "the transaction is still open");
}

#[test]
fn a_removal_whose_commit_fails_keeps_its_rows_and_a_retry_finishes() {
    for how in [Remove::Chat, Remove::All, Remove::Factory] {
        let w = World::new();
        w.p.points.refuse_commit.store(true, Ordering::SeqCst);
        let said = how.run(&w.s);
        assert!(
            lock(&w.p.conn).is_autocommit(),
            "{how:?}: the transaction is over"
        );
        assert_eq!(said, Err(StoreFail::Unwritable), "{how:?}");
        assert_eq!(
            w.rows(),
            (1, vec!["f1".to_owned()]),
            "{how:?}: every row stands"
        );
        assert!(!w.bytes("f1").exists(), "{how:?}: its bytes are gone");
        assert_eq!(how.run(&w.s), Ok(true), "{how:?}: a retry finishes");
        assert_eq!(w.rows(), (0, vec![]), "{how:?}: no row is left");
    }
}

/// What `add_file` finds as it is about to delete its file: the file's
/// length, whether another connection can take the write lock, whether the
/// store's connection is free, and whether the files lock is held.
fn watch_taking_back(w: &World, id: &str) -> Receiver<(Option<u64>, bool, bool, bool)> {
    let (seen, was_seen) = channel();
    let (path, other, p) = (w.bytes(id), w.other(), Arc::downgrade(&w.p));
    w.p.points.taking_back.set(move || {
        let len = std::fs::metadata(path).ok().map(|m| m.len());
        let free = other.execute_batch("BEGIN IMMEDIATE; ROLLBACK;").is_ok();
        let p = p.upgrade().expect("the store stands");
        let conn = p.conn.try_lock().is_ok();
        let files = files_lock_of(&p).try_lock().is_err();
        seen.send((len, free, conn, files))
            .expect("the test is there");
    });
    was_seen
}

/// A handle of the test's own to the person's files lock, not yet locked.
fn files_lock_of(p: &Person) -> std::fs::File {
    std::fs::OpenOptions::new()
        .append(true)
        .open(&p.files_lock)
        .expect("the lock file opens")
}

#[test]
fn an_upload_whose_commit_fails_deletes_its_bytes_once_rolled_back() {
    let w = World::new();
    let seen = watch_taking_back(&w, "f2");
    w.p.points.refuse_commit.store(true, Ordering::SeqCst);
    let said = w.add("f2");
    assert!(lock(&w.p.conn).is_autocommit(), "the transaction is over");
    assert_eq!(said, Err(StoreFail::Unwritable));
    assert_eq!(
        seen.try_recv(),
        Ok((Some(3), true, true, true)),
        "only the files lock was held before the bytes went"
    );
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(!w.bytes("f2").exists(), "no bytes are kept");
    assert_eq!(w.add("f2"), Ok(()), "a retry is kept");
}

/// The COMMIT fails, and so does the rollback that must come before the
/// bytes are deleted (a statement SQLite refuses, sent in its place). The
/// bytes stay, and a clearing takes them.
#[test]
fn an_upload_whose_commit_and_rollback_fail_leaves_its_bytes() {
    let w = World::new();
    let seen = watch_taking_back(&w, "f2");
    w.p.points.refuse_commit.store(true, Ordering::SeqCst);
    w.refuse_rollback_at(&w.p.points.bytes_written);
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
    w.p.points.refuse_rollback.store(false, Ordering::SeqCst);
    assert!(seen.try_recv().is_err(), "nothing was deleted");
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(w.bytes("f2").is_file(), "the bytes stay");
    assert_eq!(Remove::All.run(&w.s), Ok(true));
    assert!(!w.bytes("f2").exists(), "a clearing takes them");
}

#[test]
fn a_removal_whose_commit_and_rollback_fail_keeps_its_rows() {
    for how in [Remove::Chat, Remove::All, Remove::Factory] {
        let w = World::new();
        w.p.points.refuse_commit.store(true, Ordering::SeqCst);
        w.refuse_rollback_at(&w.p.points.bytes_gone);
        assert_eq!(how.run(&w.s), Err(StoreFail::Unwritable), "{how:?}");
        w.p.points.refuse_rollback.store(false, Ordering::SeqCst);
        assert_eq!(w.rows(), (1, vec!["f1".to_owned()]), "{how:?}");
        assert!(!w.bytes("f1").exists(), "{how:?}: its bytes are gone");
        assert_eq!(how.run(&w.s), Ok(true), "{how:?}: a retry finishes");
    }
}

/// The file steps are behind the same check as every read and write.
#[test]
fn no_file_changes_while_a_transaction_left_open_cannot_be_rolled_back() {
    let w = World::new();
    w.left_open();
    w.p.points.refuse_rollback.store(true, Ordering::SeqCst);
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
    for how in [Remove::Chat, Remove::All, Remove::Factory] {
        assert_eq!(how.run(&w.s), Err(StoreFail::Unwritable), "{how:?}");
    }
    assert!(!w.bytes("f2").exists(), "no bytes are written");
    assert!(w.bytes("f1").is_file(), "no bytes are deleted");
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]), "every row stands");
    w.p.points.refuse_rollback.store(false, Ordering::SeqCst);
    assert_eq!(w.chat(), (None, None), "nothing left open is kept");
}

#[test]
fn a_partly_written_file_is_deleted_under_the_files_lock_alone() {
    let w = World::new();
    let seen = watch_taking_back(&w, "f2");
    w.p.points.cut_write.store(true, Ordering::SeqCst);
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
    assert_eq!(
        seen.try_recv(),
        Ok((Some(1), true, true, true)),
        "one byte was written, and only the files lock was held"
    );
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(!w.bytes("f2").exists(), "no bytes are kept");
    assert_eq!(w.add("f2"), Ok(()), "a retry is kept");
}

/// The write fails, and so does the delete of what it wrote.
#[test]
fn a_partly_written_file_that_will_not_go_stays_until_a_clearing() {
    use std::os::unix::fs::PermissionsExt as _;
    let w = World::new();
    let files = w.p.files.clone();
    let mode = |m| std::fs::Permissions::from_mode(m);
    let shut = files.clone();
    w.p.points.taking_back.set(move || {
        std::fs::set_permissions(&shut, mode(0o500)).expect("the folder is shut");
    });
    w.p.points.cut_write.store(true, Ordering::SeqCst);
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
    std::fs::set_permissions(&files, mode(0o700)).expect("the folder is open");
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(w.bytes("f2").is_file(), "the bytes stay");
    assert_eq!(Remove::Chat.run(&w.s), Ok(true));
    assert!(w.bytes("f2").is_file(), "no row names them to a removal");
    assert!(
        w.s.clear(&own("alice"), None).is_ok(),
        "the history is cleared"
    );
    assert!(!w.bytes("f2").exists(), "a clearing takes them");
}

/// A panic in the file step leaves what a crash there does, and the next
/// call works.
#[test]
fn a_panic_after_the_files_changed_leaves_what_a_crash_does() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let w = World::new();
    w.p.points.bytes_written.set(|| panic!("in the file step"));
    assert!(catch_unwind(AssertUnwindSafe(|| w.add("f2"))).is_err());
    assert!(lock(&w.p.conn).is_autocommit(), "it rolled back");
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(w.bytes("f2").is_file(), "the bytes stay");

    for how in [Remove::Chat, Remove::All] {
        let w = World::new();
        w.p.points.bytes_gone.set(|| panic!("in the file step"));
        assert!(catch_unwind(AssertUnwindSafe(|| how.run(&w.s))).is_err());
        assert!(lock(&w.p.conn).is_autocommit(), "{how:?}: it rolled back");
        assert_eq!(w.rows(), (1, vec!["f1".to_owned()]), "{how:?}");
        assert!(!w.bytes("f1").exists(), "{how:?}: its bytes are gone");
        assert_eq!(how.run(&w.s), Ok(true), "{how:?}: a retry finishes");
    }
}

// The sync: an upload's bytes are on the disk before its row is kept.

#[test]
fn an_upload_whose_sync_fails_keeps_no_bytes_and_no_row() {
    let w = World::new();
    let seen = watch_taking_back(&w, "f2");
    w.p.points.cut_sync.store(true, Ordering::SeqCst);
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable), "the sync fails");
    assert_eq!(
        seen.try_recv(),
        Ok((Some(3), true, true, true)),
        "the bytes were whole, and only the files lock was held"
    );
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(!w.bytes("f2").exists(), "no bytes are kept");
    assert_eq!(w.add("f2"), Ok(()), "a retry is kept");
}

/// The sync fails, and so does the delete of what it synced.
#[test]
fn an_upload_whose_sync_fails_and_whose_delete_fails_leaves_bytes_until_a_clearing() {
    use std::os::unix::fs::PermissionsExt as _;
    let w = World::new();
    let files = w.p.files.clone();
    let mode = |m| std::fs::Permissions::from_mode(m);
    let shut = files.clone();
    w.p.points.taking_back.set(move || {
        std::fs::set_permissions(&shut, mode(0o500)).expect("the folder is shut");
    });
    w.p.points.cut_sync.store(true, Ordering::SeqCst);
    let said = w.add("f2");
    std::fs::set_permissions(&files, mode(0o700)).expect("the folder is open");
    assert_eq!(said, Err(StoreFail::Unwritable), "the sync fails");
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(w.bytes("f2").is_file(), "the bytes stay");
    assert_eq!(Remove::Chat.run(&w.s), Ok(true));
    assert!(w.bytes("f2").is_file(), "no row names them to a removal");
    assert!(
        w.s.clear(&own("alice"), None).is_ok(),
        "the history is cleared"
    );
    assert!(!w.bytes("f2").exists(), "a clearing takes them");
}

#[test]
fn an_upload_is_synced_before_its_row_is_kept() {
    let w = World::new();
    let (is_here, go) = hold(&w.p.points.syncing);
    let s = Arc::clone(&w.s);
    let said = spawn(move || add(&s, CID, "f2"));
    is_here
        .recv_timeout(LIMIT)
        .expect("the upload comes to its sync");
    let len = std::fs::metadata(w.bytes("f2")).map(|m| m.len()).ok();
    assert_eq!(len, Some(3), "the bytes are whole before the sync");
    assert_eq!(w.rows().1, ["f1"], "no row is kept before the sync");
    go.send(()).expect("the upload waits");
    assert_eq!(said.recv_timeout(LIMIT), Ok(Ok(())), "the upload is kept");
    assert_eq!(w.rows().1, ["f1", "f2"], "its row is kept after the sync");
}

/// While a sync is held, the person's connection and SQLite's write lock
/// are free, and the files lock is not: a read works, a removal waits and
/// gives up having changed nothing, and another person's upload is kept.
#[test]
fn a_held_sync_holds_the_files_lock_and_not_the_connection() {
    let w = World::new();
    let (is_here, go) = hold(&w.p.points.syncing);
    let s = Arc::clone(&w.s);
    let said = spawn(move || add(&s, CID, "f2"));
    is_here
        .recv_timeout(LIMIT)
        .expect("the upload comes to its sync");
    w.nothing_is_held("a sync");
    let p = Arc::clone(&w.p);
    let read = spawn(move || p.chat("acme", CID).map(|c| c.is_some()));
    assert_eq!(read.recv_timeout(LIMIT), Ok(Ok(true)), "a read works");
    w.wait_for_files(SHORT);
    let before = w.kept();
    let s = Arc::clone(&w.s);
    let removal = spawn(move || Remove::Chat.run(&s));
    let removal = removal.recv_timeout(LIMIT).expect("the removal answers");
    assert_eq!(removal, Err(StoreFail::Busy), "it waits, then fails");
    assert_eq!(w.kept(), before, "the removal changed nothing");
    w.s.own(&own("bob")).expect("bob's store opens");
    let bob = w.s.person(&own("bob")).expect("bob's store opens");
    bob.make_chat("acme", CID, ChatKind::Wizard, None, None, 100)
        .expect("a chat can be made")
        .expect("the chat is made");
    let s = Arc::clone(&w.s);
    let bobs =
        spawn(move || s.add_file(&own("bob"), CID, "g1", "a.txt", "text/plain", b"abc", 100));
    assert_eq!(bobs.recv_timeout(LIMIT), Ok(Ok(())), "bob's upload is kept");
    go.send(()).expect("the upload waits");
    assert_eq!(said.recv_timeout(LIMIT), Ok(Ok(())), "the upload is kept");
    assert_eq!(w.rows().1, ["f1", "f2"], "its row is kept");
}

#[test]
fn an_upload_whose_folder_sync_fails_keeps_no_bytes_and_no_row() {
    let w = World::new();
    let seen = watch_taking_back(&w, "f2");
    w.p.points.cut_dir_sync.store(true, Ordering::SeqCst);
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable), "the sync fails");
    assert_eq!(
        seen.try_recv(),
        Ok((Some(3), true, true, true)),
        "the bytes were whole, and only the files lock was held"
    );
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(!w.bytes("f2").exists(), "no bytes are kept");
    assert_eq!(w.add("f2"), Ok(()), "a retry is kept");
}

/// The folder of the files is synced after each new file. When this upload
/// made that folder, as the first one ever does and the first after a
/// clearing, the two folders above it are synced too.
#[test]
fn an_upload_syncs_its_folder_and_the_folders_above_a_new_one() {
    let w = World::new();
    let files = w.p.files.clone();
    let person = files.parent().expect("the person's folder").to_owned();
    let people = person.parent().expect("the people's folder").to_owned();
    let new = [files.clone(), person, people];
    let synced = || std::mem::take(&mut *w.p.points.synced_dirs.lock().unwrap());
    assert_eq!(synced(), new, "the first upload ever made the folder");
    assert_eq!(w.add("f2"), Ok(()));
    let one = std::slice::from_ref(&files);
    assert_eq!(synced(), one, "the folder was there");
    assert!(
        w.s.clear(&own("alice"), None).is_ok(),
        "the history is cleared"
    );
    assert!(!files.exists(), "the clearing took the folder");
    w.p.make_chat("acme", CID, ChatKind::Wizard, None, None, 100)
        .expect("a chat can be made")
        .expect("the chat is made");
    assert_eq!(w.add("f3"), Ok(()));
    assert_eq!(synced(), new, "the first upload after a clearing");
}

// An upload that is refused.

#[test]
fn a_file_that_already_exists_is_left_as_it_was() {
    let w = World::new();
    std::fs::write(w.bytes("f2"), b"another's").expect("the file is there first");
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
    assert_eq!(
        std::fs::read(w.bytes("f2")).expect("the file reads"),
        b"another's"
    );
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
}

#[test]
fn an_upload_to_an_unknown_chat_leaves_nothing() {
    let w = World::new();
    assert_eq!(add(&w.s, "aaaaaaaac", "f2"), Err(StoreFail::Unwritable));
    assert_eq!(w.rows().1, ["f1"], "no row is kept");
    assert!(!w.bytes("f2").exists(), "no bytes are written");
}

/// The upload first: its bytes are written and its row is not. It holds
/// the files lock and nothing else, and the removal after it takes its row
/// and its bytes.
#[test]
fn an_upload_holds_the_files_lock_alone_and_a_removal_after_it_takes_everything() {
    for how in [Remove::Chat, Remove::All] {
        let w = World::new();
        let (is_here, go) = hold(&w.p.points.bytes_written);
        let s = Arc::clone(&w.s);
        let upload = spawn(move || add(&s, CID, "f2"));
        is_here
            .recv_timeout(LIMIT)
            .expect("the upload's bytes are written");
        assert!(w.bytes("f2").is_file(), "{how:?}: the bytes are there");
        w.nothing_is_held(&format!("{how:?}"));
        assert!(
            matches!(
                files_lock_of(&w.p).try_lock(),
                Err(TryLockError::WouldBlock)
            ),
            "{how:?}: no other call here, or in another process, has the files"
        );
        go.send(()).expect("the upload is waiting");
        let uploaded = upload.recv_timeout(LIMIT).expect("the upload answers");
        assert_eq!(uploaded, Ok(()), "{how:?}: the upload is kept");
        assert_eq!(w.rows().1, ["f1", "f2"], "{how:?}");

        assert_eq!(how.run(&w.s), Ok(true), "{how:?}: the removal is done");
        assert_eq!(w.rows(), (0, vec![]), "{how:?}: no row is left");
        for id in ["f1", "f2"] {
            assert!(!w.bytes(id).exists(), "{how:?}: {id}'s bytes are gone");
        }
    }
}

/// A removal that cannot read which files are the chat's is a failed read,
/// not a failed write, and takes nothing.
#[test]
fn pin_a_removal_that_cannot_read_its_files() {
    let w = World::new();
    w.other()
        .execute_batch("DROP TABLE files")
        .expect("the files' rows go");
    let said = w.s.remove_chat(&own("alice"), "acme", CID);
    assert_eq!(said, Err(StoreFail::Unreadable));
    assert_eq!(w.chat(), (None, None), "the chat is still there");
    assert!(w.bytes("f1").is_file(), "no bytes are deleted");
}

// What another caller finds while a call changes the person's bytes.

impl World {
    /// From when a call reaches `point`, SQLite refuses what is sent for a
    /// ROLLBACK.
    fn refuse_rollback_at(&self, point: &Pause) {
        let p = Arc::downgrade(&self.p);
        point.set(move || {
            let p = p.upgrade().expect("the store stands");
            p.points.refuse_rollback.store(true, Ordering::SeqCst);
        });
    }
}

/// Each call that changes a file's bytes, as whether it was done.
#[derive(Clone, Copy, Debug)]
enum Call {
    Upload,
    Removal(Remove),
}

const CALLS: [Call; 3] = [
    Call::Upload,
    Call::Removal(Remove::Chat),
    Call::Removal(Remove::All),
];

impl Call {
    fn run(self, s: &SqliteStore) -> Result<bool, StoreFail> {
        match self {
            Call::Upload => add(s, CID, "f2").map(|()| true),
            Call::Removal(how) => how.run(s),
        }
    }

    /// The point where its bytes have changed, and its rows have not.
    fn bytes_changed(self, p: &Person) -> &Pause {
        match self {
            Call::Upload => &p.points.bytes_written,
            Call::Removal(_) => &p.points.bytes_gone,
        }
    }
}

/// Holds the next call to reach `point` there: what says it is there, and
/// what lets it go on.
fn hold(point: &Pause) -> (Receiver<()>, std::sync::mpsc::Sender<()>) {
    let (here, is_here) = channel();
    let (go, may_go) = channel();
    point.set(move || {
        here.send(()).expect("the test is waiting");
        may_go.recv_timeout(LIMIT).expect("the call is let go on");
    });
    (is_here, go)
}

impl World {
    /// Neither the person's connection nor SQLite's write lock is held.
    /// Neither is waited for, so a held one fails here and not by a limit.
    fn nothing_is_held(&self, what: &str) {
        assert!(
            !matches!(
                self.p.conn.try_lock(),
                Err(std::sync::TryLockError::WouldBlock)
            ),
            "{what}: the person's connection is held while bytes change"
        );
        let said = self.other().execute_batch("BEGIN IMMEDIATE; ROLLBACK;");
        assert!(
            said.is_ok(),
            "{what}: SQLite's write lock is held while bytes change: {said:?}"
        );
    }
}

#[test]
fn nothing_is_held_while_bytes_change_and_other_calls_are_answered() {
    for call in CALLS {
        let w = World::new();
        let (is_here, go) = hold(call.bytes_changed(&w.p));
        let s = Arc::clone(&w.s);
        let said = spawn(move || call.run(&s));
        is_here
            .recv_timeout(LIMIT)
            .unwrap_or_else(|e| panic!("{call:?}: its bytes change: {e}"));
        w.nothing_is_held(&format!("{call:?}"));
        let p = Arc::clone(&w.p);
        let others = spawn(move || {
            let read = p.chat("acme", CID).map(|c| c.is_some());
            (read, p.set_title(CID, "meanwhile").is_ok())
        });
        let others = others.recv_timeout(LIMIT);
        assert_eq!(others, Ok((Ok(true), true)), "{call:?}: a read and a write");
        go.send(()).expect("the call is waiting");
        let said = said.recv_timeout(LIMIT).expect("the call answers");
        assert_eq!(said, Ok(true), "{call:?}");
    }
}

/// A message, a title and a new chat that come while a removal's bytes go:
/// each is kept, and goes only if the removal is of it.
#[test]
fn what_comes_while_a_removals_bytes_go_is_kept_unless_it_is_removed() {
    const NEXT: &str = "aaaaaaaac";
    for how in [Remove::Chat, Remove::All, Remove::Factory] {
        let w = World::new();
        let (is_here, go) = hold(&w.p.points.bytes_gone);
        let s = Arc::clone(&w.s);
        let removed = spawn(move || match how {
            Remove::Chat => s
                .remove_chat(&own("alice"), "acme", CID)
                .map(|r| u64::from(r.done)),
            Remove::All => s.clear(&own("alice"), None).map(|r| r.done.chats),
            Remove::Factory => s
                .clear(&own("alice"), Some(&["acme"]))
                .map(|r| r.done.chats),
        });
        is_here.recv_timeout(LIMIT).expect("the bytes are gone");
        w.nothing_is_held(&format!("{how:?}"));
        for cid in [CID, NEXT] {
            if cid == NEXT {
                w.p.make_chat("acme", NEXT, ChatKind::Wizard, None, None, 100)
                    .expect("a chat can be made")
                    .expect("the chat is made");
            }
            w.p.append(cid, 100, Speaker::Person, "hello", LineData::default())
                .expect("a line is kept");
            w.p.set_title(cid, "meanwhile").expect("a title is kept");
        }
        go.send(()).expect("the removal is waiting");
        let removed = removed.recv_timeout(LIMIT).expect("the removal answers");
        let title = |cid: &str| {
            let chat = w.p.chat("acme", cid).expect("the chat reads");
            chat.map(|c| c.title)
        };
        let lines = |cid: &str| w.p.lines(cid).map(|l| l.len());
        assert_eq!((title(CID), lines(CID)), (None, Ok(0)), "{how:?}");
        let next = (title(NEXT), lines(NEXT));
        match how {
            Remove::Chat => {
                assert_eq!(removed, Ok(1));
                let kept = Some(Some("meanwhile".to_owned()));
                assert_eq!(next, (kept, Ok(1)), "another chat stays");
            }
            Remove::All | Remove::Factory => {
                assert_eq!(removed, Ok(2), "the new chat is counted");
                assert_eq!(next, (None, Ok(0)), "and goes with the history");
            }
        }
        assert!(!w.bytes("f1").exists(), "{how:?}: its bytes are gone");
    }
}

// The files lock: who it keeps out, and how long it is waited for.

/// The chat rows, the file rows, and the files on the disk, in order.
type Kept = (i64, Vec<String>, Vec<String>);

impl World {
    fn kept(&self) -> Kept {
        let mut on_disk: Vec<String> = match std::fs::read_dir(&self.p.files) {
            Ok(files) => files
                .map(|f| f.expect("a file is listed").file_name())
                .map(|n| n.into_string().expect("a plain name"))
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(e) => panic!("the files are listed: {e}"),
        };
        on_disk.sort();
        let (chats, rows) = self.rows();
        (chats, rows, on_disk)
    }

    /// The files lock, held by a handle of the test's own.
    fn files_held(&self) -> std::fs::File {
        let held = files_lock_of(&self.p);
        held.try_lock().expect("the files lock is free");
        held
    }

    /// Calls wait for the files lock for `wait`, not `FILES_WAIT`.
    fn wait_for_files(&self, wait: Duration) {
        *self.p.points.files_wait.lock().unwrap() = Some(wait);
    }
}

/// Long enough for several tries, and short enough for a test.
const SHORT: Duration = Duration::from_millis(50);

/// A process started from this one holds a copy of each file this one has
/// open until it runs its program, and a copy of a lock file holds its
/// files lock (`flock`). So a test that needs the lock free the moment this
/// process lets go of it, with no wait, keeps process starts out while it
/// opens the lock file: it holds this as a reader, and `OtherProcess`
/// starts a process only with this held as a writer.
static STARTS: RwLock<()> = RwLock::new(());

/// No process is started from this one while it is held.
fn apart_from_starts() -> RwLockReadGuard<'static, ()> {
    STARTS.read().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn a_call_waits_5_s_for_the_files_lock() {
    assert_eq!(FILES_WAIT, Duration::from_secs(5));
    let w = World::new();
    assert_eq!(*w.p.points.files_wait.lock().unwrap(), None);
}

#[test]
fn a_call_that_cannot_have_the_files_lock_in_time_is_busy_and_changes_nothing() {
    for call in CALLS {
        let _apart = apart_from_starts();
        let w = World::new();
        let before = w.kept();
        w.wait_for_files(SHORT);
        let held = w.files_held();
        let s = Arc::clone(&w.s);
        let said = spawn(move || {
            let from = Instant::now();
            (call.run(&s), from.elapsed())
        });
        let (said, took) = said
            .recv_timeout(LIMIT)
            .unwrap_or_else(|e| panic!("{call:?}: the wait has a limit: {e}"));
        assert_eq!(said, Err(StoreFail::Busy), "{call:?}");
        assert!(took >= SHORT, "{call:?}: it waited only {took:?}");
        assert_eq!(w.kept(), before, "{call:?}: nothing changed");
        drop(held);
        assert_eq!(call.run(&w.s), Ok(true), "{call:?}: a retry is done");
    }
}

/// The lock is let go once the call has found it held, so the call has
/// waited for it.
#[test]
fn a_call_that_waits_for_the_files_lock_goes_on_once_it_is_free() {
    for call in CALLS {
        let _apart = apart_from_starts();
        let w = World::new();
        let held = w.files_held();
        let (waits, waited) = channel();
        w.p.points.waiting.set(move || {
            drop(held);
            waits.send(()).expect("the test is waiting");
        });
        let s = Arc::clone(&w.s);
        let said = spawn(move || call.run(&s));
        let waited = waited.recv_timeout(LIMIT);
        assert_eq!(waited, Ok(()), "{call:?}: it found the lock held");
        let said = said.recv_timeout(LIMIT).expect("the call answers");
        assert_eq!(said, Ok(true), "{call:?}");
    }
}

#[test]
fn a_files_lock_that_cannot_be_opened_is_unwritable_and_changes_nothing() {
    for call in CALLS {
        let w = World::new();
        let before = w.kept();
        std::fs::remove_file(&w.p.files_lock).expect("the lock file goes");
        std::fs::create_dir(&w.p.files_lock).expect("a folder is in its place");
        assert_eq!(call.run(&w.s), Err(StoreFail::Unwritable), "{call:?}");
        assert_eq!(w.kept(), before, "{call:?}: nothing changed");
    }
}

#[test]
fn the_lock_file_is_the_owners_alone_empty_and_outlives_every_call() {
    use std::os::unix::fs::MetadataExt as _;
    let w = World::new();
    let key = key_of("alice");
    let people = w.dir.0.join("people");
    assert_eq!(w.p.files_lock, people.join(format!("{key}.files-lock")));
    let lock = || std::fs::metadata(&w.p.files_lock).expect("the lock file is there");
    let first = lock();
    assert_eq!((first.mode() & 0o777, first.len()), (0o600, 0));
    for call in CALLS {
        assert_eq!(call.run(&w.s), Ok(true), "{call:?}");
        assert_eq!(lock().ino(), first.ino(), "{call:?}: it is the same file");
        if matches!(call, Call::Removal(Remove::Chat)) {
            w.p.make_chat("acme", CID, ChatKind::Wizard, None, None, 100)
                .expect("a chat can be made")
                .expect("the chat is made again");
        }
    }
    // A store opened with lock files in its folder passes over them.
    let w = w.reopened();
    assert_eq!(lock_ino(&w), first.ino());
}

fn lock_ino(w: &World) -> u64 {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::metadata(&w.p.files_lock)
        .expect("the lock file is there")
        .ino()
}

/// While another call is where its bytes have changed and its rows have
/// not, `second` is Busy and changes nothing. Then the other is let go on.
fn keeps_out(w: &World, what: &str, second: impl FnOnce() -> String, end_first: impl FnOnce()) {
    let between = w.kept();
    assert_eq!(second(), said(&Err(StoreFail::Busy)), "{what}");
    assert_eq!(w.kept(), between, "{what}: the second changed nothing");
    end_first();
}

fn said(answer: &Result<bool, StoreFail>) -> String {
    format!("{answer:?}")
}

/// The rows and the bytes name the same files.
fn agree(w: &World, what: &str) {
    let (_, rows, on_disk) = w.kept();
    assert_eq!(rows, on_disk, "{what}: each row has bytes, and no more");
}

#[test]
fn the_files_lock_keeps_out_another_thread() {
    for first in CALLS {
        for second in CALLS {
            let what = format!("{first:?}, then {second:?}");
            let w = World::new();
            let (is_here, go) = hold(first.bytes_changed(&w.p));
            let s = Arc::clone(&w.s);
            let done = spawn(move || first.run(&s));
            is_here.recv_timeout(LIMIT).expect("the first is under way");
            w.wait_for_files(SHORT);
            keeps_out(
                &w,
                &what,
                || said(&second.run(&w.s)),
                || go.send(()).expect("the first is waiting"),
            );
            let done = done.recv_timeout(LIMIT).expect("the first answers");
            assert_eq!(done, Ok(true), "{what}");
            agree(&w, &what);
            let _ = second.run(&w.s);
            agree(&w, &what);
        }
    }
}

// Another process: this test program, started again for one test.

const CHILD_STORE: &str = "OBEYA_STORE_TEST_CHILD";
const CHILD_CALL: &str = "OBEYA_STORE_TEST_CHILD_CALL";
const CHILD_HELD: &str = "OBEYA_STORE_TEST_CHILD_HELD";

/// Not a test of its own: what `OtherProcess` starts. On its own it has no
/// store, and does nothing.
#[test]
fn another_process() {
    use std::io::Write as _;
    let Ok(dir) = std::env::var(CHILD_STORE) else {
        return;
    };
    let tell = |what: &str| {
        let mut out = std::io::stdout();
        writeln!(out, "child: {what}").expect("the parent hears");
        out.flush().expect("the parent hears");
    };
    let call = std::env::var(CHILD_CALL).expect("a call is asked for");
    let call = CALLS
        .into_iter()
        .find(|c| format!("{c:?}") == call)
        .expect("the call is known");
    let s = SqliteStore::open(std::path::Path::new(&dir), || 100).expect("the store opens");
    let p = s.person(&own("alice")).expect("alice's store opens");
    if std::env::var(CHILD_HELD).is_ok() {
        call.bytes_changed(&p).set(move || {
            tell("here");
            let mut go = String::new();
            let read = std::io::stdin().read_line(&mut go);
            assert!(read.is_ok_and(|n| n > 0), "the parent lets it go on");
        });
    } else {
        *p.points.files_wait.lock().unwrap() = Some(SHORT);
    }
    tell(&said(&call.run(&s)));
}

/// This program again, making one call on the same store. It is killed if
/// the test ends first.
struct OtherProcess {
    process: std::process::Child,
    lines: Receiver<String>,
}

impl OtherProcess {
    fn start(w: &World, call: Call, held: bool) -> OtherProcess {
        use std::io::BufRead as _;
        use std::process::{Command, Stdio};
        let program = std::env::current_exe().expect("this program is known");
        let mut c = Command::new(program);
        c.args(["--exact", "shared::tests::another_process", "--nocapture"])
            .env(CHILD_STORE, &w.dir.0)
            .env(CHILD_CALL, format!("{call:?}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if held {
            c.env(CHILD_HELD, "1");
        }
        let mut process = {
            let _starting = STARTS.write().unwrap_or_else(PoisonError::into_inner);
            c.spawn().expect("the other process starts")
        };
        let out = process.stdout.take().expect("its output is piped");
        let (say, lines) = channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if let Some((_, told)) = line.split_once("child: ") {
                    let _ = say.send(told.to_owned());
                }
            }
        });
        OtherProcess { process, lines }
    }

    /// The next thing it tells.
    fn tells(&self) -> String {
        self.lines
            .recv_timeout(LIMIT)
            .expect("the other process tells")
    }

    fn go_on(&mut self) {
        use std::io::Write as _;
        let to = self.process.stdin.as_mut().expect("its input is piped");
        to.write_all(b"go\n").expect("it is waiting");
    }

    fn kill(&mut self) {
        self.process.kill().expect("it is killed");
        self.process.wait().expect("it has ended");
    }
}

impl Drop for OtherProcess {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[test]
fn the_files_lock_keeps_out_another_process() {
    for first in CALLS {
        for second in CALLS {
            let what = format!("here {first:?}, there {second:?}");
            let w = World::new();
            let (is_here, go) = hold(first.bytes_changed(&w.p));
            let s = Arc::clone(&w.s);
            let done = spawn(move || first.run(&s));
            is_here.recv_timeout(LIMIT).expect("the first is under way");
            keeps_out(
                &w,
                &what,
                || OtherProcess::start(&w, second, false).tells(),
                || go.send(()).expect("the first is waiting"),
            );
            let done = done.recv_timeout(LIMIT).expect("the first answers");
            assert_eq!(done, Ok(true), "{what}");
            agree(&w, &what);
        }
    }
}

#[test]
fn another_processs_files_lock_keeps_this_one_out() {
    for first in CALLS {
        for second in CALLS {
            let what = format!("there {first:?}, here {second:?}");
            let w = World::new();
            let mut there = OtherProcess::start(&w, first, true);
            assert_eq!(there.tells(), "here", "{what}");
            w.wait_for_files(SHORT);
            keeps_out(&w, &what, || said(&second.run(&w.s)), || there.go_on());
            assert_eq!(there.tells(), said(&Ok(true)), "{what}");
            agree(&w, &what);
        }
    }
}

/// Killed once its bytes have changed and before its COMMIT, as a crash:
/// the lock is free again, and what is left is what `change_files` says.
#[test]
fn a_process_killed_before_its_commit_leaves_what_a_retry_finishes() {
    for call in CALLS {
        // Not held across the start of its own process, which waits for
        // every reader to let go, this one too.
        let w = {
            let _apart = apart_from_starts();
            World::new()
        };
        let mut there = OtherProcess::start(&w, call, true);
        assert_eq!(there.tells(), "here", "{call:?}");
        there.kill();
        let _apart = apart_from_starts();
        let f = |ids: &[&str]| ids.iter().map(|&id| id.to_owned()).collect::<Vec<_>>();
        w.wait_for_files(Duration::ZERO);
        match call {
            Call::Upload => {
                assert_eq!(w.kept(), (1, f(&["f1"]), f(&["f1", "f2"])), "no row");
                assert_eq!(w.add("f3"), Ok(()), "another upload is kept");
                assert_eq!(Remove::All.run(&w.s), Ok(true), "a clearing");
            }
            Call::Removal(how) => {
                assert_eq!(w.kept(), (1, f(&["f1"]), f(&[])), "{how:?}: no bytes");
                assert_eq!(how.run(&w.s), Ok(true), "{how:?}: a retry finishes");
            }
        }
        assert_eq!(w.kept(), (0, f(&[]), f(&[])), "{call:?}: nothing is left");
    }
}

#[test]
fn a_panic_in_the_files_step_lets_go_of_the_files_lock() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    for call in CALLS {
        let _apart = apart_from_starts();
        let w = World::new();
        w.wait_for_files(Duration::ZERO);
        call.bytes_changed(&w.p).set(|| panic!("in the files step"));
        let caught = catch_unwind(AssertUnwindSafe(|| call.run(&w.s)));
        assert!(caught.is_err(), "{call:?}");
        w.nothing_is_held(&format!("{call:?}"));
        drop(w.files_held());
        assert_eq!(Remove::All.run(&w.s), Ok(true), "{call:?}: the next call");
        assert_eq!(w.kept(), (0, vec![], vec![]), "{call:?}");
    }
}

// What the check finds, before a byte changes.

#[test]
fn a_check_whose_rollback_fails_changes_nothing() {
    for call in CALLS {
        let w = World::new();
        let before = w.kept();
        w.p.points.refuse_rollback.store(true, Ordering::SeqCst);
        assert_eq!(call.run(&w.s), Err(StoreFail::Unwritable), "{call:?}");
        w.p.points.refuse_rollback.store(false, Ordering::SeqCst);
        assert_eq!(w.kept(), before, "{call:?}: nothing changed");
        assert_eq!(call.run(&w.s), Ok(true), "{call:?}: a retry is done");
    }
}

#[test]
fn a_check_that_cannot_read_the_files_changes_nothing() {
    // The removal of a chat says its read failed (a pin above). A clearing
    // answers as it did when the delete of those rows was what failed.
    let answers = [
        (Remove::Chat, StoreFail::Unreadable),
        (Remove::All, StoreFail::Unwritable),
    ];
    for (how, fail) in answers {
        let w = World::new();
        w.other()
            .execute_batch("ALTER TABLE files RENAME TO files_away")
            .expect("the files' rows are out of reach");
        assert_eq!(how.run(&w.s), Err(fail), "{how:?}");
        w.other()
            .execute_batch("ALTER TABLE files_away RENAME TO files")
            .expect("the files' rows are back");
        let f1 = || vec!["f1".to_owned()];
        assert_eq!(w.kept(), (1, f1(), f1()), "{how:?}: nothing changed");
        assert_eq!(how.run(&w.s), Ok(true), "{how:?}: a retry finishes");
    }
}

#[test]
fn an_insert_that_the_check_finds_refused_writes_no_bytes() {
    let w = World::new();
    std::fs::remove_file(w.bytes("f1")).expect("the first file's bytes go");
    assert_eq!(w.add("f1"), Err(StoreFail::Unwritable), "the id is used");
    assert!(!w.bytes("f1").exists(), "no bytes are written");
    let said = add(&w.s, "aaaaaaaac", "f2");
    assert_eq!(said, Err(StoreFail::Unwritable), "the chat is missing");
    assert!(!w.bytes("f2").exists(), "no bytes are written");
}

/// Not only are no bytes left: none were ever written.
#[test]
fn an_upload_that_the_check_stops_never_reaches_the_files() {
    let never = |what: &str, id: &str, cid: &str, held: bool, fail: StoreFail| {
        let w = World::new();
        let (reached, was_reached) = channel();
        let taking = reached.clone();
        let (written, taken) = (&w.p.points.bytes_written, &w.p.points.taking_back);
        written.set(move || reached.send("bytes written").expect("the test is there"));
        taken.set(move || taking.send("taking back").expect("the test is there"));
        if id == "f1" {
            std::fs::remove_file(w.bytes("f1")).expect("the first file's bytes go");
        }
        let held = held.then(|| w.held_elsewhere());
        assert_eq!(add(&w.s, cid, id), Err(fail), "{what}");
        drop(held);
        assert!(was_reached.try_recv().is_err(), "{what}: no file was made");
    };
    never(
        "a missing chat",
        "f2",
        "aaaaaaaac",
        false,
        StoreFail::Unwritable,
    );
    never("a used id", "f1", CID, false, StoreFail::Unwritable);
    never("a busy database", "f2", CID, true, StoreFail::Busy);
}

// What fails once the bytes have changed, whatever the check found.

/// What is left by `call`, whose rows did not change after its bytes had.
fn left_after(w: &World, call: Call, rows: &[&str]) {
    let rows: Vec<String> = rows.iter().map(|&id| id.to_owned()).collect();
    let on_disk = match call {
        // The upload's own file is deleted again, and only that one.
        Call::Upload => vec!["f1".to_owned()],
        Call::Removal(_) => vec![],
    };
    assert_eq!(w.kept(), (1, rows, on_disk), "{call:?}");
}

#[test]
fn a_call_busy_after_its_bytes_changed_fails_and_a_retry_finishes() {
    for call in CALLS {
        let w = World::new();
        lock(&w.p.conn)
            .busy_timeout(Duration::ZERO)
            .expect("the store's connection does not wait");
        let (other, (keep, kept)) = (w.other(), channel());
        call.bytes_changed(&w.p).set(move || {
            let begun = other.execute_batch("BEGIN IMMEDIATE");
            begun.expect("another process takes the write lock");
            keep.send(other).expect("the test is there");
        });
        assert_eq!(call.run(&w.s), Err(StoreFail::Busy), "{call:?}");
        drop(kept.try_recv().expect("the write lock was held"));
        left_after(&w, call, &["f1"]);
        assert_eq!(call.run(&w.s), Ok(true), "{call:?}: a retry finishes");
        agree(&w, &format!("{call:?}"));
    }
}

/// A removal's statement fails, and an upload's INSERT, only once the bytes
/// have changed: no check can find these.
#[test]
fn a_statement_that_fails_after_the_bytes_changed_fails_the_call() {
    for how in [Remove::Chat, Remove::All] {
        let call = Call::Removal(how);
        let w = World::new();
        let other = w.other();
        call.bytes_changed(&w.p).set(move || {
            other
                .execute_batch("ALTER TABLE commands RENAME TO commands_away")
                .expect("the commands are out of reach");
        });
        assert_eq!(how.run(&w.s), Err(StoreFail::Unwritable), "{how:?}");
        left_after(&w, call, &["f1"]);
        w.other()
            .execute_batch("ALTER TABLE commands_away RENAME TO commands")
            .expect("the commands are back");
        assert_eq!(how.run(&w.s), Ok(true), "{how:?}: a retry finishes");
        assert_eq!(w.kept(), (0, vec![], vec![]), "{how:?}");
    }

    let w = World::new();
    let seen = watch_taking_back(&w, "f2");
    let other = w.other();
    w.p.points.bytes_written.set(move || {
        other
            .execute_batch("UPDATE files SET id = 'f2' WHERE id = 'f1'")
            .expect("another has the id now");
    });
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
    assert_eq!(
        seen.try_recv(),
        Ok((Some(3), true, true, true)),
        "only the files lock was held before the bytes went"
    );
    left_after(&w, Call::Upload, &["f2"]);
}

/// As an older Obeya could change them: it does not take the files lock.
#[test]
fn rows_that_are_not_as_the_check_found_them_fail_a_removal() {
    const ADDED: &str = "INSERT INTO files (id, cid, name, kind, size, at)
         VALUES ('f9', 'aaaaaaaab', 'a.txt', 'text/plain', 3, 100)";
    for how in [Remove::Chat, Remove::All] {
        let call = Call::Removal(how);
        let w = World::new();
        let other = w.other();
        call.bytes_changed(&w.p).set(move || {
            other.execute_batch(ADDED).expect("a file row is added");
        });
        assert_eq!(how.run(&w.s), Err(StoreFail::Unwritable), "{how:?}");
        left_after(&w, call, &["f1", "f9"]);
        assert_eq!(how.run(&w.s), Ok(true), "{how:?}: a retry finishes");
        assert_eq!(w.kept(), (0, vec![], vec![]), "{how:?}");
    }

    // The chat is another factory's by then.
    let w = World::new();
    let other = w.other();
    w.p.points.bytes_gone.set(move || {
        other
            .execute_batch("UPDATE chats SET factory = 'beta'")
            .expect("the chat moves");
    });
    let said = Remove::Chat.run(&w.s);
    assert_eq!(said, Err(StoreFail::Unwritable));
    left_after(&w, Call::Removal(Remove::Chat), &["f1"]);
}

/// The chat of the factory `beta`, made in alice's store beside `CID`.
const BETA: &str = "aaaaaaaad";

impl World {
    fn beta(&self) {
        self.p
            .make_chat("beta", BETA, ChatKind::Wizard, None, None, 100)
            .expect("a chat can be made")
            .expect("the chat is made");
    }

    /// An upload into `cid` whose write and take back both fail: its
    /// bytes stay, and no row names them.
    fn left_bytes(&self, cid: &str, id: &str) {
        use std::os::unix::fs::PermissionsExt as _;
        let files = self.p.files.clone();
        let mode = |m| std::fs::Permissions::from_mode(m);
        let shut = files.clone();
        self.p.points.taking_back.set(move || {
            std::fs::set_permissions(&shut, mode(0o500)).expect("the folder is shut");
        });
        self.p.points.cut_write.store(true, Ordering::SeqCst);
        assert_eq!(add(&self.s, cid, id), Err(StoreFail::Unwritable));
        self.p.points.taking_back.set(|| {});
        std::fs::set_permissions(&files, mode(0o700)).expect("the folder is open");
        assert!(self.bytes(id).is_file(), "the bytes stay");
    }
}

/// Adversarial: the bytes of a failed upload into an acme chat, as in
/// `a_partly_written_file_that_will_not_go_stays_until_a_clearing`, then a
/// clearing of acme alone.
#[test]
fn adv_a_factorys_clearing_takes_left_bytes_of_its_chat() {
    use std::os::unix::fs::PermissionsExt as _;
    let w = World::new();
    let files = w.p.files.clone();
    let mode = |m| std::fs::Permissions::from_mode(m);
    let shut = files.clone();
    w.p.points.taking_back.set(move || {
        std::fs::set_permissions(&shut, mode(0o500)).expect("the folder is shut");
    });
    w.p.points.cut_write.store(true, Ordering::SeqCst);
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
    std::fs::set_permissions(&files, mode(0o700)).expect("the folder is open");
    assert!(w.bytes("f2").is_file(), "the bytes stay");
    let r =
        w.s.clear(&own("alice"), Some(&["acme"]))
            .expect("acme is cleared");
    assert_eq!(r.done.chats, 1, "the acme chat went");
    assert!(
        !w.bytes("f2").exists(),
        "the acme clearing takes the left bytes of its chat"
    );
}

/// Bytes no row names belong to no chat that is there, whichever factory
/// they were sent to: a clearing of acme takes those another factory's
/// failed upload left, and keeps that factory's files that rows name.
#[test]
fn a_factorys_clearing_takes_bytes_another_factorys_upload_left() {
    let w = World::new();
    w.beta();
    add(&w.s, BETA, "f3").expect("beta's file is kept");
    w.left_bytes(BETA, "f4");
    let r =
        w.s.clear(&own("alice"), Some(&["acme"]))
            .expect("acme is cleared");
    assert_eq!(r.done.chats, 1, "the acme chat went");
    assert!(!w.bytes("f4").exists(), "the left bytes are taken");
    assert!(!w.bytes("f1").exists(), "acme's file is taken");
    assert!(w.bytes("f3").is_file(), "beta's file stays");
    assert_eq!(w.rows(), (1, vec!["f3".to_owned()]), "beta's rows stay");
}

/// An upload into beta that has written its bytes, and not yet kept its
/// row, when a clearing of acme comes: the clearing waits for the files
/// lock the upload holds, and then finds its row, so its bytes stay.
#[test]
fn an_upload_in_another_factory_during_a_factorys_clearing_keeps_its_bytes() {
    let w = World::new();
    w.beta();
    let (written, go) = hold(&w.p.points.bytes_written);
    let s = Arc::clone(&w.s);
    let upload = spawn(move || add(&s, BETA, "f3"));
    written.recv_timeout(LIMIT).expect("the bytes are written");
    let (waits, may_wait) = channel();
    w.p.points.waiting.set(move || {
        let _ = waits.send(());
    });
    let s = Arc::clone(&w.s);
    let clearing = spawn(move || {
        s.clear(&own("alice"), Some(&["acme"]))
            .map(|r| r.done.chats)
    });
    may_wait
        .recv_timeout(LIMIT)
        .expect("the clearing waits for the files lock");
    go.send(()).expect("the upload is waiting");
    assert_eq!(
        upload.recv_timeout(LIMIT).expect("the upload answers"),
        Ok(())
    );
    assert_eq!(
        clearing.recv_timeout(LIMIT).expect("the clearing answers"),
        Ok(1)
    );
    assert!(w.bytes("f3").is_file(), "the upload's bytes stay");
    assert_eq!(w.rows(), (1, vec!["f3".to_owned()]), "and its row");
    assert!(!w.bytes("f1").exists(), "acme's file is taken");
}

/// A folder in the files folder that no row names, as one left by hand: a
/// clearing of acme takes it with its own files, and keeps beta's, so a
/// later clearing is not stopped by it.
#[test]
fn a_factorys_clearing_takes_a_folder_no_row_names() {
    let w = World::new();
    w.beta();
    add(&w.s, BETA, "f3").expect("beta's file is kept");
    let folder = w.bytes("left");
    std::fs::create_dir(&folder).expect("a folder is made");
    std::fs::write(folder.join("inner"), b"abc").expect("a file is in it");
    let r =
        w.s.clear(&own("alice"), Some(&["acme"]))
            .expect("acme is cleared");
    assert_eq!(r.done.chats, 1, "the acme chat went");
    assert!(!w.bytes("f1").exists(), "acme's file is taken");
    assert!(!folder.exists(), "the folder is taken");
    assert!(w.bytes("f3").is_file(), "beta's file stays");
    assert_eq!(w.rows(), (1, vec!["f3".to_owned()]), "beta's rows stay");
    let again =
        w.s.clear(&own("alice"), Some(&["acme"]))
            .expect("a retry clears");
    assert_eq!(again.done.chats, 0, "nothing of acme is left");
    assert!(w.bytes("f3").is_file(), "beta's file stays");
}

/// A link in the files folder to a file outside it: the clearing takes the
/// link and never follows it.
#[test]
fn a_factorys_clearing_takes_a_link_and_not_what_it_points_at() {
    let w = World::new();
    let outside = TestDir::new();
    let target = outside.0.join("target");
    std::fs::write(&target, b"abc").expect("the target is written");
    let link = w.bytes("link");
    std::os::unix::fs::symlink(&target, &link).expect("the link is made");
    w.s.clear(&own("alice"), Some(&["acme"]))
        .expect("acme is cleared");
    assert!(link.symlink_metadata().is_err(), "the link is taken");
    assert!(target.is_file(), "its target stays");
}

/// A files folder that is a link: a clearing of one factory does not follow
/// it and fails, every row and every byte where it was; the whole clearing
/// takes the link alone.
#[test]
fn a_factorys_clearing_does_not_follow_a_linked_files_folder() {
    let w = World::new();
    let outside = TestDir::new();
    let real = outside.0.join("files");
    std::fs::rename(&w.p.files, &real).expect("the folder moves");
    std::os::unix::fs::symlink(&real, &w.p.files).expect("the link is made");
    assert_eq!(
        w.s.clear(&own("alice"), Some(&["acme"]))
            .map(|r| r.done.chats),
        Err(StoreFail::Unwritable)
    );
    assert!(real.join("f1").is_file(), "the bytes behind the link stay");
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]), "the rows stay");
    assert!(
        w.s.clear(&own("alice"), None).is_ok(),
        "the whole clearing goes"
    );
    assert!(w.p.files.symlink_metadata().is_err(), "the link is taken");
    assert!(real.join("f1").is_file(), "and not what it points at");
}
