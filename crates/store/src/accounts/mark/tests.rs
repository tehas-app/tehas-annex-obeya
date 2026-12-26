//! What a file says of whose it is, against the harms of a shared file that
//! does not know it: nobody but its account ever opens it, a stop between
//! the two loses nothing, and what does not read is nobody's.

use obeya_port::store::{ChatKind, Chats as _, Known, Shared as _};

use super::super::met_as;
use super::super::tests::{
    CID, FIRST, NEW_CID, NEXT, account, fill, meets, shared_rows, store, with_an_empty_file,
};
use super::*;
use crate::copy::tests::TestDir;
use crate::shared::SHARED_STEPS;

fn file(dir: &TestDir, key: &str) -> PathBuf {
    dir.0.join("people").join(key).with_extension("db")
}

/// The file of `key`, as a hand opens it.
fn by_hand(dir: &TestDir, key: &str) -> Connection {
    Connection::open(file(dir, key)).expect("a hand opens it")
}

/// The file that goes by `robin`, with something in it, and nobody's.
fn earlier(s: &SqliteStore) -> Owner {
    let old = s.owner("robin").expect("a login opens its file");
    fill(s, &old, CID);
    old
}

/// Nobody but the first account gets anywhere near the file `robin`.
fn is_shut_for_others(s: &SqliteStore, old: &Owner) {
    let next = account(NEXT);
    let known = s.known("robin", Some(&next)).expect("it reads");
    assert_eq!((known.earlier, known.is_theirs), (None, false));
    assert_eq!(s.take_over(old, "robin", &next), Ok(None));
    assert!(s.known("robin", None).expect("it reads").is_numbered);
    assert_eq!(s.owner("robin"), Err(StoreFail::Unreadable));
}

/// Taken over, with a stop once the file says so and the shared one does not.
fn stopped(s: &Arc<SqliteStore>, old: &Owner) {
    let point = s.person(old).expect("it opens");
    point
        .points
        .marked
        .set(|| panic!("the test ends the take-over here"));
    let (taker, earlier) = (Arc::clone(s), old.clone());
    let ended = std::thread::spawn(move || taker.take_over(&earlier, "robin", &account(FIRST)));
    assert!(ended.join().is_err(), "it ended on the way");
}

/// While Obeya runs on, the file is nobody else's, and its account gets it
/// at its next sign-in, under whatever login.
#[test]
fn a_stop_between_the_two_leaves_the_file_to_its_account_alone() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let rows = shared_rows(&s);
    stopped(&s, &old);
    assert_eq!(shared_rows(&s), rows);
    is_shut_for_others(&s, &old);
    let known = s.known("sam", Some(&account(FIRST))).expect("it reads");
    assert_eq!(
        known,
        Known {
            own: Some(own),
            is_own_empty: true,
            earlier: Some(Owner::new(old.key(), "sam")),
            is_theirs: true,
            is_numbered: false,
        }
    );
    let taken = s.take_over(&old, "sam", &account(FIRST));
    assert_eq!(taken, Ok(Some(Owner::new(old.key(), "sam"))));
    let met = met_as(&lock(&s.shared), &account(FIRST)).expect("it reads");
    assert_eq!(met, Some(Some("robin".to_owned())), "as it was first met");
    is_shut_for_others(&s, &old);
}

/// The next start finishes it by itself.
#[test]
fn a_start_after_a_stop_between_the_two_gives_the_file_to_its_account() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = earlier(&s);
    stopped(&s, &old);
    drop(s);
    let s = store(&dir);
    is_shut_for_others(&s, &old);
    let first = s.sign_in("sam", &account(FIRST)).expect("they sign in");
    assert_eq!(meets(&s, &first).0, [CID]);
    assert_eq!(s.said(), Vec::<String>::new());
}

