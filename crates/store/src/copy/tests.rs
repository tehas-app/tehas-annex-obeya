//! The copy from before the shared file's change of schema: made whole or
//! not at all, whatever ends a start on the way, read by an Obeya from
//! before the change, and empty of what was cleared since. The file keys
//! here are words, so no key can be mistaken for a login's.

use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::sync::PoisonError;
use std::sync::atomic::{AtomicI64, AtomicUsize};

use obeya_port::store::{Account, ChatKind, Chats as _, Shared as _};

use super::*;
use crate::shared::SHARED_STEPS;

/// A temp folder of its own, removed when the test ends.
pub(crate) struct TestDir(pub(crate) PathBuf);

impl TestDir {
    /// Made by this call alone: a name that is there already is passed over.
    pub(crate) fn new() -> TestDir {
        static DIRS: AtomicUsize = AtomicUsize::new(0);
        loop {
            let n = DIRS.fetch_add(1, Ordering::SeqCst);
            let name = format!("obeya-store-copy-{}-{n}", std::process::id());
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

/// A step of making the copy at which a test steps in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The file is made, and holds nothing yet.
    HalfWritten,
    /// SQLite has written it, and nothing has checked it.
    Written,
    BeforeRename,
    AfterRename,
    BeforeRaise,
}

const STOPS: [Stop; 5] = [
    Stop::HalfWritten,
    Stop::Written,
    Stop::BeforeRename,
    Stop::AfterRename,
    Stop::BeforeRaise,
];

type Act = Box<dyn FnOnce(&Path) -> Result<(), String> + Send>;

static ACTS: Mutex<Vec<(PathBuf, Stop, Act)>> = Mutex::new(Vec::new());

/// Does `act` when the start of the store in `root` reaches `stop`.
fn stop_at(
    root: &Path,
    stop: Stop,
    act: impl FnOnce(&Path) -> Result<(), String> + Send + 'static,
) {
    lock_acts().push((root.to_owned(), stop, Box::new(act)));
}

fn lock_acts() -> std::sync::MutexGuard<'static, Vec<(PathBuf, Stop, Act)>> {
    ACTS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn reach(stop: Stop, new: &Path) -> Result<(), String> {
    let act = {
        let mut acts = lock_acts();
        let at = acts
            .iter()
            .position(|(root, s, _)| *s == stop && new.starts_with(root));
        at.map(|at| acts.swap_remove(at).2)
    };
    act.map_or(Ok(()), |act| act(new))
}

/// Every row of a file, each with the name of its table.
type AllRows = Vec<(String, Vec<String>)>;

const DAY: i64 = 86_400_000;
/// When the store is raised, in milliseconds.
const RAISED: i64 = 1_000 * DAY;

/// Words that are found again when they are left anywhere.
const TEXT: &str = "Quokkas count the merged pears.";
const OTHER_TEXT: &str = "Wombats weigh the late plums.";
const CID: &str = "q7w3e9r2t";
const OTHER_CID: &str = "z5x8c1v6b";

fn owner(login: &str) -> Owner {
    Owner::new(key_of(login), login)
}

fn live(root: &Path) -> PathBuf {
    root.join("obeya.db")
}

fn copy(root: &Path) -> PathBuf {
    root.join("obeya.db.before-2")
}

fn new_copy(root: &Path) -> PathBuf {
    root.join("obeya.db.before-2.new")
}

/// An Obeya from before the change opens the shared file.
fn older(root: &Path) -> Result<Connection, OpenError> {
    open(&live(root), &SHARED_STEPS[..1], |_, _| Ok(()))
}

/// The rows an Obeya from before the change reads.
fn older_rows(db: &Connection) -> AllRows {
    let mut rows = everything(db).expect("every row reads");
    rows.retain(|(table, _)| !table.starts_with("sqlite_"));
    rows
}

/// A store as an Obeya from before the change left it: robin and kim each
/// have a watch row and a shared command.
fn old_store() -> (TestDir, AllRows) {
    let dir = TestDir::new();
    let db = older(&dir.0).expect("the older store opens");
    for (login, cid, text) in [("robin", CID, TEXT), ("kim", OTHER_CID, OTHER_TEXT)] {
        db.execute(
            "INSERT INTO people (key, login, seen) VALUES (?1, ?2, 5)",
            [key_of(login), login.to_owned()],
        )
        .expect("a person is kept");
        db.execute(
            "INSERT INTO watch (key, factory, issue, cid) VALUES (?1, 'acme', 431, ?2)",
            [key_of(login), cid.to_owned()],
        )
        .expect("a watch row is kept");
        db.execute(
            "INSERT INTO commands (factory, name, text, by, at) VALUES ('acme', 'check', ?1, ?2, 5)",
            [text, login],
        )
        .expect("a command is kept");
    }
    // Pages enough that a damaged one is not the first.
    db.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 300)
         INSERT INTO commands (factory, name, text, by, at)
         SELECT 'beta', 'filler-' || i, printf('%0200d', i), 'kim', i FROM n;",
    )
    .expect("the filler is kept");
    let rows = older_rows(&db);
    (dir, rows)
}

fn start(root: &Path, now: i64) -> Result<SqliteStore, OpenError> {
    SqliteStore::open(root, move || now)
}

/// The failure of a start that has to fail.
fn refused(root: &Path, now: i64) -> OpenError {
    match start(root, now) {
        Ok(_) => panic!("the store opened"),
        Err(e) => e,
    }
}

fn version(path: &Path) -> i64 {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .expect("the file opens");
    db.query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("its version reads")
}

/// The rows of a file as it lies there, by a connection that ends anything
/// left beside it.
fn rows_of(path: &Path) -> AllRows {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .expect("the file opens");
    check(&db).expect("the file is whole");
    older_rows(&db)
}

fn stray(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .expect("the folder reads")
        .map(|f| {
            f.expect("a name")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|n| n.starts_with("obeya.db.before-2") && n != "obeya.db.before-2")
        .collect();
    names.sort();
    names
}

/// The files of the store that hold `word`, by a look at their bytes.
fn holding(dir: &Path, word: &str) -> Vec<String> {
    let mut found = Vec::new();
    for f in std::fs::read_dir(dir).expect("the folder reads") {
        let path = f.expect("a file").path();
        if path.is_dir() {
            found.extend(holding(&path, word));
        } else if std::fs::read(&path)
            .expect("the file reads")
            .windows(word.len())
            .any(|w| w == word.as_bytes())
        {
            found.push(path.display().to_string());
        }
    }
    found
}

#[test]
fn the_copy_is_the_store_as_it_was_and_its_day_stands_in_the_store() {
    let (dir, before) = old_store();
    let s = start(&dir.0, RAISED).expect("the store opens");
    let until = RAISED + 30 * DAY;
    assert_eq!(s.notes(), [Note::Made { until }]);
    drop(s);
    assert_eq!(version(&live(&dir.0)), 2);
    assert_eq!(version(&copy(&dir.0)), 1);
    assert_eq!(rows_of(&copy(&dir.0)), before);
    let (kept, of) = (
        std::fs::metadata(copy(&dir.0)).expect("the copy is there"),
        std::fs::metadata(live(&dir.0)).expect("the store is there"),
    );
    assert_eq!(kept.permissions().mode() & 0o7777, 0o600);
    assert_eq!((kept.uid(), kept.gid()), (of.uid(), of.gid()));
    assert_eq!(stray(&dir.0), Vec::<String>::new());
    let days: AllRows = everything(&Connection::open(live(&dir.0)).expect("the store opens"))
        .expect("the store reads")
        .into_iter()
        .filter(|(table, _)| table == "copied")
        .collect();
    assert_eq!(
        days,
        [("copied".to_owned(), vec![format!("Integer({RAISED})")])]
    );
}

/// The day is kept by the raise itself. A start that ended right after it
/// would else leave a copy whose days begin at some later start.
#[test]
fn the_day_of_the_copy_is_the_raises_own() {
    let (dir, _) = old_store();
    let asked = std::sync::atomic::AtomicI64::new(0);
    let s = SqliteStore::open(&dir.0, move || {
        RAISED + DAY * asked.fetch_add(1, Ordering::SeqCst)
    })
    .expect("the store opens");
    let day: i64 = lock(&s.shared)
        .query_row("SELECT at FROM copied", [], |r| r.get(0))
        .expect("one day is kept");
    assert_eq!(day, RAISED);
}

/// Its rights are the owner's alone from the first moment, not only at the
/// end.
#[test]
fn a_copy_that_is_not_finished_is_the_owners_alone_too() {
    let (dir, _) = old_store();
    let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
    for stop in [Stop::HalfWritten, Stop::Written] {
        let seen = std::sync::Arc::clone(&seen);
        stop_at(&dir.0, stop, move |new| {
            let mode = std::fs::metadata(new).map_err(|e| e.to_string())?.mode();
            seen.lock().expect("the list").push(mode & 0o7777);
            Ok(())
        });
    }
    start(&dir.0, RAISED).expect("the store opens");
    assert_eq!(*seen.lock().expect("the list"), [0o600, 0o600]);
}

#[test]
fn a_new_store_has_no_copy() {
    let dir = TestDir::new();
    let s = start(&dir.0, RAISED).expect("the store opens");
    assert_eq!(s.notes(), []);
    assert!(!copy(&dir.0).exists());
    assert_eq!(s.left_in_copy(), Ok(None));
}

#[test]
fn a_store_that_is_raised_is_never_copied_again() {
    let (dir, _) = old_store();
    drop(start(&dir.0, RAISED).expect("the store opens"));
    let first = std::fs::read(copy(&dir.0)).expect("the copy reads");
    let s = start(&dir.0, RAISED + DAY).expect("the store opens again");
    s.watch(&owner("robin"), "acme", 7, "n4m8k2j6h")
        .expect("the store is written to");
    drop(s);
    drop(start(&dir.0, RAISED + 2 * DAY).expect("the store opens again"));
    assert_eq!(std::fs::read(copy(&dir.0)).expect("the copy reads"), first);
    std::fs::remove_file(copy(&dir.0)).expect("the copy goes");
    let s = start(&dir.0, RAISED + 3 * DAY).expect("the store opens again");
    assert_eq!(s.notes(), []);
    assert!(!copy(&dir.0).exists());
}

// A start that ends on the way.

/// Every file of the folder `from`, with its rights, into `to`.
fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    for one in std::fs::read_dir(from)? {
        let one = one?;
        let into = to.join(one.file_name());
        if one.file_type()?.is_dir() {
            std::fs::create_dir(&into)?;
            copy_all(&one.path(), &into)?;
        } else {
            std::fs::copy(one.path(), into)?;
        }
    }
    Ok(())
}

