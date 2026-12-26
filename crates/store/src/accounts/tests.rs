//! Whose file is whose, against the harms of a login that changes hands:
//! the next one to have it must never meet what the one before left, and the
//! one before must not lose it. The accounts here have nothing to do with
//! the logins, and two people have the login `robin`, one after the other.

use std::sync::mpsc::{Receiver, channel};

use obeya_port::store::{
    ChatKind, Chats as _, Known, Ledger as _, LineData, Lines as _, Shared as _, Speaker, Use,
};

use super::*;
use crate::copy::tests::TestDir;
use crate::shared::SHARED_STEPS;

/// The longest a test waits for another thread.
const LIMIT: Duration = Duration::from_secs(30);

pub(super) fn account(id: &str) -> Account {
    Account::read("code.example", id).expect("it is an account")
}

/// The person who had the login `robin` first, and the one who has it next.
pub(super) const FIRST: &str = "7001";
pub(super) const NEXT: &str = "9002";

pub(super) fn store(dir: &TestDir) -> Arc<SqliteStore> {
    Arc::new(SqliteStore::open(&dir.0, || 100).expect("the store opens"))
}

/// A chat, a line, a watch row, an own command and a shared one of `o`.
pub(super) fn fill(s: &SqliteStore, o: &Owner, cid: &str) {
    s.make_chat(o, "acme", cid, ChatKind::Wizard, None, None, 5)
        .expect("a chat can be made")
        .expect("the chat is made");
    s.append(
        o,
        cid,
        6,
        Speaker::Person,
        "mine alone",
        LineData::default(),
    )
    .expect("a line is kept");
    s.watch(o, "acme", 431, cid).expect("a watch row is kept");
    s.save_command(o, "acme", &own_command("check"), 7)
        .expect("an own command is kept");
    s.share_command("acme", "check", o, Some("Check it."), 7)
        .expect("a command is shared");
}

fn own_command(name: &str) -> Command {
    Command {
        name: name.to_owned(),
        text: "Check it.".to_owned(),
        by: None,
        cid: None,
        shared: false,
        builtin: false,
    }
}

/// What `o` meets: chats, watched tickets, own commands and how many
/// commands somebody else shared.
pub(super) fn meets(s: &SqliteStore, o: &Owner) -> (Vec<String>, Vec<u64>, usize, usize) {
    let chats = s.chats(o, "acme").expect("the chats read");
    let watched = s.watched(o, "acme").expect("the watch rows read");
    let own = s.commands(o, "acme").expect("the commands read");
    let others = s.others_commands(o, "acme").expect("the others' read");
    (
        chats.into_iter().map(|c| c.cid).collect(),
        watched.into_iter().collect(),
        own.len(),
        others.len(),
    )
}

pub(super) const CID: &str = "aaaaaaaab";
pub(super) const NEW_CID: &str = "aaaaaaaac";

/// Everything of the shared file, as rows.
pub(super) fn shared_rows(s: &SqliteStore) -> Vec<String> {
    let db = lock(&s.shared);
    let mut out = Vec::new();
    for table in ["people", "watch", "commands", "given_up"] {
        let mut q = db.prepare(&format!("SELECT * FROM {table}")).expect(table);
        let n = q.column_count();
        let mut rows = q.query([]).expect(table);
        while let Some(r) = rows.next().expect(table) {
            let row: Vec<String> = (0..n)
                .map(|c| format!("{:?}", r.get_ref(c).expect(table)))
                .collect();
            out.push(format!("{table} {row:?}"));
        }
    }
    out.sort();
    out
}

fn spawn<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx
}

fn hold(point: &Pause) -> (Receiver<()>, std::sync::mpsc::Sender<()>) {
    let (here, is_here) = channel();
    let (go, may_go) = channel();
    point.set(move || {
        here.send(()).expect("the test is waiting");
        may_go.recv_timeout(LIMIT).expect("the call is let go on");
    });
    (is_here, go)
}

// ------------------------------------------------ a login that changes hands

#[test]
fn the_next_one_with_a_login_meets_nothing_of_the_one_before() {
    let dir = TestDir::new();
    let s = store(&dir);
    let first = s
        .sign_in("Robin", &account(FIRST))
        .expect("the first signs in");
    fill(&s, &first, CID);
    // The first has not been back: their file still shows `robin`.
    let next = s
        .sign_in("robin", &account(NEXT))
        .expect("the next signs in");
    assert_ne!(first, next);
    assert_eq!(meets(&s, &next), (vec![], vec![], 0, 1));
    assert_eq!(meets(&s, &first), (vec![CID.to_owned()], vec![431], 1, 0));
    // Each stops sharing their own command alone.
    s.share_command("acme", "check", &next, Some("The next one's."), 8)
        .expect("the next shares one of the same name");
    s.share_command("acme", "check", &next, None, 9)
        .expect("and no longer");
    let kept = s.shared_commands("acme").expect("the shared ones read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].text, "Check it.");
    // The same after a start.
    drop(s);
    let s = store(&dir);
    let next = s
        .sign_in("robin", &account(NEXT))
        .expect("the next signs in");
    assert_eq!(meets(&s, &next), (vec![], vec![], 0, 1));
}

#[test]
fn a_person_with_a_new_login_meets_all_that_is_theirs() {
    let dir = TestDir::new();
    let s = store(&dir);
    let first = s
        .sign_in("robin", &account(FIRST))
        .expect("the first signs in");
    fill(&s, &first, CID);
    let now = s
        .sign_in("Kim", &account(FIRST))
        .expect("under a new login");
    assert_eq!(first, now);
    assert_eq!(now.login(), "kim");
    assert_eq!(meets(&s, &now), (vec![CID.to_owned()], vec![431], 1, 0));
    let shared = s.shared_commands("acme").expect("the shared ones read");
    assert_eq!(shared[0].by.as_deref(), Some("kim"));
    let own = s.commands(&now, "acme").expect("the own ones read");
    assert_eq!(own[0].by.as_deref(), Some("kim"));
    assert_eq!(
        s.people()
            .expect("the people read")
            .iter()
            .map(Owner::login)
            .collect::<Vec<_>>(),
        ["kim"]
    );
}

#[test]
fn an_account_is_its_host_and_its_id_together() {
    let dir = TestDir::new();
    let s = store(&dir);
    let here = s.sign_in("robin", &account(FIRST)).expect("one signs in");
    fill(&s, &here, CID);
    let there = Account::read("forge.example", FIRST).expect("it is an account");
    let there = s.sign_in("robin", &there).expect("another signs in");
    assert_ne!(here, there);
    assert_eq!(meets(&s, &there), (vec![], vec![], 0, 1));
    // The store itself keeps the pair to one file.
    let twice = lock(&s.shared).execute(
        "INSERT INTO people (key, login, seen, host, account) VALUES ('k', 'x', 1, 'code.example', ?1)",
        [FIRST],
    );
    assert!(twice.is_err(), "one account has one file");
}

/// With no account named, a login opens no file that belongs to one: not by
/// its key, and not by the login it shows.
#[test]
fn a_login_alone_opens_no_file_of_an_account() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = s.owner("robin").expect("a login opens its file");
    fill(&s, &old, CID);
    let taken = s.take_over(&old, "robin", &account(FIRST));
    assert_eq!(taken, Ok(Some(old.clone())));
    assert_eq!(s.owner("Robin"), Err(StoreFail::Unreadable));
    s.sign_in("kim", &account(FIRST))
        .expect("under a new login");
    assert_eq!(s.owner("robin"), Err(StoreFail::Unreadable), "by its key");
    assert_eq!(s.owner("kim"), Err(StoreFail::Unreadable), "by its login");
    assert!(s.known("robin", None).expect("it reads").is_numbered);
    assert!(s.known("kim", None).expect("it reads").is_numbered);
    assert!(s.owner("sam").is_ok());
}

