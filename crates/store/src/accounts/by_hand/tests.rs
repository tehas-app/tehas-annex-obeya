//! What is opened by hand, against the harms of it: a file in the wrong
//! hands, one in nobody's after a stop, and a refusal that changed a byte.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;

use obeya_port::store::{
    ChatKind, Chats as _, Ledger as _, LineData, Lines as _, Shared as _, Speaker, Store as _,
};

use super::super::tests::{CID, FIRST, NEW_CID, NEXT, account, fill, meets};
use super::*;
use crate::copy::tests::TestDir;

/// 2019-04-02T10:11:12Z, when the oldest thing in the file of `robin` was
/// said: a line that is not the first by its place.
const SAID: i64 = 1_554_199_872_000;
const DAY: i64 = 86_400_000;
/// The clock of these stores.
const NOW: i64 = SAID + 900 * DAY;

fn store(dir: &TestDir) -> Arc<SqliteStore> {
    Arc::new(SqliteStore::open(&dir.0, || NOW).expect("the store opens"))
}

/// A chat with two lines of `o`, the later one first, a watch row, an own
/// command and a shared one.
fn writes(s: &SqliteStore, o: &Owner, cid: &str) {
    let later = SAID + 5 * DAY;
    s.make_chat(o, "acme", cid, ChatKind::Wizard, None, None, later)
        .expect("a chat can be made")
        .expect("the chat is made");
    for at in [later, SAID] {
        s.append(
            o,
            cid,
            at,
            Speaker::Person,
            "mine alone",
            LineData::default(),
        )
        .expect("a line is kept");
    }
    s.watch(o, "acme", 431, cid).expect("a watch row is kept");
    let command = Command {
        name: "check".to_owned(),
        text: "Check it.".to_owned(),
        by: None,
        cid: None,
        shared: false,
        builtin: false,
    };
    s.save_command(o, "acme", &command, later)
        .expect("an own command is kept");
    s.share_command("acme", "check", o, Some("Check it."), later)
        .expect("a command is shared");
}

/// A store with the file of `robin` from before accounts, and what `more`
/// does, stopped.
fn left(more: impl FnOnce(&SqliteStore)) -> TestDir {
    let dir = TestDir::new();
    let s = store(&dir);
    writes(&s, &s.owner("robin").expect("a login opens its file"), CID);
    more(&s);
    dir
}

fn look(dir: &TestDir) -> Stopped {
    Stopped::look(&dir.0).unwrap_or_else(|no| panic!("it is looked at: {no:?}"))
}

fn open(dir: &TestDir, id: &str) -> Result<Vec<String>, No> {
    let given = Stopped::look(&dir.0)?.open("Robin", &account(id), SAID, || NOW);
    given.map(|(said, _)| said)
}

/// Every file under the folder with its bytes and its rights.
fn bytes(at: &Path) -> BTreeMap<PathBuf, (u32, Vec<u8>)> {
    let mut all = BTreeMap::new();
    for f in std::fs::read_dir(at).expect("the folder reads") {
        let path = f.expect("an entry").path();
        let mode = path.metadata().expect("its rights").permissions().mode();
        if path.is_dir() {
            all.insert(path.clone(), (mode, Vec::new()));
            all.extend(bytes(&path));
        } else {
            let holds = std::fs::read(&path).expect("it reads");
            all.insert(path, (mode, holds));
        }
    }
    all
}

/// The opening for `id` is refused with `want`, and not a byte is changed.
fn refused(dir: &TestDir, id: &str, want: &No) {
    let before = bytes(&dir.0);
    assert_eq!(open(dir, id).expect_err("it is refused"), *want);
    assert!(bytes(&dir.0) == before, "{want:?} changed something");
}

fn sql(path: &Path, sql: &str) {
    let db = Connection::open(path).expect("a hand opens it");
    db.execute_batch(sql).expect(sql);
}

fn file(dir: &TestDir, key: &str) -> PathBuf {
    dir.0.join("people").join(key).with_extension("db")
}

fn count(dir: &TestDir, sql: &str) -> i64 {
    let db = Connection::open(dir.0.join("obeya.db")).expect("a hand opens it");
    db.query_row(sql, [], |r| r.get(0)).expect(sql)
}

fn said_by_hand(s: &SqliteStore) -> Vec<String> {
    let said = Mutex::new(Vec::new());
    s.says_by_hand(|line| said.lock().unwrap().push(line.to_owned()))
        .expect("it reads");
    said.into_inner().unwrap()
}