/// A start that ended at `stop` with nothing let go of, as a process that is
/// killed there: the store in `root` is then what its files held at that
/// step, SQLite's own beside them, whatever this start does with them after.
fn ended_at(root: &Path, stop: Stop) {
    let was = TestDir::new();
    let (from, into) = (root.to_owned(), was.0.clone());
    stop_at(root, stop, move |new| {
        if stop == Stop::HalfWritten {
            std::fs::write(new, b"SQLite format 3\0 and no more").map_err(|e| e.to_string())?;
        }
        copy_all(&from, &into).map_err(|e| e.to_string())?;
        Err("it ends here".to_owned())
    });
    let ended = start(root, RAISED).err().expect("the start ends");
    assert!(
        ended.why.contains("it ends here"),
        "{stop:?}: {}",
        ended.why
    );
    std::fs::remove_dir_all(root).expect("what the start left goes");
    std::fs::create_dir(root).expect("the folder is made again");
    copy_all(&was.0, root).expect("the store is as it was at the step");
}

#[test]
fn a_start_that_ends_at_any_step_leaves_the_store_whole_and_the_next_starts_right() {
    for stop in STOPS {
        let (dir, before) = old_store();
        ended_at(&dir.0, stop);
        assert_eq!(version(&live(&dir.0)), 1, "{stop:?}: nothing is raised");
        assert_eq!(rows_of(&live(&dir.0)), before, "{stop:?}: every row stands");
        let s = start(&dir.0, RAISED + DAY).expect("the next start opens");
        let until = RAISED + 31 * DAY;
        assert_eq!(s.notes(), [Note::Made { until }], "{stop:?}");
        drop(s);
        assert_eq!(version(&live(&dir.0)), 2, "{stop:?}");
        assert_eq!(
            rows_of(&copy(&dir.0)),
            before,
            "{stop:?}: the copy is whole"
        );
        assert_eq!(stray(&dir.0), Vec::<String>::new(), "{stop:?}");
    }
}

/// The store went back to its copy, and was written to by the Obeya from
/// before, while another copy lies there.
fn gone_back() -> (TestDir, AllRows, AllRows) {
    let (dir, first) = old_store();
    let kept = dir.0.join("kept");
    std::fs::copy(live(&dir.0), &kept).expect("the older store is kept");
    drop(start(&dir.0, RAISED).expect("the store opens"));
    for end in ["", "-wal", "-shm"] {
        removed(&with_end(&live(&dir.0), end)).expect("the raised store goes");
    }
    std::fs::rename(kept, live(&dir.0)).expect("the older store is back");
    let db = older(&dir.0).expect("the older Obeya opens it");
    db.execute_batch(
        "INSERT INTO watch (key, factory, issue, cid) VALUES ('k', 'acme', 9, 'written since');
         UPDATE commands SET text = 'since ' || text WHERE factory = 'beta';",
    )
    .expect("the older Obeya writes to it");
    let second = older_rows(&db);
    drop(db);
    assert_ne!(first, second);
    (dir, first, second)
}

#[test]
fn a_store_from_before_the_change_is_newer_than_a_copy_that_lies_there() {
    let (dir, _, second) = gone_back();
    let s = start(&dir.0, RAISED + 20 * DAY).expect("the store opens");
    let until = RAISED + 50 * DAY;
    assert_eq!(s.notes(), [Note::Made { until }], "its days begin anew");
    drop(s);
    assert_eq!(rows_of(&copy(&dir.0)), second);
    drop(start(&dir.0, until - 1).expect("the store opens again"));
    assert!(copy(&dir.0).exists());
}

#[test]
fn a_start_that_ends_at_any_step_leaves_the_old_copy_or_the_new_one() {
    for stop in STOPS {
        let (dir, first, second) = gone_back();
        ended_at(&dir.0, stop);
        let is_renamed = matches!(stop, Stop::AfterRename | Stop::BeforeRaise);
        assert!(copy(&dir.0).exists(), "{stop:?}: there is a copy");
        assert_eq!(
            rows_of(&copy(&dir.0)),
            if is_renamed { second.clone() } else { first },
            "{stop:?}: the copy is whole"
        );
        assert_eq!(version(&live(&dir.0)), 1, "{stop:?}: nothing is raised");
        assert_eq!(rows_of(&live(&dir.0)), second, "{stop:?}: every row stands");
        drop(start(&dir.0, RAISED + DAY).expect("the next start opens"));
        assert_eq!(rows_of(&copy(&dir.0)), second, "{stop:?}");
        assert_eq!(stray(&dir.0), Vec::<String>::new(), "{stop:?}");
    }
}

/// Without a copy nothing is raised and nothing starts, and what was there
/// is there.
#[test]
fn a_copy_that_cannot_be_made_starts_nothing_and_changes_nothing() {
    for stop in STOPS {
        if stop == Stop::AfterRename || stop == Stop::BeforeRaise {
            continue;
        }
        let (dir, _, second) = gone_back();
        let old = std::fs::read(copy(&dir.0)).expect("the copy reads");
        stop_at(&dir.0, stop, |new| {
            std::fs::write(new, b"SQLite format 3\0").map_err(|e| e.to_string())?;
            Err("no space left on device".to_owned())
        });
        let e = refused(&dir.0, RAISED + DAY);
        assert!(!e.newer);
        assert_eq!(
            e.to_string(),
            "no copy of the store could be made or opened: no space left on device; \
             nothing was changed and Obeya does not start",
            "{stop:?}"
        );
        assert_eq!(version(&live(&dir.0)), 1, "{stop:?}");
        assert_eq!(rows_of(&live(&dir.0)), second, "{stop:?}");
        assert_eq!(std::fs::read(copy(&dir.0)).ok(), Some(old), "{stop:?}");
        assert_eq!(stray(&dir.0), Vec::<String>::new(), "{stop:?}");
        drop(start(&dir.0, RAISED + DAY).expect("with room the next start opens"));
    }
}