#[test]
fn a_sign_in_never_opens_a_file_that_belongs_to_no_account() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = s.owner("robin").expect("a login opens its file");
    fill(&s, &old, CID);
    let rows = shared_rows(&s);
    let a = account(NEXT);
    let known = s.known("robin", Some(&a)).expect("it reads");
    assert_eq!(
        known,
        Known {
            own: None,
            is_own_empty: false,
            earlier: Some(old.clone()),
            is_theirs: false,
            is_numbered: false
        }
    );
    assert_eq!(shared_rows(&s), rows, "asking changes nothing");
    let next = s.sign_in("robin", &a).expect("the next signs in");
    assert_ne!(next, old);
    assert_eq!(meets(&s, &next), (vec![], vec![], 0, 1));
    let known = s.known("robin", Some(&a)).expect("it reads");
    assert_eq!(known.own, Some(next));
    assert!(known.is_own_empty);
    assert_eq!(known.earlier, Some(old));
}

// ---------------------------------------------------------- the take-over

#[test]
fn an_earlier_file_is_taken_over_once_and_for_good() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = s.owner("robin").expect("a login opens its file");
    fill(&s, &old, CID);
    let taken = s.take_over(&old, "Robin", &account(FIRST));
    assert_eq!(taken, Ok(Some(old.clone())));
    let mine = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    assert_eq!(meets(&s, &mine), (vec![CID.to_owned()], vec![431], 1, 0));
    let rows = shared_rows(&s);
    for a in [NEXT, FIRST] {
        assert_eq!(s.take_over(&old, "robin", &account(a)), Ok(None), "{a}");
    }
    assert_eq!(shared_rows(&s), rows, "nothing changed");
    let next = s
        .sign_in("robin", &account(NEXT))
        .expect("the next signs in");
    assert_eq!(meets(&s, &next), (vec![], vec![], 0, 1));
}

#[test]
fn a_file_that_does_not_go_by_the_login_is_not_taken_over() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = s.owner("robin").expect("a login opens its file");
    fill(&s, &old, CID);
    let rows = shared_rows(&s);
    assert_eq!(s.take_over(&old, "kim", &account(NEXT)), Ok(None));
    let nobody = Owner::new(key_of("sam"), "sam");
    assert_eq!(s.take_over(&nobody, "sam", &account(NEXT)), Ok(None));
    assert_eq!(shared_rows(&s), rows, "nothing changed");
}

/// Two take over one file at once, in two processes' stores: one has it.
#[test]
fn of_two_take_overs_at_once_one_has_the_file() {
    for round in 0..20 {
        let dir = TestDir::new();
        let (a, b) = (store(&dir), store(&dir));
        let old = a.owner("robin").expect("a login opens its file");
        fill(&a, &old, CID);
        // One of them has an empty file of their own.
        b.sign_in("robin", &account(NEXT))
            .expect("the next signs in");
        let gate = Arc::new(std::sync::Barrier::new(2));
        let both = [(a, FIRST), (Arc::clone(&b), NEXT)].map(|(s, id)| {
            let (gate, old) = (Arc::clone(&gate), old.clone());
            spawn(move || {
                gate.wait();
                s.take_over(&old, "robin", &account(id))
            })
        });
        let said = both.map(|r| r.recv_timeout(LIMIT).expect("it answers"));
        let had = said.iter().filter(|r| matches!(r, Ok(Some(_)))).count();
        assert_eq!(had, 1, "{round}: {said:?}");
        assert!(said.contains(&Ok(None)), "{round}: {said:?}");
        let ids = [FIRST, NEXT].map(|id| {
            let mine = b.sign_in("robin", &account(id)).expect("they sign in");
            meets(&b, &mine).0.len()
        });
        assert_eq!(
            ids,
            if matches!(said[0], Ok(Some(_))) {
                [1, 0]
            } else {
                [0, 1]
            },
            "{round}"
        );
    }
}

/// The account's own file, with nothing in it but what does not fill it.
pub(super) fn with_an_empty_file(s: &SqliteStore) -> (Owner, Owner) {
    let old = s.owner("robin").expect("a login opens its file");
    fill(s, &old, CID);
    s.used(&old, Use::Message, 3, 90).expect("a use is counted");
    let own = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    s.used(&own, Use::Message, 4, 95).expect("a use is counted");
    s.used(&own, Use::Tokens, 50, 95).expect("a use is counted");
    s.set_toured(&own, Some(95)).expect("the tour is marked");
    s.opened(&own, "acme", 12, 95).expect("a ticket is opened");
    s.set_anchors(&own, "acme", &obeya_port::store::Anchors::default())
        .expect("the anchors are set");
    (old, own)
}