const LINE: &str = "a file was opened by hand for an account on 2021-09-18";

/// The first account signs in, under whatever login, and meets all of the
/// file, and whoever has its login now gets a file of their own.
fn is_the_firsts_alone(dir: &TestDir) {
    let s = store(dir);
    let next = account(NEXT);
    let known = s.known("robin", Some(&next)).expect("it reads");
    assert_eq!(known.earlier, None);
    let other = s.sign_in("robin", &next).expect("the next signs in");
    assert_eq!(meets(&s, &other), (vec![], vec![], 0, 1));
    let first = s.sign_in("sam", &account(FIRST)).expect("they sign in");
    assert_eq!(first.key(), key_of("robin"));
    assert_eq!(meets(&s, &first), (vec![CID.to_owned()], vec![431], 1, 0));
    let of_file = format!(
        "SELECT count(*) FROM people WHERE key = '{}' AND account = '{FIRST}'",
        key_of("robin")
    );
    assert_eq!(count(dir, &of_file), 1);
}

// --------------------------------------------------------------- it opens

/// For an account that was never met, the next login of the file gets
/// nothing, and the days in which others get theirs are not begun.
#[test]
fn a_file_opens_for_an_account_that_was_never_met() {
    let dir = left(|_| {});
    assert_eq!(open(&dir, FIRST), Ok(vec![]));
    assert_eq!(count(&dir, "SELECT count(*) FROM begun"), 0);
    is_the_firsts_alone(&dir);
}

/// An account that signed in and wrote nothing gives up its empty file, and
/// goes by the login of its last sign-in still.
#[test]
fn a_file_opens_for_an_account_with_an_empty_file() {
    let dir = left(|s| {
        s.sign_in("sam", &account(FIRST)).expect("they sign in");
    });
    assert_eq!(open(&dir, FIRST), Ok(vec![]));
    let shown = "SELECT count(*) FROM people WHERE login = 'sam' AND met = 'sam'";
    assert_eq!(count(&dir, shown), 1);
    assert_eq!(count(&dir, "SELECT count(*) FROM given_up WHERE done"), 1);
    is_the_firsts_alone(&dir);
}

/// A file that names its account opens for that one, also where it waits
/// after a way back.
#[test]
fn a_file_that_waits_opens_for_the_account_that_it_names() {
    let dir = waits();
    let seen = look(&dir);
    let file = seen.of("robin").expect("it is there");
    assert!(file.waits);
    assert_eq!(file.names, Some(account(FIRST)));
    drop(seen);
    refused(&dir, NEXT, &No::Anothers(account(FIRST)));
    assert_eq!(open(&dir, FIRST), Ok(vec![]));
    assert!(!look(&dir).of("robin").expect("it is there").waits);
    is_the_firsts_alone(&dir);
}

/// The file of `robin`, taken over by the first account, after `obeya.db` was
/// put back to a time before that.
fn waits() -> TestDir {
    let dir = left(|_| {});
    let shared = dir.0.join("obeya.db");
    let old = std::fs::read(&shared).expect("it reads");
    let s = store(&dir);
    let robin = Owner::new(key_of("robin"), "robin");
    let taken = s.take_over(&robin, "robin", &account(FIRST));
    assert_eq!(taken, Ok(Some(robin)));
    drop(s);
    std::fs::write(&shared, old).expect("it is put back");
    let note = format!("INSERT INTO waiting VALUES ('{}')", key_of("robin"));
    sql(&shared, &note);
    dir
}

/// Everything that is there afterwards is this user's own and nobody else's
/// to read, so the service opens it.
#[test]
fn what_an_opening_leaves_is_as_a_start_leaves_it() {
    let dir = left(|s| {
        s.sign_in("sam", &account(FIRST)).expect("they sign in");
    });
    open(&dir, FIRST).expect("it opens");
    for (path, (mode, _)) in bytes(&dir.0) {
        let want = if path.is_dir() { 0o700 } else { 0o600 };
        assert_eq!(mode & 0o777, want, "{}", path.display());
        let uid = |p: &Path| std::fs::metadata(p).expect("it is there").uid();
        assert_eq!(uid(&path), uid(Path::new("/proc/self")));
    }
}