/// The mark is written and the shared file says no all the same: it is
/// nobody else's, and its account gets it once its own file is empty.
#[test]
fn a_take_over_refused_after_the_mark_loses_nothing() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let (other, by) = (store(&dir), own.clone());
    let p = s.person(&old).expect("it opens");
    p.points.marked.set(move || {
        other
            .watch(&by, "acme", 9, NEW_CID)
            .expect("the watch row is kept");
    });
    let first = account(FIRST);
    assert_eq!(s.take_over(&old, "robin", &first), Ok(None));
    is_shut_for_others(&s, &old);
    let ready = |login| s.ready(login, Some(&first), None, Instant::now() + FILES_WAIT);
    for login in ["robin", "sam", "robin"] {
        let known = ready(login).expect("they are told");
        assert_eq!(
            (&known.own, known.is_own_empty),
            (&Some(own.clone()), false)
        );
    }
    assert_eq!(s.to_log().len(), 1, "it waits, and the log says so once");
    lock(&s.shared)
        .execute("DELETE FROM watch WHERE key = ?1", [own.key()])
        .expect("the row goes");
    assert_eq!(s.take_over(&old, "robin", &first), Ok(Some(old.clone())));
    assert_eq!(meets(&s, &old).0, [CID]);
}

/// The first mark stands, whoever comes and whatever the shared file says.
#[test]
fn a_file_says_once_whose_it_is() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = earlier(&s);
    s.take_over(&old, "Robin", &account(FIRST))
        .expect("it is decided")
        .expect("it is taken over");
    let p = s.person(&old).expect("it opens");
    let long = Instant::now() + FILES_WAIT;
    let again = s.marked(&p, &account(NEXT), "sam", long);
    assert_eq!(again, Ok(None));
    let want = Mark::Of(account(FIRST), "robin".to_owned());
    assert_eq!(mark_in(&by_hand(&dir, old.key())), Some(want.clone()));
    // The earlier Obeya still opens it, and a clearing leaves the mark.
    let version: i64 = by_hand(&dir, old.key())
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("it reads");
    assert_eq!(version, 3);
    s.clear(&old, None).expect("it is cleared");
    assert_eq!(mark_in(&by_hand(&dir, old.key())), Some(want));
}

/// The shared file has it that the file is another's than it says.
#[test]
fn a_file_that_is_anothers_by_the_shared_one_opens_for_neither() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = earlier(&s);
    s.take_over(&old, "robin", &account(FIRST))
        .expect("it is decided")
        .expect("it is taken over");
    lock(&s.shared)
        .execute("UPDATE people SET account = ?1", [NEXT])
        .expect("the row is another's");
    drop(s);
    let s = store(&dir);
    let rows = shared_rows(&s);
    let next = s.known("robin", Some(&account(NEXT)));
    assert_eq!(next, Err(StoreFail::Unreadable));
    let first = s.known("robin", Some(&account(FIRST))).expect("it reads");
    assert_eq!((first.own, first.earlier), (None, None));
    assert_eq!(s.said().len(), 1, "{:?}", s.said());
    assert_eq!(shared_rows(&s), rows);
}

/// Two files name one account: the start goes on and guesses nothing.
#[test]
fn of_two_files_with_one_account_a_start_gives_neither() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = earlier(&s);
    let sam = s.owner("sam").expect("a login opens its file");
    fill(&s, &sam, NEW_CID);
    drop(s);
    for (key, met) in [(old.key(), "robin"), (sam.key(), "sam")] {
        mark(&by_hand(&dir, key), &account(FIRST), met).expect("it is marked");
    }
    let s = store(&dir);
    assert_eq!(s.said().len(), 1, "{:?}", s.said());
    for word in ["robin", "sam", FIRST] {
        assert!(!s.said()[0].contains(word), "{word}");
    }
    let known = s.known("kim", Some(&account(FIRST))).expect("it reads");
    assert_eq!((known.own, known.earlier), (None, None));
    is_shut_for_others(&s, &old);
    s.sign_in("kim", &account(NEXT)).expect("the others go on");
}

/// Something that does not read is not nothing.
#[test]
fn a_mark_that_does_not_read_opens_the_file_for_nobody() {
    for hurt in [
        "DELETE FROM whose",
        "UPDATE whose SET account = '0'",
        "UPDATE whose SET host = x'ff'",
        "ALTER TABLE whose RENAME COLUMN account TO other",
    ] {
        let dir = TestDir::new();
        let s = store(&dir);
        let old = earlier(&s);
        s.sign_in("sam", &account(NEXT)).expect("they sign in");
        drop(s);
        let db = by_hand(&dir, old.key());
        mark(&db, &account(FIRST), "robin").expect("it is marked");
        db.execute_batch(hurt).expect("it is hurt");
        drop(db);
        let s = store(&dir);
        assert_eq!(s.said().len(), 1, "{hurt}: {:?}", s.said());
        is_shut_for_others(&s, &old);
        let first = s.known("robin", Some(&account(FIRST))).expect("it reads");
        assert_eq!((first.own, first.earlier), (None, None), "{hurt}");
        s.sign_in("sam", &account(NEXT)).expect("the others go on");
    }
}

