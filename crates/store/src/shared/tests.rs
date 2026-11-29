//! A file's bytes and its row, against what can come between them: another
//! call on the same person, another process, and a step that fails. The
//! port sees neither the bytes nor the steps, so these tests step in at the
//! store's own points (`Points`). No test sleeps, and each wait for another
//! thread has a limit, so a test that fails does not hang.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};

use obeya_port::store::{ChatKind, LineData, Lines as _, Shared as _, Speaker, Store as _};

use super::*;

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
        s.own("alice").expect("alice's store opens");
        let p = s.person("alice").expect("alice's store opens");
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
        let path = self.dir.0.join("people").join(format!("{}.db", self.p.key));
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
    s.add_file("alice", cid, id, "a.txt", "text/plain", b"abc", 100)
}

/// Either removal, as whether it was done.
#[derive(Clone, Copy, Debug)]
enum Remove {
    Chat,
    All,
}

impl Remove {
    fn run(self, s: &SqliteStore) -> Result<bool, StoreFail> {
        match self {
            Remove::Chat => s.remove_chat("alice", "acme", CID).map(|r| r.done),
            Remove::All => s.clear("alice").map(|r| r.done.chats == 1),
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
        w.s.remove_chat("alice", "acme", "aaaaaaaac"),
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
        let p = s.person("alice").expect("alice's store opens again");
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
    for how in [Remove::Chat, Remove::All] {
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
    let said = w.s.remove_chat("alice", "acme", "aaaaaaaac");
    assert_eq!(said, Err(StoreFail::Busy));
    drop(held);
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]));
    assert!(w.bytes("f1").is_file());
}

#[test]
fn busy_comes_before_the_wrong_factory() {
    let w = World::new();
    let held = w.held_elsewhere();
    let said = w.s.remove_chat("alice", "beta", CID);
    assert_eq!(said, Err(StoreFail::Busy));
    drop(held);
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]));
    assert!(w.bytes("f1").is_file());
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
    for how in [Remove::Chat, Remove::All] {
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
/// length, and whether another connection can take the write lock.
fn watch_taking_back(w: &World, id: &str) -> Receiver<(Option<u64>, bool)> {
    let (seen, was_seen) = channel();
    let (path, other) = (w.bytes(id), w.other());
    w.p.points.taking_back.set(move || {
        let len = std::fs::metadata(path).ok().map(|m| m.len());
        let free = other.execute_batch("BEGIN IMMEDIATE; ROLLBACK;").is_ok();
        seen.send((len, free)).expect("the test is there");
    });
    was_seen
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
        Ok((Some(3), true)),
        "the write lock was free before the bytes went"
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
    w.p.points.refuse_rollback.store(true, Ordering::SeqCst);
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
    for how in [Remove::Chat, Remove::All] {
        let w = World::new();
        w.p.points.refuse_commit.store(true, Ordering::SeqCst);
        w.p.points.refuse_rollback.store(true, Ordering::SeqCst);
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
    for how in [Remove::Chat, Remove::All] {
        assert_eq!(how.run(&w.s), Err(StoreFail::Unwritable), "{how:?}");
    }
    assert!(!w.bytes("f2").exists(), "no bytes are written");
    assert!(w.bytes("f1").is_file(), "no bytes are deleted");
    assert_eq!(w.rows(), (1, vec!["f1".to_owned()]), "every row stands");
    w.p.points.refuse_rollback.store(false, Ordering::SeqCst);
    assert_eq!(w.chat(), (None, None), "nothing left open is kept");
}

#[test]
fn a_partly_written_file_is_deleted_before_the_rollback() {
    let w = World::new();
    let seen = watch_taking_back(&w, "f2");
    w.p.points.cut_write.store(true, Ordering::SeqCst);
    assert_eq!(w.add("f2"), Err(StoreFail::Unwritable));
    assert_eq!(
        seen.try_recv(),
        Ok((Some(1), false)),
        "one byte was written, and the transaction was still open"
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
    assert!(w.s.clear("alice").is_ok(), "the history is cleared");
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

/// The upload first: its bytes are written and its transaction is open, so
/// it holds both locks, and the removal after it takes its row and its
/// bytes.
#[test]
fn an_upload_holds_both_locks_and_a_removal_after_it_takes_everything() {
    for how in [Remove::Chat, Remove::All] {
        let w = World::new();
        let (written, is_written) = channel();
        let (go, may_go) = channel::<()>();
        w.p.points.bytes_written.set(move || {
            written.send(()).expect("the test is waiting");
            may_go.recv_timeout(LIMIT).expect("the upload is let go on");
        });
        let s = Arc::clone(&w.s);
        let upload = spawn(move || add(&s, CID, "f2"));
        is_written
            .recv_timeout(LIMIT)
            .expect("the upload's bytes are written");
        assert!(w.bytes("f2").is_file(), "{how:?}: the bytes are there");
        assert!(
            matches!(
                w.p.conn.try_lock(),
                Err(std::sync::TryLockError::WouldBlock)
            ),
            "{how:?}: no other call here has the connection"
        );
        let e = w
            .other()
            .execute_batch("BEGIN IMMEDIATE")
            .expect_err("another process cannot write");
        assert_eq!(StoreFail::of_write(&e), StoreFail::Busy, "{how:?}");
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
    let said = w.s.remove_chat("alice", "acme", CID);
    assert_eq!(said, Err(StoreFail::Unreadable));
    assert_eq!(w.chat(), (None, None), "the chat is still there");
    assert!(w.bytes("f1").is_file(), "no bytes are deleted");
}

// What another caller finds while a call changes the person's bytes.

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
    for how in [Remove::Chat, Remove::All] {
        let w = World::new();
        let (is_here, go) = hold(&w.p.points.bytes_gone);
        let s = Arc::clone(&w.s);
        let removed = spawn(move || match how {
            Remove::Chat => s
                .remove_chat("alice", "acme", CID)
                .map(|r| u64::from(r.done)),
            Remove::All => s.clear("alice").map(|r| r.done.chats),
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
            Remove::All => {
                assert_eq!(removed, Ok(2), "the new chat is counted");
                assert_eq!(next, (None, Ok(0)), "and goes with the history");
            }
        }
        assert!(!w.bytes("f1").exists(), "{how:?}: its bytes are gone");
    }
}