/// A chat that is removed after the opening is gone from the copy from before
/// too, and nobody hears otherwise.
#[test]
fn a_removal_after_an_opening_reaches_the_copy() {
    let dir = TestDir::new();
    let old = Connection::open(dir.0.join("obeya.db")).expect("an older store");
    old.execute_batch(
        "CREATE TABLE people (key TEXT PRIMARY KEY, login TEXT NOT NULL, seen INTEGER NOT NULL);
         CREATE TABLE watch (key TEXT NOT NULL, factory TEXT NOT NULL, issue INTEGER NOT NULL,
           cid TEXT NOT NULL, PRIMARY KEY (key, factory, issue, cid)) WITHOUT ROWID;
         CREATE TABLE commands (factory TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
           by TEXT NOT NULL, cid TEXT, at INTEGER NOT NULL,
           PRIMARY KEY (factory, name, by)) WITHOUT ROWID;
         PRAGMA user_version = 1;",
    )
    .expect("its tables");
    let key = key_of("robin");
    old.execute("INSERT INTO people VALUES (?1, 'robin', 5)", [&key])
        .expect("a person");
    old.execute(
        "INSERT INTO watch VALUES (?1, 'acme', 431, ?2)",
        [&key, CID],
    )
    .expect("a watch row");
    old.execute(
        "INSERT INTO commands VALUES ('acme', 'check', 'Check it.', 'robin', NULL, 5)",
        [],
    )
    .expect("a shared command");
    drop(old);
    let s = store(&dir);
    writes(&s, &s.owner("robin").expect("a login opens its file"), CID);
    drop(s);
    let copy = dir.0.join("obeya.db.before-2");
    let holds = |word: &str| {
        let bytes = std::fs::read(&copy).expect("the copy reads");
        bytes.windows(word.len()).any(|w| w == word.as_bytes())
    };
    assert!(holds(CID) && holds("Check it."));
    open(&dir, FIRST).expect("it opens");
    assert!(holds(CID) && holds("Check it."), "the opening leaves it");
    let s = store(&dir);
    let first = s.sign_in("sam", &account(FIRST)).expect("they sign in");
    let gone = s.remove_chat(&first, "acme", CID).expect("it goes");
    assert_eq!((gone.done, gone.after), (true, None));
    s.share_command("acme", "check", &first, None, NOW)
        .expect("it is shared no longer");
    assert_eq!(s.left_in_copy_of(&first), Ok(None));
    assert!(!holds(CID) && !holds("Check it."), "said gone, and there");
}

// ------------------------------------------------------------ it is refused

#[test]
fn a_file_of_an_account_opens_for_no_other() {
    let dir = left(|_| {});
    open(&dir, FIRST).expect("it opens");
    refused(&dir, NEXT, &No::Anothers(account(FIRST)));
    refused(&dir, FIRST, &No::Already);
    // By `obeya.db` alone, and by the file alone.
    let key = key_of("robin");
    sql(&file(&dir, &key), "DROP TABLE whose");
    refused(&dir, NEXT, &No::Anothers(account(FIRST)));
}

/// What stands against a take-over by an own file stands here too.
#[test]
fn an_account_with_something_of_its_own_gets_nothing_beside_it() {
    type Does = fn(&SqliteStore, &Owner);
    let all: [(&str, Does); 4] = [
        ("a chat", |s, o| {
            s.make_chat(o, "acme", NEW_CID, ChatKind::Wizard, None, None, NOW)
                .expect("it can be made")
                .expect("it is made");
        }),
        ("a command", |s, o| {
            fill(s, o, NEW_CID);
            s.remove_chat(o, "acme", NEW_CID).expect("the chat goes");
            s.share_command("acme", "check", o, None, NOW)
                .expect("the command stays their own");
        }),
        ("a share", |s, o| {
            s.share_command("acme", "own", o, Some("Look."), NOW)
                .expect("it is shared");
        }),
        ("a watch row", |s, o| {
            s.watch(o, "acme", 9, NEW_CID).expect("it is kept");
        }),
    ];
    for (what, does) in all {
        let dir = left(|s| does(s, &s.sign_in("sam", &account(FIRST)).expect("they sign in")));
        eprintln!("{what}");
        refused(&dir, FIRST, &No::HasOwn);
    }
}

/// The file made for the account holds something, and `obeya.db` was put back
/// to a time before it: a sign-in would find it.
#[test]
fn an_own_file_that_the_shared_one_does_not_know_counts() {
    let dir = left(|s| {
        let sam = s.sign_in("sam", &account(FIRST)).expect("they sign in");
        writes(s, &sam, NEW_CID);
    });
    let gone = format!(
        "DELETE FROM people WHERE account = '{FIRST}';
        DELETE FROM watch WHERE cid = '{NEW_CID}'; DELETE FROM commands WHERE by = 'sam'"
    );
    sql(&dir.0.join("obeya.db"), &gone);
    refused(&dir, FIRST, &No::HasOwn);
}