/// SQLite wrote a file that is not what the store holds: it is not taken.
#[test]
fn a_copy_that_does_not_check_is_not_taken() {
    type Spoil = fn(&Path) -> Result<(), String>;
    let spoils: [Spoil; 3] = [
        |new| {
            let db = Connection::open(new).map_err(|e| e.to_string())?;
            db.execute("DELETE FROM watch WHERE key = ?1", [key_of("robin")])
                .map_err(|e| e.to_string())
                .map(drop)
        },
        |new| {
            let db = Connection::open(new).map_err(|e| e.to_string())?;
            db.pragma_update(None, "user_version", 0)
                .map_err(|e| e.to_string())
        },
        |new| spoil(new).map_err(|e| e.to_string()),
    ];
    for (n, how) in spoils.into_iter().enumerate() {
        let (dir, before) = old_store();
        stop_at(&dir.0, Stop::Written, how);
        let e = refused(&dir.0, RAISED);
        assert!(
            e.to_string()
                .starts_with("no copy of the store could be made"),
            "{n}: {e}"
        );
        assert_eq!(version(&live(&dir.0)), 1, "{n}");
        assert_eq!(rows_of(&live(&dir.0)), before, "{n}");
        assert!(!copy(&dir.0).exists(), "{n}");
        assert_eq!(stray(&dir.0), Vec::<String>::new(), "{n}");
    }
}

/// Damages an index alone, which every read of the rows passes over.
fn spoil_index(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt as _;
    let db = Connection::open(path).map_err(std::io::Error::other)?;
    let _: i64 = db
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))
        .map_err(std::io::Error::other)?;
    let page: u64 = db
        .query_row(
            "SELECT rootpage FROM sqlite_master WHERE name = 'sqlite_autoindex_people_1'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(std::io::Error::other)?
        .unsigned_abs();
    drop(db);
    let f = std::fs::File::options().read(true).write(true).open(path)?;
    let mut bytes = [0; 4096];
    f.read_exact_at(&mut bytes, (page - 1) * 4096)?;
    let key = key_of("robin");
    let at = bytes
        .windows(key.len())
        .position(|w| w == key.as_bytes())
        .expect("the index names the key");
    f.write_all_at(b"-", (page - 1) * 4096 + at as u64)
}

/// The rows all read, and SQLite's own check alone finds the damage.
#[test]
fn a_copy_with_a_damaged_index_is_not_taken() {
    let (dir, before) = old_store();
    stop_at(&dir.0, Stop::Written, |new| {
        spoil_index(new).map_err(|e| e.to_string())
    });
    refused(&dir.0, RAISED);
    assert_eq!(version(&live(&dir.0)), 1);
    assert_eq!(rows_of(&live(&dir.0)), before);
    assert!(!copy(&dir.0).exists());
}

/// A store that does not pass its check is not even copied.
#[test]
fn a_store_with_a_damaged_index_is_not_raised() {
    let (dir, _) = old_store();
    spoil_index(&live(&dir.0)).expect("the index is damaged");
    let is_begun = Arc::new(AtomicBool::new(false));
    let begun = Arc::clone(&is_begun);
    stop_at(&dir.0, Stop::HalfWritten, move |_| {
        begun.store(true, Ordering::SeqCst);
        Ok(())
    });
    refused(&dir.0, RAISED);
    assert!(!is_begun.load(Ordering::SeqCst), "no copy was begun");
    assert_eq!(version(&live(&dir.0)), 1);
    assert!(!copy(&dir.0).exists());
}

/// Damages a database past its first page.
fn spoil(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt as _;
    let f = std::fs::OpenOptions::new().write(true).open(path)?;
    let len = f.metadata()?.len();
    let mut at = 4096;
    while at < len {
        f.write_all_at(&[0xa5; 64], at)?;
        at += 4096;
    }
    Ok(())
}

#[test]
fn a_damaged_store_is_not_raised_and_its_old_copy_stays() {
    let (dir, _, _) = gone_back();
    spoil(&live(&dir.0)).expect("the store is damaged");
    let was = std::fs::read(live(&dir.0)).expect("the store reads");
    let old = std::fs::read(copy(&dir.0)).expect("the copy reads");
    refused(&dir.0, RAISED + DAY);
    assert_eq!(std::fs::read(copy(&dir.0)).ok(), Some(old));
    assert_eq!(std::fs::read(live(&dir.0)).ok(), Some(was));
}

/// What is left under the name a copy has while it is made is never taken
/// for the copy, and goes at the next start.
#[test]
fn what_is_left_of_an_unfinished_copy_goes_and_is_never_the_copy() {
    let (dir, before) = old_store();
    for end in ["", "-journal", "-wal", "-shm"] {
        std::fs::write(with_end(&new_copy(&dir.0), end), b"left").expect("it is left");
    }
    drop(start(&dir.0, RAISED).expect("the store opens"));
    assert_eq!(rows_of(&copy(&dir.0)), before);
    assert_eq!(stray(&dir.0), Vec::<String>::new());
    std::fs::rename(copy(&dir.0), new_copy(&dir.0)).expect("it has the other name");
    let s = start(&dir.0, RAISED + DAY).expect("the store opens again");
    assert_eq!(s.notes(), []);
    assert!(!copy(&dir.0).exists());
    assert_eq!(stray(&dir.0), Vec::<String>::new());
}

/// A journal that lay beside an old copy is not read into the new one.
#[test]
fn what_lies_beside_an_old_copy_is_not_read_into_the_new_one() {
    let (dir, _, second) = gone_back();
    for end in BESIDE {
        std::fs::write(with_end(&copy(&dir.0), end), b"from before").expect("it is left");
    }
    drop(start(&dir.0, RAISED + DAY).expect("the store opens"));
    assert_eq!(rows_of(&copy(&dir.0)), second);
    assert_eq!(stray(&dir.0), Vec::<String>::new());
}

/// A change of the old copy was cut, so SQLite's journal of it lies there
/// and would undo it. It undoes nothing in the new copy.
#[test]
fn a_journal_of_the_old_copy_is_not_played_into_the_new_one() {
    let (dir, first, second) = gone_back();
    let (at, journal) = (copy(&dir.0), with_end(&copy(&dir.0), "-journal"));
    let kept = [at.clone(), journal.clone()].map(|p| with_end(&p, ".kept"));
    let db = Connection::open(&at).expect("the old copy opens");
    // A cache this small is written to the file before the COMMIT.
    db.execute_batch(
        "PRAGMA journal_mode = DELETE; PRAGMA cache_size = 2; PRAGMA cache_spill = 1;
         BEGIN IMMEDIATE;
         UPDATE commands SET text = 'cut ' || text;",
    )
    .expect("the change begins");
    std::fs::copy(&at, &kept[0]).expect("the file as it lies there");
    std::fs::copy(&journal, &kept[1]).expect("its journal as it lies there");
    let bytes = std::fs::read(&kept[0]).expect("the file reads");
    assert!(bytes.windows(4).any(|w| w == b"cut "), "it is half changed");
    drop(db);
    let cut = || {
        std::fs::copy(&kept[0], &at).expect("the file is cut");
        std::fs::copy(&kept[1], &journal).expect("its journal is there");
    };
    cut();
    assert_eq!(rows_of(&at), first, "the journal undoes the change");
    cut();
    ended_at(&dir.0, Stop::BeforeRename);
    assert_eq!(rows_of(&at), first, "the old copy is whole until then");
    cut();
    drop(start(&dir.0, RAISED + DAY).expect("the store opens"));
    assert_eq!(rows_of(&at), second);
}

// The way back.

#[test]
fn an_older_obeya_refuses_the_raised_store_and_reads_the_copy_put_in_its_place() {
    let (dir, before) = old_store();
    let s = start(&dir.0, RAISED).expect("the store opens");
    s.watch(&owner("kim"), "acme", 77, "n4m8k2j6h")
        .expect("the raised store is written to");
    drop(s);
    let e = older(&dir.0).expect_err("the older Obeya refuses it");
    assert!(e.newer, "{e}");
    assert_eq!(version(&live(&dir.0)), 2, "it changed nothing");
    // Obeya stopped, what is beside the store put away, the copy moved.
    for end in ["-wal", "-shm"] {
        let beside = with_end(&live(&dir.0), end);
        if beside.exists() {
            std::fs::rename(&beside, with_end(&beside, ".away")).expect("it is put away");
        }
    }
    std::fs::rename(copy(&dir.0), live(&dir.0)).expect("the copy is moved");
    let db = older(&dir.0).expect("the older Obeya opens the copy");
    assert_eq!(older_rows(&db), before);
    db.execute("UPDATE people SET seen = 6", [])
        .expect("and writes to it");
    drop(db);
    let s = start(&dir.0, RAISED + DAY).expect("and it is raised again later");
    let until = RAISED + 31 * DAY;
    assert_eq!(s.notes(), [Note::Made { until }]);
}

// Its time.