fn used(s: &SqliteStore, o: &Owner) -> (u64, u64) {
    let of = |what| s.uses_since(o, what, 0).expect("the uses are counted");
    (of(Use::Message), of(Use::Tokens))
}

#[test]
fn an_empty_file_is_given_up_and_its_uses_count_on() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let taken = s.take_over(&old, "robin", &account(FIRST));
    assert_eq!(taken, Ok(Some(old.clone())));
    assert_eq!(used(&s, &old), (7, 50), "the limits are not set back");
    let again = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    assert_eq!(again, old);
    assert_eq!(used(&s, &old), (7, 50), "and nothing is counted twice");
    // Whoever still holds the empty file keeps nothing there.
    refuses_everything(&s, &own);
    drop(s);
    let s = store(&dir);
    refuses_everything(&s, &own);
    assert_eq!(meets(&s, &old).0, [CID]);
}

/// Nothing is kept under `own`, a file that was given up, and nothing says
/// it was.
fn refuses_everything(s: &SqliteStore, own: &Owner) {
    let made = s.make_chat(own, "acme", NEW_CID, ChatKind::Wizard, None, None, 9);
    assert!(made.is_err(), "a chat");
    let c = own_command("late");
    assert!(s.save_command(own, "acme", &c, 9).is_err(), "a command");
    assert!(s.watch(own, "acme", 9, NEW_CID).is_err(), "a watch row");
    let shared = s.share_command("acme", "late", own, Some("Late."), 9);
    assert!(shared.is_err(), "a shared command");
    let shared = s.shared_commands("acme").expect("they read");
    assert!(shared.iter().all(|c| c.name != "late"));
    assert!(!is_watched(s), "no watch row is left");
    assert_eq!(s.owner_of(own.key()), Ok(None), "it is nobody's");
}

fn is_watched(s: &SqliteStore) -> bool {
    !s.watchers("acme", 9)
        .expect("the watch rows read")
        .is_empty()
}

#[test]
fn a_file_that_holds_something_is_not_given_up() {
    type Fill = fn(&SqliteStore, &Owner);
    let ways: [(&str, Fill); 4] = [
        ("a chat", |s, o| {
            s.make_chat(o, "acme", NEW_CID, ChatKind::Wizard, None, None, 9)
                .expect("a chat can be made")
                .expect("the chat is made");
        }),
        ("an own command", |s, o| {
            s.save_command(o, "acme", &own_command("mine"), 9)
                .expect("it is kept");
        }),
        ("a shared command", |s, o| {
            s.share_command("acme", "mine", o, Some("Mine."), 9)
                .expect("it is shared");
        }),
        ("a watch row", |s, o| {
            s.watch(o, "acme", 9, NEW_CID).expect("it is kept");
        }),
    ];
    for (what, fill) in ways {
        let dir = TestDir::new();
        let s = store(&dir);
        let (old, own) = with_an_empty_file(&s);
        fill(&s, &own);
        let known = s.known("robin", Some(&account(FIRST))).expect("it reads");
        assert!(!known.is_own_empty, "{what}");
        let rows = shared_rows(&s);
        let taken = s.take_over(&old, "robin", &account(FIRST));
        assert_eq!(taken, Ok(None), "{what}");
        assert_eq!(shared_rows(&s), rows, "{what}: nothing changed");
        assert_eq!(used(&s, &own), (4, 50), "{what}");
        assert_eq!(used(&s, &old), (3, 0), "{what}");
        s.append(&old, CID, 9, Speaker::Person, "still", LineData::default())
            .expect("the earlier file takes writes");
        s.used(&own, Use::Message, 1, 96)
            .expect("the own file takes writes");
    }
}

// ------------------------------------------ a write at that very moment

/// Written while the take-over holds the empty file: it waits, and is then
/// refused, never kept in a file nobody opens again.
#[test]
fn a_first_chat_that_waited_for_a_take_over_is_refused() {
    let dir = TestDir::new();
    let s = store(&dir);
    let other = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let p = s.person(&own).expect("the own file opens");
    let theirs = other.person(&own).expect("another process has it open");
    let (is_here, go) = hold(&p.points.found_empty);
    let (taker, earlier) = (Arc::clone(&s), old.clone());
    let taken = spawn(move || taker.take_over(&earlier, "robin", &account(FIRST)));
    is_here.recv_timeout(LIMIT).expect("the file is held");
    let first = {
        let p = Arc::clone(&p);
        spawn(move || p.make_chat("acme", NEW_CID, ChatKind::Wizard, None, None, 9))
    };
    let elsewhere = {
        let p = Arc::clone(&theirs);
        spawn(move || p.make_chat("acme", NEW_CID, ChatKind::Wizard, None, None, 9))
    };
    let upload = {
        let p = Arc::clone(&theirs);
        spawn(move || p.add_file(NEW_CID, "f1", "a.txt", "text/plain", b"abc", 9))
    };
    let none = first.recv_timeout(Duration::from_millis(200));
    assert!(none.is_err(), "the chat waits");
    go.send(()).expect("the take-over is waiting");
    let taken = taken.recv_timeout(LIMIT).expect("it answers");
    assert_eq!(taken, Ok(Some(old)));
    for (what, chat) in [("here", first), ("elsewhere", elsewhere)] {
        let chat = chat.recv_timeout(LIMIT).expect("it answers");
        assert!(chat.is_err(), "{what}: the chat is refused, not lost");
    }
    let upload = upload.recv_timeout(LIMIT).expect("it answers");
    assert!(upload.is_err(), "the upload is refused");
    assert!(!p.files.join("f1").exists(), "and leaves no bytes");
}