/// A day later than the oldest thing is refused, by the day in UTC, however
/// the lines stand. The same day and an earlier one are not.
#[test]
fn an_account_made_after_the_oldest_thing_gets_nothing() {
    let dir = left(|_| {});
    let next_day = SAID - SAID.rem_euclid(DAY) + DAY;
    for made in [next_day, SAID + 2 * DAY, SAID + 400 * DAY] {
        let before = bytes(&dir.0);
        let no = look(&dir).open("robin", &account(FIRST), made, || NOW);
        let want = No::MadeLater("2019-04-02".to_owned());
        assert_eq!(no.err(), Some(want), "{made}");
        assert!(bytes(&dir.0) == before);
    }
    for made in [next_day - 1000, SAID, SAID - DAY] {
        let seen = look(&dir);
        assert!(seen.may("robin", &account(FIRST), made).is_ok(), "{made}");
    }
    let old = SAID - 5 * DAY;
    for older in [
        format!(
            "INSERT INTO lines (cid, seq, at, who, text)
             SELECT cid, max(seq) + 1, {old}, who, text FROM lines"
        ),
        format!("UPDATE chats SET at = {old}"),
        format!("INSERT INTO commands VALUES ('acme', 'old', 'x', 0, NULL, {old})"),
        format!("INSERT INTO files SELECT 'old', cid, 'x', 'x', 1, {old} FROM chats LIMIT 1"),
    ] {
        let dir = left(|_| {});
        sql(&file(&dir, &key_of("robin")), &older);
        refused(&dir, FIRST, &No::MadeLater("2019-03-28".to_owned()));
    }
}

#[test]
fn a_file_with_nothing_in_it_or_none_at_all_is_not_opened() {
    let dir = left(|s| {
        let kim = s.owner("kim").expect("a login opens its file");
        s.own(&kim).expect("it is made");
    });
    let no = |login| look(&dir).may(login, &account(FIRST), SAID).err();
    assert_eq!(no("kim"), Some(No::Empty));
    assert_eq!(no("nobody"), Some(No::NoFile));
}

#[test]
fn a_file_that_was_given_up_is_not_opened() {
    let dir = left(|_| {});
    let given_up = format!(
        "DELETE FROM people; INSERT INTO given_up (key, instead) VALUES ('{}', 'x')",
        key_of("robin")
    );
    sql(&dir.0.join("obeya.db"), &given_up);
    refused(&dir, FIRST, &No::GivenUp);
}

/// A mark that does not read, in the file itself or in any other, which may
/// be the account's.
#[test]
fn a_mark_that_does_not_read_opens_nothing() {
    let unclear = "CREATE TABLE whose (one, host, account, met);
                   INSERT INTO whose VALUES (1, 'No Host', '0', 'x')";
    let dir = left(|s| writes(s, &s.owner("kim").expect("a login opens its file"), NEW_CID));
    sql(&file(&dir, &key_of("kim")), unclear);
    refused(&dir, FIRST, &No::OtherUnclear(key_of("kim")));
    let dir = left(|_| {});
    sql(&file(&dir, &key_of("robin")), unclear);
    refused(&dir, FIRST, &No::Unclear);
    let dir = left(|_| {});
    let shared = "UPDATE people SET host = 'No Host', account = '5'";
    sql(&dir.0.join("obeya.db"), shared);
    refused(&dir, FIRST, &No::Unclear);
}

#[test]
fn an_account_that_another_file_names_gets_no_second_one() {
    let dir = left(|s| writes(s, &s.owner("kim").expect("a login opens its file"), NEW_CID));
    let mark = format!(
        "CREATE TABLE whose (one, host, account, met);
         INSERT INTO whose VALUES (1, 'code.example', '{FIRST}', 'kim')"
    );
    sql(&file(&dir, &key_of("kim")), &mark);
    refused(&dir, FIRST, &No::Two);
}