#[test]
fn the_copy_goes_at_the_first_start_30_days_after_it_was_made() {
    let (dir, _) = old_store();
    drop(start(&dir.0, RAISED).expect("the store opens"));
    let due = RAISED + 30 * DAY;
    // The file's own time says nothing.
    let long_ago = std::fs::metadata(copy(&dir.0))
        .and_then(|m| m.modified())
        .expect("the file's time reads")
        - Duration::from_secs(400 * 86_400);
    std::fs::File::options()
        .write(true)
        .open(copy(&dir.0))
        .and_then(|f| f.set_modified(long_ago))
        .expect("the file's time is set");
    drop(start(&dir.0, due - 1).expect("the store opens a moment before"));
    assert!(copy(&dir.0).exists());
    for end in BESIDE {
        std::fs::write(with_end(&copy(&dir.0), end), b"").expect("it stands beside");
    }
    let s = start(&dir.0, due).expect("the store opens at its time");
    assert_eq!(s.notes(), [Note::Removed]);
    assert_eq!(s.left_in_copy(), Ok(None));
    drop(s);
    assert!(!copy(&dir.0).exists());
    assert_eq!(stray(&dir.0), Vec::<String>::new());
    let s = start(&dir.0, due + DAY).expect("the store opens again");
    assert_eq!(s.notes(), []);
    assert!(!copy(&dir.0).exists());
}

// What was cleared.

/// robin's chat about the watched ticket is made in the raised store.
fn raised_with_a_chat() -> (TestDir, SqliteStore) {
    let (dir, _) = old_store();
    let s = start(&dir.0, RAISED).expect("the store opens");
    s.make_chat(
        &owner("robin"),
        "acme",
        CID,
        ChatKind::Wizard,
        None,
        None,
        RAISED,
    )
    .expect("a chat can be made")
    .expect("the chat is made");
    assert!(
        holding(&dir.0, CID).contains(&copy(&dir.0).display().to_string()),
        "the copy holds the watch row"
    );
    assert!(
        holding(&dir.0, TEXT).contains(&copy(&dir.0).display().to_string()),
        "the copy holds the command"
    );
    (dir, s)
}

#[test]
fn what_a_person_clears_is_in_no_byte_of_the_store_or_the_copy() {
    type Clear = fn(&SqliteStore) -> Option<StoreFail>;
    let ways: [(&str, Clear); 3] = [
        ("a chat removed", |s| {
            let r = s.remove_chat(&owner("robin"), "acme", CID);
            let r = r.expect("the chat goes");
            assert!(r.done);
            r.after
        }),
        ("a history cleared", |s| {
            s.clear(&owner("robin"), None).expect("it clears").after
        }),
        ("a factory cleared", |s| {
            let r = s.clear(&owner("robin"), Some(&["acme"]));
            r.expect("it clears").after
        }),
    ];
    for (what, clear) in ways {
        let (dir, s) = raised_with_a_chat();
        assert_eq!(clear(&s), None, "{what}");
        assert_eq!(holding(&dir.0, CID), Vec::<String>::new(), "{what}");
        assert_eq!(s.left_in_copy(), Ok(None), "{what}");
        // Another person's rows stay in the copy.
        let kept = copy(&dir.0).display().to_string();
        assert!(holding(&dir.0, OTHER_CID).contains(&kept), "{what}");
        assert!(holding(&dir.0, OTHER_TEXT).contains(&kept), "{what}");
        assert_eq!(
            std::fs::metadata(copy(&dir.0)).expect("the copy").mode() & 0o7777,
            0o600,
            "{what}"
        );
        assert_eq!(stray(&dir.0), Vec::<String>::new(), "{what}");
    }
}

/// So much goes that whole pages of the copy are free: none stays.
#[test]
fn a_long_history_leaves_no_free_page_in_the_copy() {
    let (dir, _) = old_store();
    older(&dir.0)
        .expect("the older store opens")
        .execute(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
             INSERT INTO watch (key, factory, issue, cid) SELECT ?1, 'acme', 1000 + i, ?2 FROM n",
            [key_of("robin"), CID.to_owned()],
        )
        .expect("the watch rows are kept");
    let s = start(&dir.0, RAISED).expect("the store opens");
    let r = s.clear(&owner("robin"), None).expect("it clears");
    assert_eq!(r.after, None);
    assert_eq!(s.left_in_copy(), Ok(None));
    assert_eq!(holding(&dir.0, CID), Vec::<String>::new());
    let db = Connection::open(copy(&dir.0)).expect("the copy opens");
    assert!(!has_free_pages(&db).expect("it reads"));
}

#[test]
fn a_command_no_longer_shared_or_shared_with_another_text_is_in_no_byte() {
    for text in [None, Some("Another text.")] {
        let (dir, s) = raised_with_a_chat();
        s.share_command("acme", "check", &owner("robin"), text, RAISED)
            .expect("it is kept");
        assert_eq!(holding(&dir.0, TEXT), Vec::<String>::new(), "{text:?}");
        assert_eq!(s.left_in_copy(), Ok(None), "{text:?}");
        let kept = copy(&dir.0).display().to_string();
        assert!(holding(&dir.0, OTHER_TEXT).contains(&kept), "{text:?}");
    }
}

/// While the copy cannot be reached, no answer says that all is cleared,
/// and the next start finishes it.
#[test]
fn a_copy_that_was_not_reached_is_said_and_the_next_start_finishes() {
    let (dir, s) = raised_with_a_chat();
    let until = RAISED + 30 * DAY;
    let rights = |mode| {
        std::fs::set_permissions(copy(&dir.0), std::fs::Permissions::from_mode(mode))
            .expect("the rights are set");
    };
    rights(0o400);
    let r = s.remove_chat(&owner("robin"), "acme", CID);
    let r = r.expect("the chat goes");
    assert!(r.done);
    assert!(r.after.is_some(), "the step after it is said");
    assert_eq!(s.left_in_copy(), Ok(Some(until)));
    let unshared = s.share_command("acme", "check", &owner("robin"), None, RAISED);
    assert!(unshared.is_err(), "the text is still in the copy");
    assert!(!holding(&dir.0, TEXT).is_empty());
    rights(0o000);
    assert_eq!(s.left_in_copy(), Ok(Some(until)), "it may still hold it");
    rights(0o600);
    // Made again, the call finishes what it had left.
    s.share_command("acme", "check", &owner("robin"), None, RAISED)
        .expect("it is no longer shared");
    assert_eq!(holding(&dir.0, TEXT), Vec::<String>::new());
    assert_eq!(holding(&dir.0, CID), Vec::<String>::new());
    assert_eq!(s.left_in_copy(), Ok(None));
    // A start finishes too.
    rights(0o400);
    let other = s.share_command("acme", "check", &owner("kim"), None, RAISED);
    assert!(other.is_err());
    drop(s);
    let s = start(&dir.0, RAISED + DAY).expect("the store opens");
    assert_eq!(s.notes().len(), 1, "it says that the copy was not reached");
    assert!(matches!(s.notes()[0], Note::Left(_)));
    drop(s);
    rights(0o600);
    let s = start(&dir.0, RAISED + DAY).expect("the store opens");
    assert_eq!(s.notes(), []);
    assert_eq!(s.left_in_copy(), Ok(None));
    assert_eq!(holding(&dir.0, OTHER_TEXT), Vec::<String>::new());
}

/// A reader that keeps the store's log from being emptied keeps what is no
/// longer shared readable there, so that is not said to be done.
#[test]
fn a_text_that_stays_in_the_log_is_not_said_to_be_gone() {
    let (dir, s) = raised_with_a_chat();
    lock(&s.shared)
        .busy_timeout(Duration::ZERO)
        .expect("the store does not wait");
    s.share_command("acme", "later", &owner("robin"), Some("Numbats nap."), 6)
        .expect("it is shared");
    let reader = Connection::open(live(&dir.0)).expect("a reader opens");
    reader
        .execute_batch("BEGIN; SELECT COUNT(*) FROM commands;")
        .expect("it reads");
    let unshared = s.share_command("acme", "later", &owner("robin"), None, 7);
    assert_eq!(unshared, Err(StoreFail::Busy));
    drop(reader);
    s.share_command("acme", "later", &owner("robin"), None, 7)
        .expect("it is no longer shared");
    assert_eq!(holding(&dir.0, "Numbats nap."), Vec::<String>::new());
}

// ------------------------------------------- the machine's clock, a way back