/// Whoever changes the files of the empty file is let finish first.
#[test]
fn a_take_over_waits_for_the_files_lock_of_the_empty_file() {
    let dir = TestDir::new();
    let (s, other) = (store(&dir), store(&dir));
    let (old, own) = with_an_empty_file(&s);
    let p = s.person(&own).expect("the own file opens");
    let theirs = other.person(&own).expect("another process has it open");
    let held = theirs.lock_files().expect("the files lock is taken");
    let rows = shared_rows(&s);
    *p.points.files_wait.lock().expect("the point") = Some(Duration::from_millis(50));
    let taken = s.take_over(&old, "robin", &account(FIRST));
    assert_eq!(taken, Err(StoreFail::Busy));
    assert_eq!(shared_rows(&s), rows, "nothing changed");
    drop(held);
    let taken = s.take_over(&old, "robin", &account(FIRST));
    assert_eq!(taken, Ok(Some(old)));
}

/// The first chat was quicker than the take-over's look: it is kept, and the
/// file is not given up.
#[test]
fn a_first_chat_that_was_quicker_is_kept() {
    let dir = TestDir::new();
    let (s, other) = (store(&dir), store(&dir));
    let (old, own) = with_an_empty_file(&s);
    s.person(&own).expect("the own file is open here");
    other
        .make_chat(&own, "acme", NEW_CID, ChatKind::Wizard, None, None, 9)
        .expect("a chat can be made")
        .expect("the chat is made");
    assert_eq!(s.take_over(&old, "robin", &account(FIRST)), Ok(None));
    let own = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    assert_eq!(meets(&s, &own).0, [NEW_CID]);
}

/// Something shared or watched between the look and the decision counts too.
#[test]
fn a_watch_row_that_came_after_the_look_stops_the_take_over() {
    let dir = TestDir::new();
    let (s, other) = (store(&dir), store(&dir));
    let (old, own) = with_an_empty_file(&s);
    let p = s.person(&own).expect("the own file opens");
    let watcher = own.clone();
    other.person(&own).expect("another process has it open");
    p.points.found_empty.set(move || {
        other
            .watch(&watcher, "acme", 9, NEW_CID)
            .expect("the watch row is kept");
    });
    assert_eq!(s.take_over(&old, "robin", &account(FIRST)), Ok(None));
    assert!(is_watched(&s));
    assert_eq!(used(&s, &own), (4, 50), "the own file stands");
    s.used(&own, Use::Message, 1, 96).expect("and takes writes");
}

// ------------------------------------------------- a stop on the way

#[derive(Clone, Copy, Debug)]
enum End {
    /// The own file is held, and nothing is decided.
    BeforeTheDecision,
    /// The shared file has decided, and the own file is not closed.
    AfterIt,
    /// The uses are counted in the earlier file, and the own one still has
    /// them.
    WithTheUsesCounted,
}

/// A take-over that ends at `end`, and the store as the next start opens it.
fn ended_at(dir: &TestDir, end: End) -> (Arc<SqliteStore>, Owner, Owner) {
    let s = store(dir);
    let (old, own) = with_an_empty_file(&s);
    let theirs = s.person(&old).expect("the earlier file opens");
    let mine = s.person(&own).expect("the own file opens");
    match end {
        End::BeforeTheDecision => &mine.points.found_empty,
        End::AfterIt => &mine.points.given,
        End::WithTheUsesCounted => &theirs.points.uses_counted,
    }
    .set(|| panic!("the test ends the take-over here"));
    let (taker, earlier) = (Arc::clone(&s), old.clone());
    let ended = std::thread::spawn(move || taker.take_over(&earlier, "robin", &account(FIRST)));
    assert!(ended.join().is_err(), "{end:?}: it ended on the way");
    drop((theirs, mine, s));
    (store(dir), old, own)
}

#[test]
fn a_take_over_that_ended_before_its_decision_changed_nothing() {
    let dir = TestDir::new();
    let (s, old, own) = ended_at(&dir, End::BeforeTheDecision);
    let known = s.known("robin", Some(&account(FIRST))).expect("it reads");
    assert_eq!(known.own, Some(own.clone()));
    assert!(known.is_own_empty);
    assert_eq!(known.earlier, Some(old.clone()));
    let mine = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    assert_eq!(mine, own);
    assert_eq!((used(&s, &old), used(&s, &own)), ((3, 0), (4, 50)));
    s.used(&own, Use::Message, 1, 96)
        .expect("the own file takes writes");
    let taken = s.take_over(&old, "robin", &account(FIRST));
    assert_eq!(taken, Ok(Some(old.clone())), "and it can be made again");
    assert_eq!(used(&s, &old), (8, 50));
}

#[test]
fn a_take_over_that_ended_after_its_decision_is_finished_by_the_next_sign_in() {
    for end in [End::AfterIt, End::WithTheUsesCounted] {
        let dir = TestDir::new();
        let (s, old, own) = ended_at(&dir, end);
        let known = s.known("robin", Some(&account(FIRST))).expect("it reads");
        assert_eq!(known.own, Some(old.clone()), "{end:?}");
        assert_eq!(known.earlier, None, "{end:?}");
        let mine = s.sign_in("robin", &account(FIRST)).expect("they sign in");
        assert_eq!(mine, old, "{end:?}");
        assert_eq!(meets(&s, &mine).0, [CID], "{end:?}");
        assert_eq!(used(&s, &mine), (7, 50), "{end:?}: each use counts once");
        s.sign_in("robin", &account(FIRST))
            .expect("they sign in again");
        assert_eq!(used(&s, &mine), (7, 50), "{end:?}: each use counts once");
        refuses_everything(&s, &own);
    }
}

/// The shared file fails as it decides: nothing changed, and the own file
/// goes on.
#[test]
fn a_take_over_whose_decision_fails_changes_nothing() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let rows = shared_rows(&s);
    lock(&s.shared)
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE UPDATE ON people WHEN NEW.account IS NOT NULL
             BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .expect("the trigger is made");
    let taken = s.take_over(&old, "robin", &account(FIRST));
    assert_eq!(taken, Err(StoreFail::Unwritable));
    assert_eq!(shared_rows(&s), rows);
    s.used(&own, Use::Message, 1, 96)
        .expect("the own file takes writes");
    assert_eq!((used(&s, &old), used(&s, &own)), ((3, 0), (5, 50)));
}

// ------------------------------------------- the store from before accounts