/// A file that is no database at all: whoever reads the marks goes on, and
/// does not take it for one that says nothing.
#[test]
fn the_reading_goes_on_past_a_damaged_file() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = earlier(&s);
    s.owner("sam")
        .and_then(|o| s.make_chat(&o, "acme", NEW_CID, ChatKind::Wizard, None, None, 5))
        .expect("a second file");
    drop(s);
    std::fs::write(file(&dir, old.key()), [b'x'; 8192]).expect("it is damaged");
    assert_eq!(mark_in(&by_hand(&dir, old.key())), Some(Mark::Unclear));
    let db = Connection::open_in_memory().expect("a shared file");
    note_waiting(&db, &dir.0.join("people")).expect("it goes on");
    let all: Vec<String> = db
        .prepare("SELECT key FROM waiting")
        .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
        .expect("it reads");
    assert_eq!(all, [old.key()]);
}

/// The one step of everybody's sign-in asks a file that somebody is at once.
#[test]
fn a_file_in_use_is_not_waited_for_to_be_marked() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = earlier(&s);
    let p = s.person(&old).expect("it opens");
    let first = account(FIRST);
    let taken = || s.take_over_now(&old, "robin", &first);
    {
        let _all = ForAll::held();
        let _held = p.conn.lock().expect("the file is in use");
        assert_eq!(taken(), Err(StoreFail::Busy));
    }
    let other = by_hand(&dir, old.key());
    other.execute_batch("BEGIN IMMEDIATE").expect("another one");
    let since = Instant::now();
    assert_eq!(taken(), Err(StoreFail::Busy));
    assert!(since.elapsed() < OTHERS_WAIT / 2, "{:?}", since.elapsed());
    other.execute_batch("ROLLBACK").expect("it is done");
    assert_eq!(mark_in(&other), None);
    assert_eq!(taken(), Ok(Some(old.clone())));
}

/// A file taken over before files said whose they are.
#[test]
fn a_file_without_a_mark_gets_it_at_the_next_sign_in() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = earlier(&s);
    s.take_over(&old, "robin", &account(FIRST))
        .expect("it is decided")
        .expect("it is taken over");
    let made = s.sign_in("sam", &account(NEXT)).expect("they sign in");
    drop(s);
    by_hand(&dir, old.key())
        .execute_batch("DROP TABLE whose")
        .expect("it says nothing");
    let s = store(&dir);
    let long = || Instant::now() + FILES_WAIT;
    for (login, id) in [("kim", FIRST), ("sam", NEXT)] {
        s.ready(login, Some(&account(id)), None, long())
            .expect("they sign in");
    }
    let want = Mark::Of(account(FIRST), "robin".to_owned());
    assert_eq!(mark_in(&by_hand(&dir, old.key())), Some(want));
    // The file made for an account has its name from the account.
    assert_eq!(mark_in(&by_hand(&dir, made.key())), None);
}

// ------------------------------------------------- the way back

const DAY: i64 = 86_400_000;

/// The store of an earlier Obeya, with the file that goes by `robin`.
fn of_before() -> (TestDir, Owner) {
    let dir = TestDir::new();
    let db = open(&dir.0.join("obeya.db"), &SHARED_STEPS[..1], |_, _| Ok(()))
        .expect("the older store opens");
    let old = Owner::new(key_of("robin"), "robin");
    db.execute(
        "INSERT INTO people (key, login, seen) VALUES (?1, 'robin', 5)",
        [old.key()],
    )
    .expect("a person is kept");
    drop(db);
    (dir, old)
}

/// The first account took the file `old` over, and wrote in it.
fn taken_there(dir: &TestDir, old: &Owner) {
    let s = store(dir);
    s.take_over(old, "robin", &account(FIRST))
        .expect("it is decided")
        .expect("it is taken over");
    fill(&s, old, CID);
}

/// The shared file is the one of before the raise again.
fn put_back(dir: &TestDir) {
    for end in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(dir.0.join(format!("obeya.db{end}")));
    }
    let copy = dir.0.join("obeya.db.before-2");
    std::fs::rename(copy, dir.0.join("obeya.db")).expect("the copy is back");
}