/// Beside one that serves, or two, nothing is looked at or opened. Once the
/// last has ended it is, and nobody begins to serve meanwhile.
#[test]
fn nothing_opens_while_obeya_serves() {
    let dir = left(|_| {});
    let one = serves(&dir.0).expect("it is asked").expect("it serves");
    let two = serves(&dir.0)
        .expect("it is asked")
        .expect("so does another");
    refused(&dir, FIRST, &No::Runs);
    drop(one);
    refused(&dir, FIRST, &No::Runs);
    drop(two);
    let seen = look(&dir);
    assert!(serves(&dir.0).expect("it is asked").is_none());
    assert_eq!(Stopped::look(&dir.0).err(), Some(No::Runs));
    drop(seen);
    assert!(serves(&dir.0).expect("it is asked").is_some());
    assert_eq!(open(&dir, FIRST), Ok(vec![]));
}

#[test]
fn a_folder_of_another_user_is_left_alone() {
    // Only root can make one, and only for root is this folder its own.
    let dir = left(|_| {});
    let is_root = dir.0.metadata().expect("it is there").uid() == 0;
    if is_root {
        std::os::unix::fs::chown(&dir.0, Some(1), None).expect("root may");
        refused(&dir, FIRST, &No::NotTheOwner);
    } else {
        assert_eq!(
            Stopped::look(Path::new("/usr")).err(),
            Some(No::NotTheOwner)
        );
    }
    let none = Stopped::look(&dir.0.join("none"));
    assert!(matches!(none.err(), Some(No::NoFolder(_))));
}

#[test]
fn a_store_at_another_version_is_left_alone() {
    let shared = |dir: &TestDir| dir.0.join("obeya.db");
    let own = |dir: &TestDir| file(dir, &key_of("robin"));
    for at in [shared, own] {
        for (by, want) in [("1", No::NotYet), ("99", No::Newer)] {
            let dir = left(|_| {});
            sql(&at(&dir), &format!("PRAGMA user_version = {by}"));
            refused(&dir, FIRST, &want);
        }
    }
    let dir = TestDir::new();
    refused(&dir, FIRST, &No::NotYet);
}

#[test]
fn a_store_that_does_not_read_is_left_alone() {
    let dir = left(|_| {});
    let path = file(&dir, &key_of("robin"));
    std::fs::write(&path, b"no database at all, whatever its name says").expect("a hand writes");
    let before = bytes(&dir.0);
    let no = open(&dir, FIRST).expect_err("it is refused");
    assert!(
        matches!(&no, No::Unreadable(why) if why.contains("people/")),
        "{no:?}"
    );
    assert!(bytes(&dir.0) == before);
}

/// An Obeya that was killed leaves what it wrote last in SQLite's logs. It is
/// read there, and the logs stay as they are.
#[test]
fn what_a_kill_left_in_the_logs_is_read_and_left() {
    let dir = left(|_| {});
    let s = store(&dir);
    let robin = s.owner("robin").expect("a login opens its file");
    s.make_chat(&robin, "acme", NEW_CID, ChatKind::Wizard, None, None, NOW)
        .expect("it can be made")
        .expect("it is made");
    s.sign_in("sam", &account(FIRST)).expect("they sign in");
    // As it lies there in this moment.
    let left = TestDir::new();
    std::fs::create_dir(left.0.join("people")).expect("a folder");
    let before = bytes(&dir.0);
    for (path, (_, holds)) in before.iter().filter(|(p, _)| p.is_file()) {
        let to = left
            .0
            .join(path.strip_prefix(&dir.0).expect("it is under it"));
        std::fs::write(to, holds).expect("it is written");
    }
    drop(s);
    let logs = bytes(&left.0);
    let has_log = |p: &PathBuf| p.to_string_lossy().ends_with("-wal") && !logs[p].1.is_empty();
    assert!(
        logs.keys().filter(|p| has_log(p)).count() >= 2,
        "logs lie there"
    );
    let seen = look(&left);
    assert_eq!(seen.of("robin").expect("it is there").chats, 2);
    let sam = Some("sam".to_owned());
    let here = Here {
        account: account(FIRST),
        login: "sam".to_owned(),
        met: sam,
    };
    assert_eq!(seen.accounts, [here]);
    drop(seen);
    assert!(bytes(&left.0) == logs, "the look changed something");
    open(&left, FIRST).expect("it opens");
    let s = store(&left);
    let first = s.sign_in("sam", &account(FIRST)).expect("they sign in");
    assert_eq!(meets(&s, &first).0.len(), 2);
}

// ---------------------------------------------------------- a stop, and the log

/// Where the opening ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// It is noted, and nothing else.
    Noted,
    FoundEmpty,
    Marked,
    Given,
    UsesCounted,
}