/// The machine's clock alone says that the copy is too old, so a start that
/// removes it says when it was made and what the clock shows.
#[test]
fn a_start_that_removes_the_copy_says_both_times() {
    let (dir, _) = old_store();
    let s = start(&dir.0, RAISED).expect("the store opens");
    assert_eq!(s.copy_went(), None);
    drop(s);
    let ahead = RAISED + 4_000 * DAY;
    let s = start(&dir.0, ahead).expect("the store opens");
    let went = Went {
        made: RAISED,
        now: ahead,
    };
    assert_eq!(s.copy_went(), Some(went));
    drop(s);
    let s = start(&dir.0, ahead).expect("the store opens again");
    assert_eq!(s.copy_went(), None);
}

/// The names in the state folder, with the bytes of the files.
fn folder(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<_> = std::fs::read_dir(root)
        .expect("the folder reads")
        .map(|f| f.expect("a name").path())
        .map(|p| {
            let bytes = std::fs::read(&p).unwrap_or_default();
            (p.display().to_string(), bytes)
        })
        .collect();
    all.sort();
    all
}

/// Halfway back to an earlier Obeya the shared file is away and its copy is
/// not in its place yet. A start then would make a new one, and empty the
/// copy by it.
#[test]
fn a_start_with_the_copy_and_no_store_changes_nothing_and_says_what_to_do() {
    for is_empty in [false, true] {
        let (dir, before) = old_store();
        drop(start(&dir.0, RAISED).expect("the store opens"));
        std::fs::remove_file(live(&dir.0)).expect("the store is moved away");
        std::fs::remove_dir_all(dir.0.join("people")).expect("the files too");
        if is_empty {
            std::fs::write(live(&dir.0), b"").expect("an empty file is there");
        }
        let had = folder(&dir.0);
        for _ in 0..2 {
            let e = refused(&dir.0, RAISED + DAY);
            for file in [live(&dir.0), copy(&dir.0)] {
                assert!(e.why.contains(&file.display().to_string()), "{}", e.why);
            }
            assert_eq!(folder(&dir.0), had, "{is_empty}");
        }
        assert_eq!(rows_of(&copy(&dir.0)), before);
    }
}

/// A chat id that an earlier Obeya kept beside a shared command is not kept
/// in the copy.
#[test]
fn the_chat_of_an_old_shared_command_is_not_in_the_copy() {
    const OLD_CID: &str = "h2j4k6m8n";
    let (dir, _) = old_store();
    let n = older(&dir.0)
        .expect("the older store opens")
        .execute(
            "UPDATE commands SET cid = ?1 WHERE name = 'check'",
            [OLD_CID],
        )
        .expect("the chat is kept");
    assert_eq!(n, 2);
    drop(start(&dir.0, RAISED).expect("the store opens"));
    assert_eq!(holding(&dir.0, OLD_CID), Vec::<String>::new());
}

/// A history's clearing that did not reach the copy says so, as a chat's
/// removal does.
#[test]
fn a_clearing_that_did_not_reach_the_copy_says_so() {
    let (dir, s) = raised_with_a_chat();
    std::fs::set_permissions(copy(&dir.0), std::fs::Permissions::from_mode(0o400))
        .expect("the rights are set");
    for factories in [Some(&["acme"][..]), None] {
        let r = s.clear(&owner("robin"), factories).expect("it clears");
        assert!(r.after.is_some(), "{factories:?}");
    }
    assert_eq!(s.left_in_copy(), Ok(Some(RAISED + 30 * DAY)));
}

/// Each note as the log says it, with the days it is about and no name of
/// anybody.
#[test]
fn the_notes_are_said_in_words() {
    let (dir, _) = old_store();
    let s = start(&dir.0, RAISED).expect("the store opens");
    let day_of = |ms| obeya_core::bridge::rfc3339(ms)[..10].to_owned();
    let until = day_of(RAISED + 30 * DAY);
    let kept =
        format!("the store as it was before this start is kept as obeya.db.before-2 until {until}");
    assert_eq!(s.said(), [kept]);
    drop(s);
    let now = RAISED + 40 * DAY;
    let s = start(&dir.0, now).expect("the store opens");
    let went = format!(
        "the copy obeya.db.before-2, made on {}, is removed: this machine's clock shows {}",
        day_of(RAISED),
        day_of(now)
    );
    assert_eq!(s.said(), [went]);
    let left = Note::Left(StoreFail::Unwritable).to_string();
    assert!(left.contains("obeya.db.before-2") && left.contains("cannot be written"));
    assert!(Note::Held(2).to_string().starts_with("2 of the files"));
}

/// The store answers for one person's rows itself, asked as its port is.
#[test]
fn what_is_left_in_the_copy_is_said_to_its_own_person() {
    let (dir, s) = raised_with_a_chat();
    let s: std::sync::Arc<dyn obeya_port::store::Store> = std::sync::Arc::new(s);
    let rights = |mode| {
        std::fs::set_permissions(copy(&dir.0), std::fs::Permissions::from_mode(mode))
            .expect("the rights are set");
    };
    let left = |login: &str| s.left_in_copy_of(&owner(login));
    assert_eq!(left("robin"), Ok(None));
    rights(0o400);
    let r = s.remove_chat(&owner("robin"), "acme", CID);
    assert!(r.expect("the chat goes").after.is_some());
    let until = Some(RAISED + 30 * DAY);
    let theirs = Ok(Some(Kept { until }));
    assert_eq!(left("robin"), theirs);
    assert_eq!(left("kim"), Ok(None));
    assert_eq!(s.left_in_copy(), Ok(until), "the whole copy still has it");
    rights(0o000);
    assert_eq!(left("kim"), theirs, "it may hold theirs");
    rights(0o600);
    // It is taken out by whoever asks.
    assert_eq!(left("kim"), Ok(None));
    assert_eq!(holding(&dir.0, CID), Vec::<String>::new());
    assert_eq!(left("robin"), Ok(None));
}

/// Every press on what is not there: a chat, a command, a history with
/// nothing in it, and the asking what is left. Who hears of the copy.
fn presses(s: &SqliteStore, login: &str) -> bool {
    use obeya_port::store::Shared as _;
    let who = owner(login);
    let gone = s
        .remove_chat(&who, "acme", "aaaaaaaaa")
        .expect("it is asked");
    assert!(!gone.done && gone.after.is_none());
    let unshared = s.share_command("acme", "nothing", &who, None, RAISED);
    let cleared = s.clear(&who, None).expect("it clears").after;
    let left = s.left_in_copy_of(&who).expect("it is said").is_some();
    assert_eq!((unshared.is_err(), cleared.is_some()), (left, left));
    left
}

/// Everybody waits while the copy is gone through, so a press on what is not
/// there never does it where nothing can be left, and once a minute at the
/// most where something is: in each state of the copy.
#[test]
fn presses_on_nothing_go_through_the_copy_once_a_minute_at_the_most() {
    let (dir, s) = raised_with_a_chat();
    drop(s);
    let now = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(RAISED));
    let clock = std::sync::Arc::clone(&now);
    let s = SqliteStore::open(&dir.0, move || clock.load(Ordering::SeqCst));
    let s = s.expect("the store opens");
    let looks = || s.copy.looks.swap(0, Ordering::SeqCst);
    let rights = |mode| {
        std::fs::set_permissions(copy(&dir.0), std::fs::Permissions::from_mode(mode))
            .expect("the rights are set");
    };
    // What each of the two hears by ten presses, and how often the copy was
    // gone through for them.
    let ten = || {
        let heard = ["robin", "kim"].map(|who| {
            let all: BTreeSet<bool> = (0..5).map(|_| presses(&s, who)).collect();
            assert_eq!(all.len(), 1, "one answer for all of {who}'s");
            all.contains(&true)
        });
        (heard, looks())
    };
    let clear = |who: &str| {
        s.share_command("acme", "check", &owner(who), None, RAISED)
            .is_ok()
    };
    // A person's first clearing takes their watch rows, so it goes first.
    for who in ["robin", "kim"] {
        s.clear(&owner(who), None).expect("it clears");
    }
    assert_eq!(looks(), 3, "the start and the two clearings");
    assert_eq!(ten(), ([false, false], 0), "a good copy");
    // Readable, not writable: robin's text is left in it.
    rights(0o400);
    assert!(!clear("robin"));
    assert_eq!(looks(), 1);
    assert_eq!(ten(), ([true, false], 0));
    now.fetch_add(59_999, Ordering::SeqCst);
    assert_eq!(ten(), ([true, false], 0));
    now.fetch_add(1, Ordering::SeqCst);
    assert_eq!(ten(), ([true, false], 1), "a minute later");
    // Not readable: it may hold anything of anybody's.
    rights(0o000);
    assert_eq!(ten(), ([true, true], 1), "somebody changed it");
    now.fetch_add(60_000, Ordering::SeqCst);
    assert_eq!(ten(), ([true, true], 1));
    // A clock that goes back.
    now.fetch_sub(90_000, Ordering::SeqCst);
    assert_eq!(ten(), ([true, true], 1));
    // Good again: the next press sees it, and takes out what was left.
    rights(0o600);
    assert_eq!(ten(), ([false, false], 1));
    assert_eq!(holding(&dir.0, TEXT), Vec::<String>::new());
    // Gone, by a hand.
    std::fs::remove_file(copy(&dir.0)).expect("it goes");
    assert_eq!(ten(), ([false, false], 0));
}