/// The store of an Obeya that keeps no accounts, with the files of robin and
/// kim.
fn old_store(rows: &[(&str, &str, i64)]) -> TestDir {
    let dir = TestDir::new();
    let db = open(&dir.0.join("obeya.db"), &SHARED_STEPS[..1], |_, _| Ok(()))
        .expect("the older store opens");
    for login in ["robin", "kim"] {
        db.execute(
            "INSERT INTO people (key, login, seen) VALUES (?1, ?2, 5)",
            [key_of(login), login.to_owned()],
        )
        .expect("a person is kept");
    }
    for (by, text, at) in rows {
        db.execute(
            "INSERT INTO commands (factory, name, text, by, at) VALUES ('acme', 'check', ?1, ?2, ?3)",
            params![text, by, at],
        )
        .expect("a command is kept");
    }
    dir
}

#[test]
fn a_store_from_before_accounts_keeps_each_command_with_its_authors_file() {
    let dir = old_store(&[
        ("robin", "robin's", 1),
        ("Kim", "kim's older", 2),
        ("kim", "kim's newer", 3),
    ]);
    let s = store(&dir);
    let texts = |o: &Owner| -> Vec<String> {
        let of = s.others_commands(o, "acme").expect("they read");
        of.into_iter().map(|c| c.text).collect()
    };
    let (robin, kim) = (
        s.owner("robin").expect("robin's file"),
        s.owner("kim").expect("kim's file"),
    );
    assert_eq!(texts(&robin), ["kim's newer"]);
    assert_eq!(texts(&kim), ["robin's"]);
    // Taken over under the account, it stays theirs under a new login.
    s.take_over(&robin, "robin", &account(FIRST))
        .expect("it is decided")
        .expect("it is taken over");
    let robin = s
        .sign_in("sam", &account(FIRST))
        .expect("under a new login");
    assert_eq!(texts(&robin), ["kim's newer"]);
    s.share_command("acme", "check", &robin, None, 9)
        .expect("robin's is no longer shared");
    assert_eq!(texts(&kim), Vec::<String>::new());
}

/// The way back leaves no account in the shared file, but files that have
/// one, and one that was given up. Raised again, a person's own file takes
/// what they write.
#[test]
fn a_store_that_went_back_and_forth_shuts_nobody_out() {
    let dir = old_store(&[]);
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    s.take_over(&old, "robin", &account(FIRST))
        .expect("it is decided")
        .expect("it is taken over");
    let next = s
        .sign_in("robin", &account(NEXT))
        .expect("the next signs in");
    s.make_chat(&next, "acme", NEW_CID, ChatKind::Wizard, None, None, 9)
        .expect("a chat can be made")
        .expect("the chat is made");
    drop(s);
    let live = dir.0.join("obeya.db");
    for end in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(dir.0.join(format!("obeya.db{end}")));
    }
    std::fs::rename(dir.0.join("obeya.db.before-2"), live).expect("the copy is back");
    let s = store(&dir);
    let known = s.known("robin", Some(&account(FIRST))).expect("it reads");
    assert_eq!((known.own, known.earlier), (None, Some(old.clone())));
    let again = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    assert_eq!(again, own);
    s.make_chat(&again, "acme", "aaaaaaaad", ChatKind::Wizard, None, None, 9)
        .expect("their own file takes writes")
        .expect("the chat is made");
    let next = s
        .sign_in("robin", &account(NEXT))
        .expect("the next signs in");
    assert_eq!(
        meets(&s, &next).0,
        [NEW_CID],
        "what was made since is there"
    );
}

// ------------------------------------------------- the login first met

/// Whether something stands against `login`'s earlier file for `id`.
fn is_met_elsewhere(s: &SqliteStore, login: &str, id: &str) -> bool {
    let against = s.against(login, Some(&account(id)));
    against.expect("the store says it").is_met_elsewhere
}

/// Whoever took a login later is not made its first holder by any number of
/// sign-ins with it, and whoever comes back to their first is.
#[test]
fn the_login_an_account_was_first_met_under_never_changes() {
    let dir = TestDir::new();
    let s = store(&dir);
    assert!(!is_met_elsewhere(&s, "robin", FIRST), "not here yet");
    assert_eq!(s.against("robin", None), Ok(Against::default()));
    s.sign_in("Robin", &account(FIRST)).expect("it is in");
    s.sign_in("sam", &account(NEXT)).expect("it is in");
    for _ in 0..2 {
        s.sign_in("robin", &account(NEXT)).expect("it is in");
        s.sign_in("other", &account(FIRST)).expect("it is in");
        assert!(is_met_elsewhere(&s, "robin", NEXT));
        assert!(is_met_elsewhere(&s, "other", FIRST));
    }
    drop(s);
    let s = store(&dir);
    assert!(is_met_elsewhere(&s, "robin", NEXT), "after a start too");
    assert!(!is_met_elsewhere(&s, "sam", NEXT));
    // As with the files, letters are one in any case.
    assert!(!is_met_elsewhere(&s, "ROBIN", FIRST));
}

/// The row of a file that is taken over is another one than the account had.
#[test]
fn a_take_over_keeps_the_login_first_met() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = s.owner("robin").expect("the login has a file");
    fill(&s, &old, CID);
    let first = account(FIRST);
    s.sign_in("robin", &first).expect("an empty file is made");
    assert!(
        s.take_over(&old, "robin", &first)
            .expect("it goes")
            .is_some()
    );
    s.sign_in("sam", &first).expect("it is in");
    assert!(is_met_elsewhere(&s, "sam", FIRST));
    assert!(!is_met_elsewhere(&s, "robin", FIRST));
    // One that had no row is met by the login of the file it got.
    let old = s.owner("kim").expect("the login has a file");
    fill(&s, &old, NEW_CID);
    let next = account(NEXT);
    assert!(s.take_over(&old, "kim", &next).expect("it goes").is_some());
    s.sign_in("robin", &next).expect("it is in");
    assert!(is_met_elsewhere(&s, "robin", NEXT));
    assert!(!is_met_elsewhere(&s, "kim", NEXT));
}