/// What a sign-in of `id` under `login` is told, and what they meet then.
fn signs_in(s: &SqliteStore, login: &str, id: &str) -> (Known, Vec<String>) {
    let who = account(id);
    let long = Instant::now() + FILES_WAIT;
    let known = s
        .ready(login, Some(&who), None, long)
        .expect("they are told");
    let is_full = known.own.is_some() && !known.is_own_empty;
    let theirs = known
        .earlier
        .clone()
        .filter(|_| known.is_theirs && !is_full);
    let owner = match theirs {
        Some(old) => s.take_over(&old, login, &who).expect("it is decided"),
        None => None,
    };
    let owner = owner.unwrap_or_else(|| s.sign_in(login, &who).expect("they sign in"));
    (known, meets(s, &owner).0)
}

/// No later start opens what waits: not the third, not one after the days,
/// when the copy is gone, and not once its owner has a file of their own.
/// The log says that it waits once for each run, when its owner signs in.
#[test]
fn what_waits_waits_at_every_later_start() {
    let (dir, old) = of_before();
    taken_there(&dir, &old);
    put_back(&dir);
    let none = Vec::<String>::new();
    for (start, day) in [0, 0, 1, 40, 41].into_iter().enumerate() {
        let now = 100 + day * DAY;
        let s = SqliteStore::open(&dir.0, move || now).expect("it starts");
        assert_eq!(dir.0.join("obeya.db.before-2").exists(), day < 30);
        is_shut_for_others(&s, &old);
        // The first two starts see nobody.
        for _ in 0..if start < 2 { 0 } else { 3 } {
            let (known, chats) = signs_in(&s, "sam", FIRST);
            assert_eq!((known.earlier, chats), (None, none.clone()), "{start}");
        }
        let said = s.to_log();
        assert_eq!(said.len(), usize::from(start >= 2), "{start}: {said:?}");
    }
    // Moved away, with a start meanwhile, and into its place again: that it
    // waits is written down, and is not told by its coming.
    let (path, away) = (file(&dir, old.key()), dir.0.join("away.db"));
    std::fs::rename(&path, &away).expect("it is moved away");
    drop(store(&dir));
    std::fs::rename(&away, &path).expect("it is in its place again");
    let s = store(&dir);
    is_shut_for_others(&s, &old);
    assert_eq!(signs_in(&s, "sam", FIRST).1, none);
    drop(s);
    let s = store(&dir);
    let (known, chats) = signs_in(&s, "robin", FIRST);
    assert!(known.is_theirs, "under its login it opens");
    assert_eq!(chats, [CID]);
    drop(s);
    let s = store(&dir);
    assert_eq!(signs_in(&s, "sam", FIRST).1, [CID], "and stays theirs");
}

/// A start that cannot note what waits has raised nothing.
#[test]
fn a_raise_and_the_note_of_what_waits_are_one_step() {
    let (dir, old) = of_before();
    taken_there(&dir, &old);
    put_back(&dir);
    let shared = || Connection::open(dir.0.join("obeya.db")).expect("a hand opens it");
    shared()
        .execute_batch("CREATE VIEW waiting AS SELECT key FROM people")
        .expect("no note can be made");
    assert!(SqliteStore::open(&dir.0, || 100).is_err(), "it is cut");
    shared()
        .execute_batch("DROP VIEW waiting")
        .expect("a note can be made");
    let s = store(&dir);
    is_shut_for_others(&s, &old);
    assert_eq!(signs_in(&s, "sam", FIRST).1, Vec::<String>::new());
}

/// Set aside before the way back, and put into its place again after the
/// first start: nobody else was ever in it, so its account has it under any
/// login. What the earlier Obeya made in its place is kept beside.
fn set_aside(between: impl FnOnce(&SqliteStore)) -> (TestDir, Owner) {
    let (dir, old) = of_before();
    taken_there(&dir, &old);
    let (path, aside) = (file(&dir, old.key()), dir.0.join("aside.db"));
    std::fs::rename(&path, &aside).expect("it is set aside");
    put_back(&dir);
    // The earlier Obeya made another for who had the login meanwhile.
    drop(open_person(&path).expect("another one"));
    let s = store(&dir);
    between(&s);
    drop(s);
    std::fs::rename(&path, dir.0.join("made.db")).expect("it is kept");
    std::fs::rename(&aside, &path).expect("it is in its place again");
    (dir, old)
}