/// The start that makes the copy and then fails at a person's file is the
/// only one that knows it was made, so it says until when it is kept.
#[test]
fn a_start_that_fails_after_the_copy_says_until_when_it_is_kept() {
    let (dir, _) = old_store();
    let broken = dir
        .0
        .join("people")
        .join(key_of("robin"))
        .with_extension("db");
    std::fs::create_dir_all(dir.0.join("people")).expect("the folder is there");
    std::fs::write(&broken, "not a database, and long enough to be read as one")
        .expect("it is written");
    let e = refused(&dir.0, RAISED);
    let until = day(RAISED + KEPT_MS);
    assert!(
        e.why
            .contains(&format!("kept as obeya.db.before-2 until {until}")),
        "{}",
        e.why
    );
    let again = refused(&dir.0, RAISED);
    assert!(!again.why.contains("is kept"), "{}", again.why);
}

/// A store whose copy holds robin's text, which they share no longer and
/// which could not be taken out: the look for it is due as soon as the copy
/// has its rights back.
fn with_a_look_due() -> (TestDir, Arc<SqliteStore>) {
    let (dir, s) = raised_with_a_chat();
    rights(&dir.0, 0o400);
    let ended = s.share_command("acme", "check", &owner("robin"), None, RAISED);
    assert!(ended.is_err());
    s.copy.looks.store(0, Ordering::SeqCst);
    rights(&dir.0, 0o600);
    (dir, Arc::new(s))
}

fn rights(root: &Path, mode: u32) {
    std::fs::set_permissions(copy(root), std::fs::Permissions::from_mode(mode))
        .expect("the rights are set");
}

fn left(s: &SqliteStore, login: &str) -> bool {
    use obeya_port::store::Shared as _;
    let left = s.left_in_copy_of(&owner(login));
    left.expect("it is said").is_some()
}

/// While somebody looks through the copy the shared file is free, and whoever
/// asks meanwhile hears what is known, at once.
#[test]
fn a_look_through_the_copy_keeps_nobody_waiting() {
    let (_dir, s) = with_a_look_due();
    let (of, reached) = (Arc::clone(&s), std::sync::mpsc::channel());
    s.copy.compared.set(move || {
        let is_free = of.shared.try_lock().is_ok();
        let heard = is_free.then(|| (left(&of, "robin"), left(&of, "kim")));
        reached.0.send(heard).expect("it is heard");
    });
    assert!(!left(&s, "robin"), "who looks hears what was found");
    assert_eq!(reached.1.try_recv(), Ok(Some((true, false))));
    assert_eq!(s.copy.looks.load(Ordering::SeqCst), 1);
}

/// Who finds a look due waits for it no longer than its bound, and hears what
/// was known before. The look goes on and is the only one.
#[test]
fn a_look_that_takes_long_is_not_waited_for_without_end() {
    let (dir, s) = with_a_look_due();
    *s.copy.waits.lock().unwrap() = Some(Duration::from_millis(50));
    let (go, waits) = std::sync::mpsc::channel::<()>();
    s.copy.compared.set(move || {
        let _ = waits.recv_timeout(Duration::from_secs(30));
    });
    assert!(left(&s, "robin") && !left(&s, "kim"));
    // Another minute does not begin a second one.
    s.copy.last().at -= 2 * AGAIN_MS;
    assert!(left(&s, "robin"));
    assert_eq!(s.copy.looks.load(Ordering::SeqCst), 1);
    go.send(()).expect("it goes on");
    for _ in 0..3_000 {
        if !s.copy.is_looked.load(Ordering::SeqCst) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!left(&s, "robin"));
    assert_eq!(s.copy.looks.load(Ordering::SeqCst), 1);
    assert_eq!(holding(&dir.0, TEXT), Vec::<String>::new());
}

/// A look that dies on the way leaves what was known, and its place to the
/// next one, a minute later.
#[test]
fn a_look_that_dies_gives_its_place_back() {
    let (dir, s) = with_a_look_due();
    s.copy.compared.set(|| panic!("it dies"));
    assert!(left(&s, "robin"), "nothing says that it is gone");
    assert!(!s.copy.is_looked.load(Ordering::SeqCst));
    assert!(left(&s, "robin"));
    assert_eq!(s.copy.looks.load(Ordering::SeqCst), 1, "not at once again");
    s.copy.last().at -= AGAIN_MS;
    assert!(!left(&s, "robin"));
    assert_eq!(holding(&dir.0, TEXT), Vec::<String>::new());
}

/// A look that began before a removal does not say that nothing is left of
/// it, also where the one that follows cannot take it out.
#[test]
fn a_look_does_not_write_over_what_a_later_removal_left() {
    let (dir, s) = with_a_look_due();
    let (of, root) = (Arc::clone(&s), dir.0.clone());
    s.copy.compared.set(move || {
        assert!(of.shared.try_lock().is_ok(), "or the next step never ends");
        // kim's row was compared, and was there. Now it goes, and nobody who
        // opens the copy from here on can write it.
        rights(&root, 0o400);
        *of.copy.waits.lock().unwrap() = Some(Duration::from_millis(50));
        let ended = of.share_command("acme", "check", &owner("kim"), None, RAISED);
        assert!(ended.is_err());
        *of.copy.waits.lock().unwrap() = None;
    });
    left(&s, "robin");
    assert_eq!(s.copy.looks.load(Ordering::SeqCst), 2);
    assert!(!holding(&dir.0, OTHER_TEXT).is_empty());
    assert!(left(&s, "kim"), "it is known to be there");
    rights(&dir.0, 0o600);
    assert!(!left(&s, "kim"), "the next look takes it out");
    for text in [TEXT, OTHER_TEXT] {
        assert_eq!(holding(&dir.0, text), Vec::<String>::new());
    }
}

/// The next look stops where it has compared a piece, says so, and goes on
/// when it is told to.
fn held(s: &SqliteStore) -> (std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
    let (came, is_there) = std::sync::mpsc::channel();
    let (go, goes) = std::sync::mpsc::channel();
    s.copy.compared.set(move || {
        let _ = came.send(());
        let _ = goes.recv_timeout(Duration::from_secs(30));
    });
    (is_there, go)
}