/// An opening that ended at `end`, for an account that has an empty file, or
/// was never met.
fn ended_at(end: End, is_met: bool) -> TestDir {
    let dir = left(|s| {
        if is_met {
            s.sign_in("sam", &account(FIRST)).expect("they sign in");
        }
    });
    let s = store(&dir);
    let stop = || panic!("the test ends the opening here");
    let theirs = s.person(&Owner::new(key_of("robin"), "robin"));
    let theirs = theirs.expect("it opens");
    let own = is_met.then(|| {
        let own = s.sign_in("sam", &account(FIRST)).expect("they sign in");
        s.person(&own).expect("it opens")
    });
    match (end, &own) {
        (End::Marked, _) => theirs.points.marked.set(stop),
        (End::UsesCounted, _) => theirs.points.uses_counted.set(stop),
        (End::FoundEmpty, Some(own)) => own.points.found_empty.set(stop),
        (End::Given, Some(own)) => own.points.given.set(stop),
        // The files lock of the own file is held by somebody for ever.
        (End::Noted, Some(own)) => {
            let held = own.lock_files().expect("it is free");
            assert_eq!(
                s.given_by_hand("robin", &account(FIRST)),
                Err(StoreFail::Busy)
            );
            drop(held);
            return dir;
        }
        _ => unreachable!("no such stop for an account that was never met"),
    }
    let taker = Arc::clone(&s);
    let ended = std::thread::spawn(move || taker.given_by_hand("robin", &account(FIRST)));
    assert!(ended.join().is_err(), "{end:?}: it ended on the way");
    dir
}

/// Wherever it stops, the file is in the hands of one or as it was before,
/// and what comes next, the command again or a start and a sign-in, ends it.
/// The log has its line once in each case.
#[test]
fn a_stop_leaves_the_file_to_nobody_else_and_what_comes_next_ends_it() {
    let met = [
        End::Noted,
        End::FoundEmpty,
        End::Marked,
        End::Given,
        End::UsesCounted,
    ];
    let all = met.into_iter().map(|end| (end, true));
    for (end, is_met) in all.chain([(End::Marked, false)]) {
        for is_again in [true, false] {
            eprintln!("{end:?}, met {is_met}, again {is_again}");
            let dir = ended_at(end, is_met);
            let is_free = matches!(end, End::Noted | End::FoundEmpty);
            if is_again {
                let done = open(&dir, FIRST);
                let is_over = matches!(end, End::Given | End::UsesCounted);
                let want = if is_over {
                    Err(No::Already)
                } else {
                    Ok(vec![])
                };
                assert_eq!(done, want);
            } else if is_free {
                // Nothing has happened: no line, and nobody has it.
                let s = store(&dir);
                assert_eq!(said_by_hand(&s), Vec::<String>::new());
                let known = s.known("robin", Some(&account(FIRST))).expect("it reads");
                assert!(known.earlier.is_some() && !known.is_theirs);
                assert_eq!(look_at_opened(&dir, s), 0);
                continue;
            } else if is_met && end == End::Marked {
                // Their next sign-in gets it, by the file's own word.
                let s = store(&dir);
                let known = s.known("sam", Some(&account(FIRST))).expect("it reads");
                assert!(known.is_theirs);
                let earlier = known.earlier.expect("it is there");
                s.take_over(&earlier, "sam", &account(FIRST))
                    .expect("it is decided")
                    .expect("it is theirs");
            }
            is_the_firsts_alone(&dir);
            let s = store(&dir);
            assert_eq!(said_by_hand(&s), [LINE]);
            assert_eq!(said_by_hand(&s), Vec::<String>::new());
        }
    }
}

/// How many were opened by hand, once `s` is stopped.
fn look_at_opened(dir: &TestDir, s: Arc<SqliteStore>) -> usize {
    drop(s);
    look(dir).opened.len()
}

/// The next start says it once and names nobody. Who and when stands in the
/// store, and stays there.
#[test]
fn the_log_says_once_that_a_file_was_opened_by_hand() {
    let dir = left(|_| {});
    assert_eq!(said_by_hand(&store(&dir)), Vec::<String>::new());
    open(&dir, FIRST).expect("it opens");
    for want in [&[LINE][..], &[], &[]] {
        assert_eq!(said_by_hand(&store(&dir)), want);
    }
    let opened = look(&dir).opened;
    assert_eq!(opened, [("robin".to_owned(), account(FIRST), NOW)]);
}