#[test]
fn a_file_set_aside_until_after_the_first_start_opens_for_its_account() {
    let (dir, old) = set_aside(|_| {});
    let s = store(&dir);
    is_shut_for_others(&s, &old);
    assert_eq!(signs_in(&s, "sam", FIRST).1, [CID]);
    is_shut_for_others(&s, &old);
    assert_eq!((s.said(), s.to_log()), (vec![], vec![]));
}

/// One start sees both: a file put back, whose login has a row without an
/// account since the first start, and one that was there at that start.
#[test]
fn one_start_gives_what_was_put_back_and_leaves_what_waits() {
    const THIRD: &str = "5005";
    let (dir, old) = of_before();
    taken_there(&dir, &old);
    let s = store(&dir);
    let kim = s.owner("kim").expect("a login opens its file");
    fill(&s, &kim, NEW_CID);
    s.take_over(&kim, "kim", &account(THIRD))
        .expect("it is decided")
        .expect("it is taken over");
    drop(s);
    let (path, aside) = (file(&dir, old.key()), dir.0.join("aside.db"));
    std::fs::rename(&path, &aside).expect("it is set aside");
    put_back(&dir);
    let s = store(&dir);
    let free = "SELECT 1 FROM people WHERE key = ?1 AND account IS NULL";
    let has_row = |s: &SqliteStore| lock(&s.shared).prepare(free)?.exists([old.key()]);
    assert_eq!(has_row(&s), Ok(true));
    drop(s);
    std::fs::rename(&aside, &path).expect("it is in its place again");
    for _ in 0..2 {
        let s = store(&dir);
        assert_eq!(has_row(&s), Ok(false));
        assert_eq!(signs_in(&s, "sam", FIRST).1, [CID]);
        assert_eq!(s.to_log(), Vec::<String>::new());
        assert_eq!(signs_in(&s, "pat", THIRD).1, Vec::<String>::new());
        assert_eq!(s.to_log().len(), 1);
        is_shut_for_others(&s, &old);
    }
    assert_eq!(signs_in(&store(&dir), "kim", THIRD).1, [NEW_CID]);
}

/// Its owner came between the two starts, under the login they have now.
#[test]
fn an_owner_who_came_between_the_two_starts_loses_nothing() {
    for wrote in [false, true] {
        let (dir, old) = set_aside(|s| {
            let first = s.sign_in("sam", &account(FIRST)).expect("they sign in");
            if wrote {
                fill(s, &first, NEW_CID);
            }
        });
        let s = store(&dir);
        for _ in 0..2 {
            let want = if wrote { NEW_CID } else { CID };
            assert_eq!(signs_in(&s, "sam", FIRST).1, [want]);
        }
        is_shut_for_others(&s, &old);
        assert_eq!(s.to_log().len(), usize::from(wrote));
        let there = "SELECT cid FROM chats";
        let cid: String = by_hand(&dir, old.key())
            .query_row(there, [], |r| r.get(0))
            .expect("it is there");
        assert_eq!(cid, CID);
    }
}

/// Who has its login now came between the two starts, and has by the shared
/// file what is another's by its own word.
#[test]
fn who_has_the_login_and_came_between_the_two_starts_meets_nothing_of_it() {
    let (dir, old) = set_aside(|s| {
        let old = s.owner("robin").expect("the one made meanwhile");
        s.take_over(&old, "robin", &account(NEXT))
            .expect("it is decided")
            .expect("it is taken over");
        fill(s, &old, NEW_CID);
    });
    let s = store(&dir);
    assert_eq!(s.said().len(), 1, "{:?}", s.said());
    let long = Instant::now() + FILES_WAIT;
    let next = s.ready("robin", Some(&account(NEXT)), None, long);
    assert_eq!(next, Err(StoreFail::Unreadable));
    assert_eq!(signs_in(&s, "sam", FIRST).1, Vec::<String>::new());
    assert_eq!(s.to_log().len(), 0);
    for (path, cid) in [
        (file(&dir, old.key()), CID),
        (dir.0.join("made.db"), NEW_CID),
    ] {
        let there: String = Connection::open(path)
            .and_then(|db| db.query_row("SELECT cid FROM chats", [], |r| r.get(0)))
            .expect("it is there");
        assert_eq!(there, cid);
    }
}