fn comes(is_so: impl Fn() -> bool) {
    for _ in 0..3_000 {
        if is_so() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("it does not come");
}

/// While somebody's removal goes through the copy, somebody else signs in
/// and somebody else removes. That one hears within the bound that the copy
/// may have it, and one more look takes it out with nobody waiting.
#[test]
fn a_removal_keeps_nobody_else_waiting() {
    let (dir, s) = raised_with_a_chat();
    let s = Arc::new(s);
    let waits = |time| *s.copy.waits.lock().unwrap() = Some(Duration::from_millis(time));
    let ends = |login: &str| s.share_command("acme", "check", &owner(login), None, RAISED);
    s.copy.looks.store(0, Ordering::SeqCst);
    let (is_there, go) = held(&s);
    waits(30_000);
    std::thread::scope(|all| {
        let robin = all.spawn(|| ends("robin"));
        let at_it = is_there.recv_timeout(Duration::from_secs(10));
        at_it.expect("the removal is at the copy, and holds nothing");
        waits(50);
        assert!(s.shared.try_lock().is_ok(), "or the next step never ends");
        let account = Account::read("code.example", "7").expect("an account");
        s.sign_in("person-7", &account).expect("they sign in");
        assert!(ends("kim").is_err(), "the copy has it still");
        assert!(left(&s, "kim"));
        assert!(!robin.is_finished(), "who removes waits");
        // Until the one more look is through, kim's is not said to be gone.
        let (of, (say, said)) = (Arc::clone(&s), std::sync::mpsc::channel());
        s.copy.compared.set(move || {
            // The second piece of the first look. The next is of the other.
            let other = Arc::clone(&of);
            of.copy.compared.set(move || {
                let _ = say.send(other.copy.last().left.is_of(&key_of("kim")));
            });
        });
        go.send(()).expect("it goes on");
        assert_eq!(said.recv_timeout(Duration::from_secs(10)), Ok(true));
        assert_eq!(robin.join().expect("it ends"), Ok(()));
    });
    comes(|| !s.copy.is_looked.load(Ordering::SeqCst));
    assert!(!left(&s, "kim"));
    assert_eq!(s.copy.looks.load(Ordering::SeqCst), 2);
    for text in [TEXT, OTHER_TEXT] {
        assert_eq!(holding(&dir.0, text), Vec::<String>::new());
    }
}

/// Ten removals during a look wait for one more, and hear that all is gone.
#[test]
fn ten_removals_at_once_are_one_more_look() {
    let (dir, s) = raised_with_a_chat();
    *s.copy.waits.lock().unwrap() = Some(Duration::from_secs(30));
    let ten: Vec<Owner> = (0..10).map(|n| owner(&format!("person-{n}"))).collect();
    for db in [
        &*lock(&s.shared),
        &Connection::open(copy(&dir.0)).expect("the copy opens"),
    ] {
        for (n, who) in ten.iter().enumerate() {
            db.execute(
                "INSERT INTO watch (key, factory, issue, cid) VALUES (?1, 'beta', ?2, ?3)",
                params![who.key(), i64::try_from(n).unwrap(), OTHER_CID],
            )
            .expect("a row is kept");
        }
    }
    s.copy.looks.store(0, Ordering::SeqCst);
    let (is_there, go) = held(&s);
    std::thread::scope(|all| {
        let robin = all.spawn(|| s.remove_chat(&owner("robin"), "acme", CID));
        let at_it = is_there.recv_timeout(Duration::from_secs(10));
        at_it.expect("the removal is at the copy, and holds nothing");
        let s = &s;
        let ten = ten.iter().map(|who| all.spawn(|| s.clear(who, None)));
        let ten: Vec<_> = ten.collect();
        comes(|| s.copy.last().since.len() == 10);
        let at = Instant::now();
        go.send(()).expect("it goes on");
        assert_eq!(robin.join().unwrap().expect("it goes").after, None);
        for one in ten {
            assert_eq!(one.join().unwrap().expect("it clears").after, None);
        }
        let took = at.elapsed();
        assert!(
            took < Duration::from_secs(15),
            "told when it ends: {took:?}"
        );
    });
    assert_eq!(s.copy.looks.load(Ordering::SeqCst), 2);
    assert_eq!(s.left_in_copy(), Ok(None));
}

/// A removal whose look stops on the way is not said to be whole, and the
/// next start takes out what is left.
#[test]
fn a_look_of_a_removal_that_stops_is_finished_by_the_next_start() {
    let (dir, s) = raised_with_a_chat();
    s.copy.compared.set(|| panic!("it stops"));
    let gone = s.remove_chat(&owner("robin"), "acme", CID);
    assert!(gone.expect("the chat goes").after.is_some());
    assert!(!holding(&dir.0, CID).is_empty());
    drop(s);
    drop(start(&dir.0, RAISED).expect("the store opens"));
    assert_eq!(holding(&dir.0, CID), Vec::<String>::new());
}

/// Between a removal from the shared file and the one from the copy it is
/// known that the copy has it: nobody hears that it is nowhere.
#[test]
fn what_has_just_gone_is_known_to_be_in_the_copy() {
    let (_dir, s) = raised_with_a_chat();
    let s = Arc::new(s);
    type Removes = fn(&SqliteStore);
    let removes: [(&str, Removes); 4] = [
        ("robin", |s| {
            let gone = s.remove_chat(&owner("robin"), "acme", CID);
            assert!(gone.expect("the chat goes").done);
        }),
        ("robin", |s| {
            let other = s.share_command("acme", "check", &owner("robin"), Some("Else."), 6);
            other.expect("it is another text");
        }),
        ("kim", |s| {
            let ended = s.share_command("acme", "check", &owner("kim"), None, 6);
            ended.expect("it is shared no longer");
        }),
        ("kim", |s| {
            let cleared = s.clear(&owner("kim"), None).expect("it clears");
            assert!(cleared.after.is_none());
        }),
    ];
    for (n, (whose, remove)) in removes.into_iter().enumerate() {
        assert_eq!(s.copy.last().left, Left::Nothing, "{n}");
        let (of, known) = (Arc::clone(&s), std::sync::mpsc::channel());
        s.copy.compared.set(move || {
            let theirs = Left::Of(BTreeSet::from([key_of(whose)]));
            let is_known = of.copy.last().left == theirs;
            known.0.send(is_known).expect("it is heard");
        });
        remove(&s);
        assert_eq!(known.1.try_recv(), Ok(true), "{n}");
    }
}

/// More rows than one piece: a look finds each that is gone, whoever's it is,
/// and leaves each that is not.
#[test]
fn a_look_goes_through_the_whole_copy() {
    let (dir, s) = raised_with_a_chat();
    let n = PIECE * 2 + 7;
    let fill = |db: &Connection| {
        for issue in 0..n {
            db.execute(
                "INSERT INTO watch (key, factory, issue, cid) VALUES (?1, 'beta', ?2, ?3)",
                params![key_of("kim"), issue, OTHER_CID],
            )
            .expect("a row is kept");
        }
    };
    fill(&lock(&s.shared));
    fill(&Connection::open(copy(&dir.0)).expect("the copy opens"));
    let goes = |sql: &str| {
        lock(&s.shared).execute(sql, []).expect("they go");
        s.copy.has_more_of("somebody");
        s.copy.last().was = None;
    };
    // Nobody is told whose it was.
    goes("DELETE FROM watch WHERE factory = 'beta' AND issue % 3 = 0");
    assert!(!left(&s, "kim"));
    let rows = |db: &Connection| -> Vec<i64> {
        db.prepare("SELECT issue FROM watch WHERE factory = 'beta' ORDER BY issue")
            .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
            .expect("they read")
    };
    let in_copy = rows(&Connection::open(copy(&dir.0)).expect("the copy opens"));
    assert_eq!(in_copy, rows(&lock(&s.shared)));
    assert!(in_copy.len() > 200);
    // Read and not written: whose is left is known from its last piece too.
    rights(&dir.0, 0o400);
    goes("DELETE FROM watch WHERE issue = (SELECT max(issue) FROM watch WHERE factory = 'beta')");
    assert!(left(&s, "kim") && !left(&s, "robin"));
}

/// A text that was shared and is another one now goes by a look too, and
/// what goes leaves no free pages in the copy.
#[test]
fn a_look_takes_out_a_text_that_is_another_one_now() {
    let (dir, s) = raised_with_a_chat();
    rights(&dir.0, 0o400);
    let other = s.share_command("acme", "check", &owner("robin"), Some("Else."), RAISED);
    assert!(other.is_err(), "the earlier text is in the copy");
    rights(&dir.0, 0o600);
    // Enough goes with it that a page is free.
    let db = Connection::open(copy(&dir.0)).expect("the copy opens");
    for issue in 0..500 {
        db.execute(
            "INSERT INTO watch (key, factory, issue, cid) VALUES ('gone', 'beta', ?1, ?2)",
            params![issue, OTHER_CID],
        )
        .expect("a row is kept");
    }
    assert!(!left(&s, "robin"));
    assert_eq!(holding(&dir.0, TEXT), Vec::<String>::new());
    assert_eq!(has_free_pages(&db), Ok(false));
}

/// A command that is shared already, shared again with the same text, takes
/// nothing out of the shared file: the copy is not gone through for it.
#[test]
fn the_same_text_shared_again_does_not_go_through_the_copy() {
    let (_dir, s) = raised_with_a_chat();
    let shares = |text: &str| {
        let shared = s.share_command("acme", "check", &owner("robin"), Some(text), RAISED);
        shared.expect("it is shared");
        s.copy.looks.load(Ordering::SeqCst)
    };
    let before = s.copy.looks.load(Ordering::SeqCst);
    assert_eq!(shares(TEXT), before);
    assert_eq!(s.copy.last().left, Left::Nothing);
    assert_eq!(
        shares("Else."),
        before + 1,
        "the text before goes out of it"
    );
    assert_eq!(shares("Else."), before + 1);
}

// ------------------------------------------- its day, in a running program

/// A raised store with robin's chat, and the clock it runs by.
fn running() -> (TestDir, Arc<SqliteStore>, Arc<AtomicI64>) {
    let (dir, s) = raised_with_a_chat();
    drop(s);
    let now = Arc::new(AtomicI64::new(RAISED));
    let clock = Arc::clone(&now);
    let s = SqliteStore::open(&dir.0, move || clock.load(Ordering::SeqCst));
    (dir, Arc::new(s.expect("the store opens")), now)
}

/// What the log hears when a copy made at `RAISED` goes at `now`.
fn went(now: i64) -> String {
    Went { made: RAISED, now }.to_string()
}

fn notes_the_copy(s: &SqliteStore) -> bool {
    let at = s.copy.at(&lock(&s.shared)).expect("it reads");
    at.is_some()
}

#[test]
fn the_copy_goes_on_its_day_while_the_program_runs() {
    let (dir, s, now) = running();
    let due = RAISED + 30 * DAY;
    now.store(due - 1, Ordering::SeqCst);
    s.days_pass();
    assert!(copy(&dir.0).exists() && notes_the_copy(&s));
    assert_eq!(s.to_log(), Vec::<String>::new());
    now.store(due, Ordering::SeqCst);
    for end in BESIDE {
        std::fs::write(with_end(&copy(&dir.0), end), b"").expect("it stands beside");
    }
    s.days_pass();
    assert!(!copy(&dir.0).exists());
    assert_eq!(stray(&dir.0), Vec::<String>::new());
    assert!(!notes_the_copy(&s));
    assert_eq!(s.to_log(), [went(due)], "both days, as a start says them");
    // Nothing is left to do or to say.
    now.fetch_add(DAY, Ordering::SeqCst);
    s.days_pass();
    assert_eq!(s.to_log(), Vec::<String>::new());
    let removed = s.remove_chat(&owner("robin"), "acme", CID);
    assert_eq!(removed.expect("the chat goes").after, None);
    assert_eq!(s.left_in_copy_of(&owner("robin")), Ok(None));
    drop(s);
    let s = start(&dir.0, due + 2 * DAY).expect("the store opens again");
    assert_eq!(s.notes(), []);
}

/// Who asks for what a copy still has on that day has it removed, and hears
/// of no copy.
#[test]
fn a_press_on_its_day_removes_the_copy() {
    let (dir, s, now) = running();
    rights(&dir.0, 0o400);
    let ended = s.share_command("acme", "check", &owner("robin"), None, RAISED);
    assert!(ended.is_err());
    let until = Some(RAISED + 30 * DAY);
    let kept = s.left_in_copy_of(&owner("robin"));
    assert_eq!(kept, Ok(Some(Kept { until })));
    now.fetch_add(30 * DAY, Ordering::SeqCst);
    assert_eq!(s.left_in_copy_of(&owner("robin")), Ok(None));
    assert!(!copy(&dir.0).exists());
    assert_eq!(s.to_log(), [went(RAISED + 30 * DAY)]);
}

/// A file goes by the rights of its folder: without them the removal fails.
/// Then the copy is there, whoever has something in it hears so and of no
/// day, the log says it once, and it goes once it can.
#[test]
fn a_copy_that_cannot_go_is_said_without_a_day_and_once_in_the_log() {
    let (dir, s, now) = running();
    rights(&dir.0, 0o400);
    let ended = s.share_command("acme", "check", &owner("robin"), None, RAISED);
    assert!(ended.is_err());
    let folder = |mode| {
        std::fs::set_permissions(&dir.0, std::fs::Permissions::from_mode(mode))
            .expect("the rights are set");
    };
    folder(0o500);
    now.fetch_add(30 * DAY, Ordering::SeqCst);
    let mut lines = Vec::new();
    for _ in 0..5 {
        s.days_pass();
        for _ in 0..3 {
            let robin = s.left_in_copy_of(&owner("robin"));
            assert_eq!(robin, Ok(Some(Kept { until: None })));
            assert_eq!(s.left_in_copy_of(&owner("kim")), Ok(None));
        }
        lines.extend(s.to_log());
        now.fetch_add(DAY, Ordering::SeqCst);
    }
    let refused = std::fs::remove_file(copy(&dir.0)).expect_err("nobody can remove it");
    assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(holding(&dir.0, TEXT).contains(&copy(&dir.0).display().to_string()));
    assert_eq!(lines, [Note::Left(StoreFail::Unwritable).to_string()]);
    folder(0o700);
    s.days_pass();
    assert!(!copy(&dir.0).exists());
    assert_eq!(s.to_log(), [went(now.load(Ordering::SeqCst))]);
    assert_eq!(s.left_in_copy_of(&owner("robin")), Ok(None));
}

/// The removal comes after the look that is under way, not under it.
#[test]
fn a_look_under_way_keeps_its_copy() {
    let (dir, s, now) = running();
    rights(&dir.0, 0o400);
    let ended = s.share_command("acme", "check", &owner("robin"), None, RAISED);
    assert!(ended.is_err());
    rights(&dir.0, 0o600);
    let (of, clock, root) = (Arc::clone(&s), Arc::clone(&now), dir.0.clone());
    let (say, said) = std::sync::mpsc::channel();
    s.copy.compared.set(move || {
        clock.fetch_add(30 * DAY, Ordering::SeqCst);
        of.days_pass();
        say.send(copy(&root).exists()).expect("it is heard");
    });
    assert_eq!(s.left_in_copy_of(&owner("robin")), Ok(None));
    assert_eq!(said.try_recv(), Ok(true), "the look has its copy");
    assert_eq!(s.to_log(), Vec::<String>::new());
    s.days_pass();
    assert!(!copy(&dir.0).exists());
}

/// A removal that comes when the copy's day has: the copy goes whole.
#[test]
fn a_removal_on_the_copys_day_takes_the_copy_with_it() {
    let (dir, s, now) = running();
    now.fetch_add(30 * DAY, Ordering::SeqCst);
    let removed = s.remove_chat(&owner("robin"), "acme", CID);
    assert_eq!(removed.expect("the chat goes").after, None);
    assert!(!copy(&dir.0).exists());
    assert_eq!(stray(&dir.0), Vec::<String>::new());
    assert_eq!(s.to_log(), [went(RAISED + 30 * DAY)]);
}

/// While its room is given back and the folder is written, everybody else is
/// served, and one removal is under way at most.
#[test]
fn the_removal_of_the_copy_keeps_nobody_waiting() {
    let (_dir, s, now) = running();
    now.fetch_add(30 * DAY, Ordering::SeqCst);
    let (of, clock) = (Arc::clone(&s), Arc::clone(&now));
    let (say, said) = std::sync::mpsc::channel();
    s.copy.ending.set(move || {
        let is_free = of.shared.try_lock().is_ok();
        // Another minute begins no second one.
        clock.fetch_add(2 * AGAIN_MS, Ordering::SeqCst);
        of.days_pass();
        say.send((is_free, of.to_log())).expect("it is heard");
    });
    s.days_pass();
    assert_eq!(said.try_recv(), Ok((true, Vec::new())));
    assert_eq!(s.to_log(), [went(RAISED + 30 * DAY)]);
}

/// A press on a chat that is not in robin's file looks through the copy as
/// often, and waits for nobody else, whoever's chat it is or was.
#[test]
fn every_chat_that_is_not_theirs_takes_the_same_looks() {
    let (dir, s, now) = running();
    s.make_chat(
        &owner("kim"),
        "acme",
        "k2k4k6k8k",
        ChatKind::Wizard,
        None,
        None,
        RAISED,
    )
    .expect("a chat can be made")
    .expect("the chat is made");
    rights(&dir.0, 0o400);
    s.remove_chat(&owner("robin"), "acme", CID)
        .expect("the chat goes");
    s.copy.looks.store(0, Ordering::SeqCst);
    // kim is at their own file, and does not end.
    let kim = s.person(&owner("kim")).expect("it opens");
    let _conn = kim.conn().expect("it is free");
    for minutes in [0, 2] {
        for cid in [CID, "a2b4c6d8e", "k2k4k6k8k", OTHER_CID, "a2b4c6d8e", CID] {
            now.fetch_add(minutes * AGAIN_MS, Ordering::SeqCst);
            let chat = s.chat(&owner("robin"), "acme", cid);
            assert_eq!(chat, Ok(None), "{cid}");
            assert!(left(&s, "robin"), "{cid}");
            let looks = s.copy.looks.swap(0, Ordering::SeqCst);
            assert_eq!(looks, usize::from(minutes > 0), "{cid}");
        }
    }
}