/// Of two sign-ins at the same moment one is first, and stays it.
#[test]
fn of_two_logins_at_once_one_is_the_first() {
    for _ in 0..20 {
        let dir = TestDir::new();
        let s = store(&dir);
        let both: Vec<_> = ["robin", "sam"]
            .map(|login| {
                let s = Arc::clone(&s);
                spawn(move || s.sign_in_now(login, &account(FIRST)))
            })
            .into();
        for one in both {
            let got = one.recv_timeout(LIMIT).expect("it ends");
            got.expect("it is in");
        }
        let elsewhere = |s: &SqliteStore| ["robin", "sam"].map(|l| is_met_elsewhere(s, l, FIRST));
        let was = elsewhere(&s);
        assert_ne!(was[0], was[1]);
        s.sign_in("robin", &account(FIRST)).expect("it is in");
        s.sign_in("sam", &account(FIRST)).expect("it is in");
        assert_eq!(elsewhere(&s), was);
    }
}

/// The day and the row of the first account are written together or not at
/// all, whether it gets a file of its own or an earlier one.
#[test]
fn a_cut_between_the_day_and_the_row_leaves_neither() {
    for is_taken_over in [false, true] {
        let dir = TestDir::new();
        let s = store(&dir);
        let old = s.owner("robin").expect("the login has a file");
        fill(&s, &old, CID);
        let count = |table: &str| -> i64 {
            let sql = format!("SELECT count(*) FROM {table}");
            read_shared(&s.shared, |db| db.query_row(&sql, [], |r| r.get(0))).expect("it reads")
        };
        let first_comes = || match is_taken_over {
            true => s.take_over(&old, "robin", &account(FIRST)).map(drop),
            false => s.sign_in("robin", &account(FIRST)).map(drop),
        };
        let sql = |sql: &str| lock(&s.shared).execute_batch(sql).expect("it is done");
        sql(
            "CREATE TRIGGER cut_1 AFTER INSERT ON people BEGIN SELECT RAISE(ABORT, 'cut'); END;
             CREATE TRIGGER cut_2 AFTER UPDATE ON people BEGIN SELECT RAISE(ABORT, 'cut'); END;",
        );
        first_comes().expect_err("the row is not written");
        let accounts = "people WHERE account IS NOT NULL";
        assert_eq!((count("begun"), count(accounts)), (0, 0));
        sql("DROP TRIGGER cut_1; DROP TRIGGER cut_2;");
        first_comes().expect("it is in");
        assert_eq!((count("begun"), count(accounts)), (1, 1));
    }
}

// ------------------------------------------- nobody waits for one file

/// Time enough, for a call that waits.
fn long() -> Instant {
    Instant::now() + LIMIT
}

/// What everybody's sign-in goes through asks nothing of a file that
/// somebody is at: it is done, or says at once that it is busy.
#[test]
fn a_file_in_use_keeps_nobody_in_the_common_step() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let (p, first) = (s.person(&own).expect("it opens"), account(FIRST));
    let before = s.known("robin", Some(&first)).expect("it reads");
    assert!(before.is_own_empty);
    let rows = shared_rows(&s);
    let (_all, held) = (ForAll::held(), p.conn.lock().expect("the file is in use"));
    assert_eq!(s.known_now("robin", Some(&first), &before), Ok(before));
    assert_eq!(s.take_over_now(&old, "robin", &first), Err(StoreFail::Busy));
    assert_eq!(shared_rows(&s), rows, "nothing has changed");
    assert_eq!(s.sign_in_now("robin", &first), Ok(own));
    assert!(s.sign_in_now("sam", &account(NEXT)).is_ok());
    drop(held);
    assert_eq!(s.take_over_now(&old, "robin", &first), Ok(Some(old)));
}

/// The files lock is held as long as an upload or a removal takes.
#[test]
fn a_take_over_at_once_does_not_wait_for_the_files_lock() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let p = s.person(&own).expect("it opens");
    let _files = p.lock_files().expect("the files are in use");
    let _all = ForAll::held();
    let taken = s.take_over_now(&old, "robin", &account(FIRST));
    assert_eq!(taken, Err(StoreFail::Busy));
}

/// Another process that writes the account's own file is not waited for
/// either.
#[test]
fn a_take_over_at_once_does_not_wait_for_another_process() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let path = dir.0.join("people").join(own.key()).with_extension("db");
    let other = Connection::open(path).expect("another process opens it");
    other
        .execute_batch("BEGIN IMMEDIATE")
        .expect("and writes in it");
    let since = Instant::now();
    let taken = s.take_over_now(&old, "robin", &account(FIRST));
    assert_eq!(taken, Err(StoreFail::Busy));
    assert!(since.elapsed() < OTHERS_WAIT / 2, "{:?}", since.elapsed());
    // The file waits for others as before, once that call is over.
    other.execute_batch("ROLLBACK").expect("it is done");
    let p = s.person(&own).expect("it is open");
    let wait: i64 = p
        .read(|db| db.query_row("PRAGMA busy_timeout", [], |r| r.get(0)))
        .expect("it reads");
    assert_eq!(wait, i64::try_from(OTHERS_WAIT.as_millis()).unwrap());
}

/// Where everybody would wait for one person's file, the call fails loudly.
#[test]
fn to_wait_for_a_file_in_the_common_step_is_a_fault() {
    type Call = fn(&SqliteStore, &Owner);
    let calls: [(&str, Call); 5] = [
        ("a read", |s, o| drop(s.chats(o, "acme"))),
        ("the hint", |s, _| {
            drop(s.known("robin", Some(&account(FIRST))))
        }),
        ("a wait", |s, o| {
            let p = s.person(o).unwrap();
            std::thread::scope(|all| {
                let held = p.conn.lock().unwrap();
                let waits = all.spawn(|| {
                    let _all = ForAll::held();
                    drop(p.conn_by(long()));
                });
                let r = waits.join();
                drop(held);
                r.unwrap();
            });
        }),
        ("the files lock", |s, o| {
            let p = s.person(o).unwrap();
            let _held = p.lock_files().unwrap();
            let _all = ForAll::held();
            drop(p.lock_files());
        }),
        ("the opening of a file", |s, _| {
            drop(s.person(&Owner::new(key_of("sam"), "sam")));
        }),
    ];
    for (what, call) in calls {
        let dir = TestDir::new();
        let s = store(&dir);
        let own = s.sign_in("robin", &account(FIRST)).expect("they sign in");
        call_outside(&s, &own);
        let all = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _all = (what != "a wait" && what != "the files lock").then(ForAll::held);
            call(&s, &own);
        }));
        assert!(all.is_err(), "{what}");
        assert!(!ForAll::is_held(), "{what}: the mark goes with its lock");
    }
}

/// The same calls work where nobody else waits.
fn call_outside(s: &SqliteStore, own: &Owner) {
    s.chats(own, "acme").expect("it reads");
    s.known("robin", Some(&account(FIRST))).expect("it reads");
}

/// A sign-in's own files are waited for until its time is over, and a wait
/// that ends before that is no failure.
#[test]
fn what_a_sign_in_needs_is_waited_for_until_its_time_is_over() {
    let dir = TestDir::new();
    let s = store(&dir);
    let own = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    let p = s.person(&own).expect("it opens");
    let ready = |until| s.ready("robin", Some(&account(FIRST)), None, until);
    std::thread::scope(|all| {
        let held = p.conn.lock().expect("the file is in use");
        assert_eq!(ready(Instant::now()), Err(StoreFail::Busy));
        let soon = Instant::now() + Duration::from_millis(50);
        assert_eq!(ready(soon), Err(StoreFail::Busy));
        let waits = all.spawn(|| ready(long()));
        std::thread::sleep(Duration::from_millis(50));
        assert!(!waits.is_finished());
        drop(held);
        let known = waits.join().unwrap().expect("it is ready");
        assert!(known.is_own_empty);
    });
}

/// One person's file that is long to open keeps no other person's calls.
#[test]
fn a_file_that_is_long_to_open_keeps_nobody_else() {
    let dir = TestDir::new();
    let s = store(&dir);
    let own = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    drop(s);
    let s = store(&dir);
    let path = dir.0.join("people").join(own.key()).with_extension("db");
    let other = Connection::open(path).expect("another process opens it");
    other
        .execute_batch("BEGIN IMMEDIATE")
        .expect("and writes in it");
    std::thread::scope(|all| {
        let opens = all.spawn(|| s.person(&own).map(drop));
        let began = long();
        while s.opening.lock().unwrap().is_empty() {
            assert!(Instant::now() < began, "it begins to open");
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(50));
        let since = Instant::now();
        assert!(s.sign_in("sam", &account(NEXT)).is_ok());
        assert!(since.elapsed() < OTHERS_WAIT / 2, "{:?}", since.elapsed());
        assert!(!opens.is_finished(), "it is still being opened");
        other.execute_batch("ROLLBACK").expect("it is done");
        assert_eq!(opens.join().unwrap(), Ok(()));
    });
    assert!(s.opening.lock().unwrap().is_empty());
}

/// Two that open one file at once hold one and the same.
#[test]
fn one_file_is_opened_once() {
    let dir = TestDir::new();
    let s = store(&dir);
    let own = s.owner("robin").expect("a login opens its file");
    let all: Vec<_> = std::thread::scope(|t| {
        let each: Vec<_> = (0..8).map(|_| t.spawn(|| s.person(&own))).collect();
        each.into_iter()
            .map(|p| p.join().unwrap().expect("it opens"))
            .collect()
    });
    assert!(all.iter().all(|p| Arc::ptr_eq(p, &all[0])));
    // One that was opened beside it is not kept instead.
    let late = s.file_of(&own).expect("it opens");
    let late = s.keep_open(late).expect("it is kept");
    assert!(Arc::ptr_eq(&late, &all[0]));
}

/// Between the two parts of a sign-in the account's file may have been given
/// up: what would take its mark off leaves it.
#[test]
fn the_mark_of_a_file_that_was_given_up_stays() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let p = s.person(&own).expect("it opens");
    s.take_over(&old, "robin", &account(FIRST))
        .expect("it is taken over")
        .expect("and theirs");
    s.taken_again(&p, long()).expect("it reads");
    let mark: i64 = p
        .read(|db| db.query_row("PRAGMA application_id", [], |r| r.get(0)))
        .expect("it reads");
    assert_eq!(mark, GIVEN_UP);
}

/// After the shared file was put back, a new account's file may be there
/// with the mark still on it, and no row that names it.
#[test]
fn a_new_file_that_was_there_before_takes_writes_after_a_sign_in() {
    let dir = TestDir::new();
    let s = store(&dir);
    let own = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    s.person(&own)
        .expect("it opens")
        .tidy(|db| db.pragma_update(None, "application_id", GIVEN_UP))
        .expect("it is marked");
    lock(&s.shared)
        .execute("DELETE FROM people", [])
        .expect("the row goes");
    drop(s);
    let s = store(&dir);
    let first = account(FIRST);
    let ready = |until| s.ready("robin", Some(&first), None, until);
    assert_eq!(ready(Instant::now()), Err(StoreFail::Busy));
    ready(long()).expect("it is ready");
    let mine = s.sign_in_now("robin", &first).expect("they sign in");
    assert_eq!(mine, own);
    fill(&s, &mine, CID);
}

/// The file of a login can have the mark too, once the shared file was put
/// back: whoever gets it writes in it from their first session on.
#[test]
fn an_earlier_file_that_was_there_before_takes_writes_once_it_is_given() {
    let dir = TestDir::new();
    let s = store(&dir);
    let earlier = s.owner("robin").expect("they are known");
    s.person(&earlier)
        .expect("it opens")
        .tidy(|db| db.pragma_update(None, "application_id", GIVEN_UP))
        .expect("it is marked");
    let first = account(FIRST);
    s.ready("robin", Some(&first), Some(&earlier), long())
        .expect("it is ready");
    let mine = s.take_over_now(&earlier, "robin", &first);
    let mine = mine.expect("it is decided").expect("it is theirs");
    fill(&s, &mine, CID);
}

// ------------------------------------- what another process may have kept

/// A stop between the decision and the mark, and another process that has
/// the given-up file open and keeps a chat in it: the chat's rows stay, and
/// every start says that there is something.
#[test]
fn what_was_kept_in_a_file_given_up_stays_and_each_start_says_so() {
    let dir = TestDir::new();
    let (s, old, own) = ended_at(&dir, End::AfterIt);
    let other = s.file_of(&own).expect("another process has it open");
    other
        .make_chat("acme", NEW_CID, ChatKind::Wizard, None, None, 97)
        .expect("a chat can be made")
        .expect("the chat is made");
    for _ in 0..2 {
        let mine = s.sign_in("robin", &account(FIRST)).expect("they sign in");
        assert_eq!(mine, old);
        assert_eq!(meets(&s, &mine).0, [CID]);
        assert_eq!(used(&s, &mine), (7, 50));
    }
    let more = other.make_chat("acme", "aaaaaaaad", ChatKind::Wizard, None, None, 98);
    assert!(more.is_err(), "it takes nothing more");
    drop((other, s));
    for _ in 0..2 {
        let s = store(&dir);
        assert_eq!(s.notes(), [Note::Held(1)]);
        s.sign_in("robin", &account(FIRST)).expect("they sign in");
        let kept = s.file_of(&own).expect("the file opens");
        assert!(kept.has_cid(NEW_CID).expect("it reads"));
    }
}

#[test]
fn a_file_given_up_and_closed_is_not_said_to_hold_anything() {
    let dir = TestDir::new();
    let (s, _, _) = ended_at(&dir, End::AfterIt);
    s.sign_in("robin", &account(FIRST)).expect("they sign in");
    drop(s);
    assert_eq!(store(&dir).notes(), []);
}

/// An earlier file that does not open is given to nobody: its rows would be
/// theirs, and no way back to who had it.
#[test]
fn an_earlier_file_that_does_not_open_is_given_to_nobody() {
    let dir = TestDir::new();
    let s = store(&dir);
    let old = s.owner("robin").expect("a login opens its file");
    fill(&s, &old, CID);
    drop(s);
    let s = store(&dir);
    let path = dir.0.join("people").join(old.key()).with_extension("db");
    std::fs::write(&path, [b'x'; 8192]).expect("the file is damaged");
    let rows = shared_rows(&s);
    let taken = s.take_over(&old, "robin", &account(FIRST));
    assert!(taken.is_err(), "{taken:?}");
    assert_eq!(shared_rows(&s), rows);
}

/// A row with an account's own key that is not the account's is a fault. It
/// opens nothing, and stays as it is.
#[test]
fn a_row_of_somebody_elses_under_an_accounts_key_opens_nothing() {
    for (host, id) in [(Some("code.example"), Some(NEXT)), (None, None)] {
        let dir = TestDir::new();
        let s = store(&dir);
        let key = s.sign_in("robin", &account(FIRST)).expect("they sign in");
        lock(&s.shared)
            .execute(
                "UPDATE people SET host = ?2, account = ?3 WHERE key = ?1",
                params![key.key(), host, id],
            )
            .expect("the row is another's");
        let rows = shared_rows(&s);
        let signed = s.sign_in("robin", &account(FIRST));
        assert_eq!(signed, Err(StoreFail::Unreadable), "{id:?}");
        assert_eq!(shared_rows(&s), rows, "{id:?}");
    }
}

/// The take-over is decided and its last step fails: the given-up file has
/// no mark, and this process refuses it all the same.
#[test]
fn a_given_up_file_that_was_not_closed_takes_nothing() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    let mine = s.person(&own).expect("the own file opens");
    s.person(&old)
        .expect("the earlier file opens")
        .write(|db| {
            db.execute_batch(
                "CREATE TRIGGER refuse BEFORE INSERT ON uses
                 BEGIN SELECT RAISE(ABORT, 'refused'); END;",
            )
        })
        .expect("the trigger is made");
    let taken = s.take_over(&old, "robin", &account(FIRST));
    assert_eq!(taken, Ok(Some(old)));
    let late = mine.make_chat("acme", NEW_CID, ChatKind::Wizard, None, None, 97);
    assert!(late.is_err(), "a chat that waited is refused");
    assert!(
        !s.people
            .lock()
            .expect("the open files")
            .contains_key(own.key()),
        "it is no longer kept open for anybody"
    );
}

/// A use of the earlier file that is equal to one that is to be counted on
/// stands for one of them alone.
#[test]
fn equal_uses_are_counted_one_by_one_after_a_stop() {
    let dir = TestDir::new();
    let s = store(&dir);
    let (old, own) = with_an_empty_file(&s);
    s.used(&old, Use::Message, 1, 96).expect("a use is counted");
    for _ in 0..3 {
        s.used(&own, Use::Message, 1, 96).expect("a use is counted");
    }
    s.person(&own)
        .expect("the own file opens")
        .points
        .given
        .set(|| panic!("the test ends the take-over here"));
    let (taker, earlier) = (Arc::clone(&s), old.clone());
    let ended = std::thread::spawn(move || taker.take_over(&earlier, "robin", &account(FIRST)));
    assert!(ended.join().is_err());
    drop(s);
    let s = store(&dir);
    let mine = s.sign_in("robin", &account(FIRST)).expect("they sign in");
    assert_eq!(used(&s, &mine).0, 3 + 4 + 3);
}

/// What was known of an own file before the common step is known of that file
/// alone: a file that the account got meanwhile is not taken for empty.
#[test]
fn an_empty_file_known_before_says_nothing_of_another_one() {
    let dir = TestDir::new();
    let s = store(&dir);
    let earlier = s.owner("robin").expect("they are known");
    s.make_chat(&earlier, "acme", CID, ChatKind::Wizard, None, None, 5)
        .expect("a chat can be made")
        .expect("the chat is made");
    let first = account(FIRST);
    s.sign_in("robin", &first).expect("they get a file");
    let before = s.known("robin", Some(&first)).expect("it is known");
    assert!(before.is_own_empty);
    s.take_over(&earlier, "robin", &first)
        .expect("it is decided")
        .expect("it is theirs");
    let now = s.known_now("robin", Some(&first), &before);
    let now = now.expect("it is known");
    assert_eq!(now.own.as_ref(), Some(&earlier));
    assert!(!now.is_own_empty, "it holds a chat");
}
