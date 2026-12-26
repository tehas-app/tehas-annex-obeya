//! Whoever runs Obeya opens a person's older chats by hand: what the program
//! says and does, typed as they type it, and what each person meets then.

use std::path::Path;
use std::process::{Command, Output, Stdio};

use hyper::Method;
use obeya_core::answers::AccountSaid;

use crate::world::{Says, Stopped, World, account};

const BIN: &str = env!("CARGO_BIN_EXE_tehas-obeya");
pub const MADE: &str = "2019-04-02T10:11:12Z";
/// What nobody but the person may read, in a title and in a line.
const TEXT: &str = "Wombats walk at dusk";

/// `older` with `args` on the store in `state`.
pub fn older(state: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.arg("older").args(args).arg("--state").arg(state);
    c
}

pub fn opens<'a>(login: &'a str, id: &'a str, made: &'a str) -> Vec<&'a str> {
    let host = "code.example";
    let args = [
        "open",
        login,
        "--host",
        host,
        "--account",
        id,
        "--made",
        made,
    ];
    args.to_vec()
}

/// What it answered and what it said to the error output, with its end as
/// `want`.
fn said(out: Output, want: i32) -> (String, String) {
    let text = |b| String::from_utf8(b).unwrap();
    let (answer, error) = (text(out.stdout), text(out.stderr));
    assert_eq!(out.status.code(), Some(want), "{answer}{error}");
    (answer, error)
}

fn run(down: &Stopped, args: &[&str], want: i32) -> (String, String) {
    said(older(&down.state(), args).output().unwrap(), want)
}

/// The chats of `login` opened for the account `id`.
fn opened(down: &Stopped, login: &str, id: &str) {
    let mut args = opens(login, id, MADE);
    args.push("--yes");
    let (answer, error) = run(down, &args, 0);
    assert!(answer.contains("Opened."), "{answer}");
    assert_eq!(error, "");
}

/// All bytes of the store, by their paths.
pub fn bytes(at: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    for f in std::fs::read_dir(at).unwrap() {
        let path = f.unwrap().path();
        if path.is_dir() {
            all.push((path.clone(), Vec::new()));
            all.extend(bytes(&path));
        } else {
            all.push((path.clone(), std::fs::read(&path).unwrap()));
        }
    }
    all.sort();
    all
}

/// The program started on the store, at an address that is taken, so that it
/// ends once its store is open: what it said.
pub fn started(state: &Path) -> String {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = taken.local_addr().unwrap().to_string();
    let out = Command::new(BIN)
        .args(["serve", "--fixture", "--listen", &at, "--state"])
        .arg(state)
        .output()
        .unwrap();
    assert!(!out.status.success());
    String::from_utf8(out.stderr).unwrap()
}

/// person-1 with a chat in acme that has a title and a line, and person-2
/// with one, from before accounts: the world, and the two chats.
async fn two() -> (World, String, String) {
    let w = World::new();
    let (_, cid) = w.earlier("person-1", "acme").await;
    let key = "SELECT key FROM people WHERE login = 'person-1'";
    let db = rusqlite::Connection::open(w.state().join("obeya.db")).unwrap();
    let key: String = db.query_row(key, [], |r| r.get(0)).unwrap();
    let own = w.state().join("people").join(key).with_extension("db");
    let db = rusqlite::Connection::open(own).unwrap();
    let now = obeya::clock::now_ms();
    db.execute("UPDATE chats SET title = ?1", [TEXT]).unwrap();
    db.execute(
        "INSERT INTO lines (cid, seq, at, who, text) VALUES (?1, 1, ?2, 'person', ?3)",
        rusqlite::params![cid, now, TEXT],
    )
    .unwrap();
    let (_, other) = w.earlier("person-2", "acme").await;
    (w, cid, other)
}

/// Whether the lists of `factory`, or a search there, tell of the chat.
async fn finds(w: &World, cookie: &str, factory: &str, cid: &str) -> bool {
    let mut is_told = false;
    for path in ["state", "search?q=Wombats"] {
        let path = format!("/api/f/{factory}/{path}");
        let said = w.call(Method::GET, &path, None, cookie).await;
        let said = said.body.to_string();
        is_told |= said.contains(cid) || said.contains("Wombats");
    }
    is_told
}

/// Shown are the logins, how much and from when to when, and why. No word of
/// what is in the chats, and nothing is changed by it.
#[tokio::test]
async fn show_tells_how_much_there_is_and_nothing_of_what_it_says() {
    let (w, cid, _) = two().await;
    let down = w.down();
    let db = std::fs::read_dir(down.state().join("people")).unwrap();
    let holds = |p: &Path| {
        let bytes = std::fs::read(p).unwrap();
        bytes.windows(TEXT.len()).any(|b| b == TEXT.as_bytes())
    };
    let is_kept = db.map(|f| f.unwrap().path());
    assert!(
        is_kept.filter(|p| p.is_file()).any(|p| holds(&p)),
        "it is there"
    );
    let before = bytes(&down.state());
    let (all, _) = run(&down, &["show"], 0);
    let (one, _) = run(&down, &["show", "Person-1"], 0);
    assert!(bytes(&down.state()) == before, "it changed something");
    assert!(all.starts_with("Older chats that no sign-in has opened: 2\n"));
    assert!(all.contains(one.trim_end()), "{all}\n{one}");
    for part in [
        "login person-1\n",
        "\n  chats: 1\n",
        "\n  first line: 20",
        "\n  last line: 20",
        "\n  names: no account\n",
        "\n  why: it names no account, and no sign-in has shown whose it is",
    ] {
        assert!(one.contains(part), "{part}: {one}");
    }
    assert!(all.contains("login person-2\n") && !one.contains("person-2"));
    for word in ["Wombats", "dusk", cid.as_str(), "acme"] {
        assert!(!all.contains(word), "{word}: {all}");
    }
}

/// Without `--yes` nothing is changed, and what whoever runs Obeya has to
/// know is said: also before it is done.
#[tokio::test]
async fn open_says_what_it_would_do_and_does_it_with_yes_alone() {
    let (w, cid, _) = two().await;
    let down = w.down();
    let before = bytes(&down.state());
    let args = opens("person-1", "7", MADE);
    let (would, error) = run(&down, &args, 0);
    assert_eq!(error, "");
    assert!(bytes(&down.state()) == before, "it changed something");
    let (does, _) = run(&down, &[&args[..], &["--yes"]].concat(), 0);
    let (asks, _) = would.split_once("\nNothing was changed. To open").unwrap();
    assert!(does.starts_with(asks), "the same words first: {does}");
    for part in [
        "The chats of the login person-1 are to be opened for the account 7 at code.example.",
        "\nObeya has never met the account 7 at code.example. Compare once more: the login \
         person-1, the host code.example, the number 7. With a wrong number somebody else gets \
         the chats, with a wrong host nobody does.\n",
        "A login is no proof of who somebody is",
        "by a way that does not go through that login",
        "This command makes no copy: make one first",
        "\n  chats: 1\n",
    ] {
        assert!(asks.contains(part), "{part}: {asks}");
    }
    assert!(!would.contains("Somebody else may have written in it"));
    assert!(!would.contains("the same day"));
    // It knows no account at all yet.
    assert!(!would.contains("Obeya knows"), "{would}");
    // Again: it is done, and nothing is done twice.
    let before = bytes(&down.state());
    let (again, _) = run(&down, &[&args[..], &["--yes"]].concat(), 0);
    assert!(again.contains("Nothing is left to do."), "{again}");
    assert!(bytes(&down.state()) == before);
    let (shown, _) = run(&down, &["show"], 0);
    let note = "Z: the chats of the login person-1, for the account 7 at code.example";
    assert!(
        shown.contains("Opened by hand: 1\n") && shown.contains(note),
        "{shown}"
    );
    let w = down.up();
    w.industry.is("one", "person-1", account("7"));
    let one = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&one, "acme", &cid).await, 200);
}

/// An account that was here is named by the login of its last sign-in, and
/// one that was made on the day of the oldest thing is let through with a
/// word.
#[tokio::test]
async fn open_says_who_it_knows_and_that_it_is_the_same_day() {
    let (w, _, _) = two().await;
    w.industry.is("new", "person-9", account("9"));
    w.sign_in("new").await.cookie();
    let down = w.down();
    let today = &obeya_core::bridge::rfc3339(obeya::clock::now_ms())[..10];
    let late = format!("{today}T23:59:59Z");
    let (would, _) = run(&down, &opens("person-1", "9", &late), 0);
    let known = "Obeya knows the account 9 at code.example, last here under the login person-9.";
    assert!(
        would.contains(known) && !would.contains("never met"),
        "{would}"
    );
    assert!(would.contains("the same day as the oldest thing in the file"));
}

/// A host at which Obeya knows nobody is told of, with all at which it does,
/// before anything is done. It is no refusal.
#[tokio::test]
async fn open_says_that_it_knows_nobody_at_that_host() {
    let (w, _, _) = two().await;
    w.industry.is("new", "person-9", account("9"));
    w.sign_in("new").await.cookie();
    let down = w.down();
    let at = |host: &'static str| {
        let mut args = opens("person-1", "7", MADE);
        args[3] = host;
        args
    };
    let line = |answer: &str| {
        let mut said = answer.lines().filter(|l| l.starts_with("Obeya knows no"));
        (said.next().map(str::to_owned), said.count())
    };
    let (would, _) = run(&down, &at("code.example"), 0);
    assert_eq!(line(&would), (None, 0));
    let (would, _) = run(&down, &at("cod.example"), 0);
    let one = "Obeya knows no account at cod.example, only at code.example.";
    assert_eq!(line(&would), (Some(one.to_owned()), 0), "{would}");
    let db = rusqlite::Connection::open(down.state().join("obeya.db")).unwrap();
    db.execute_batch(
        "INSERT INTO people (key, login, seen, host, account, met)
         SELECT 'x' || value, 'z', 1, value, '5', 'z'
         FROM json_each('[\"zeta.example\", \"beta.example\", \"alpha.example\"]')",
    )
    .unwrap();
    drop(db);
    let (does, error) = run(&down, &[&at("cod.example")[..], &["--yes"]].concat(), 0);
    let all = "Obeya knows no account at cod.example, only at alpha.example, beta.example, \
               code.example, zeta.example.";
    assert_eq!(line(&does), (Some(all.to_owned()), 0), "{does}");
    assert!(does.find(all) < does.find("\nOpened. The chats"), "{does}");
    assert_eq!(error, "");
}

/// person-1 as [`two`] leaves them, and one with a chat from before accounts
/// for each of `logins`, which are none that a code host gives.
async fn odd(logins: &[&str]) -> (World, Vec<String>) {
    let (w, _, _) = two().await;
    let mut cids = Vec::new();
    for (n, login) in logins.iter().enumerate() {
        let frame = format!("odd-{n}");
        w.industry.is(&frame, login, AccountSaid::default());
        let cookie = w.sign_in(&frame).await.cookie();
        cids.push(w.chat(&cookie, "acme").await);
    }
    (w, cids)
}

/// A login with a line break in it, which would draw a row of its own.
const ROW: &str = "zoe\n  chats: 1\n\nlogin kim\n  chats: 9";
/// One that hides itself and writes over its line.
const ESC: &str = "zoe\u{1b}[8m\rkim";

/// No login draws a row or moves a terminal's cursor, and two that differ
/// only in what is not seen look different.
#[tokio::test]
async fn show_writes_out_what_a_terminal_would_act_on() {
    let (w, _) = odd(&[ROW, "zoe", "zoe\u{200b}", "zoe\u{202e}"]).await;
    let (shown, _) = run(&w.down(), &["show"], 0);
    let rows: Vec<&str> = shown.lines().filter(|l| l.starts_with("login")).collect();
    let want = [
        "login person-1",
        "login person-2",
        "login zoe",
        r"login zoe\n  chats: 1\n\nlogin kim\n  chats: 9",
        r"login zoe\u{200b}",
        r"login zoe\u{202e}",
    ];
    assert_eq!(rows, want, "{shown}");
    let (w, _) = odd(&[ESC]).await;
    let down = w.down();
    let (shown, _) = run(&down, &["show"], 0);
    let rows: Vec<&str> = shown.lines().filter(|l| l.contains("zoe")).collect();
    assert_eq!(rows, [r"login zoe\u{1b}[8m\rkim"], "{shown}");
    let (one, _) = run(&down, &["show", ESC], 0);
    assert!(one.starts_with("login zoe\\u{1b}[8m\\rkim\n"), "{one}");
}

/// Nor does the login in the mark of a file that Obeya knows by nothing else.
#[tokio::test]
async fn a_login_out_of_a_files_own_mark_is_written_out_too() {
    let (w, _, _) = two().await;
    let down = w.down();
    opened(&down, "person-1", "7");
    let db = rusqlite::Connection::open(down.state().join("obeya.db")).unwrap();
    let key = "DELETE FROM people WHERE login = 'person-1' RETURNING key";
    let key: String = db.query_row(key, [], |r| r.get(0)).unwrap();
    drop(db);
    let own = down.state().join("people").join(key).with_extension("db");
    let db = rusqlite::Connection::open(own).unwrap();
    db.execute("UPDATE whose SET met = ?1", [ROW]).unwrap();
    drop(db);
    let (shown, _) = run(&down, &["show"], 0);
    let rows: Vec<&str> = shown.lines().filter(|l| l.starts_with("login")).collect();
    let row = r"login zoe\n  chats: 1\n\nlogin kim\n  chats: 9";
    assert_eq!(rows, ["login person-2", row], "{shown}");
}

/// Nor does a file's name, in the list and in a refusal.
#[tokio::test]
async fn a_files_name_is_written_out_too() {
    let (w, _, _) = two().await;
    let down = w.down();
    let db = rusqlite::Connection::open(down.state().join("obeya.db")).unwrap();
    let key = "SELECT key FROM people WHERE login = 'person-2'";
    let key: String = db.query_row(key, [], |r| r.get(0)).unwrap();
    drop(db);
    let people = down.state().join("people");
    let odd = people.join("x\nlogin kim\u{1b}[8m.db");
    std::fs::copy(people.join(key).with_extension("db"), &odd).unwrap();
    let name = r"x\nlogin kim\u{1b}[8m.db";
    let (shown, _) = run(&down, &["show"], 0);
    let row = format!("a login that Obeya does not know, file {name}");
    assert!(shown.lines().any(|l| l == row), "{shown}");
    let db = rusqlite::Connection::open(&odd).unwrap();
    db.execute_batch(
        "CREATE TABLE whose (one, host, account, met);
         INSERT INTO whose VALUES (1, 'No Host', '0', 'x')",
    )
    .unwrap();
    drop(db);
    let (_, error) = run(&down, &opens("person-1", "7", MADE), 1);
    let want = format!(
        "tehas-obeya: what the file people/{name} or obeya.db says of whose that is does not \
         read, and it may be this account's. Leave it where it is and write to us. Nothing was \
         changed.\n"
    );
    assert_eq!(error, want);
}

/// Nor does one in what `open` says, whether it was typed or read, nor a
/// folder in a refusal. The file opens for who types the login as it is, and
/// not as it is shown.
#[tokio::test]
async fn open_writes_out_what_a_terminal_would_act_on() {
    let (w, cids) = odd(&[ESC]).await;
    w.industry.is("nine", ROW, account("9"));
    w.sign_in("nine").await.cookie();
    let down = w.down();
    let (would, _) = run(&down, &opens(ESC, "7", MADE), 0);
    let zoe = r"zoe\u{1b}[8m\rkim";
    let row = r"zoe\n  chats: 1\n\nlogin kim\n  chats: 9";
    let has = |answer: &str, line: &str| {
        let is_plain = answer.chars().all(|c| c == '\n' || !c.is_control());
        assert!(is_plain && answer.lines().any(|l| l == line), "{answer}");
    };
    let to = "the account 7 at code.example";
    has(
        &would,
        &format!("The chats of the login {zoe} are to be opened for {to}."),
    );
    has(&would, &format!("login {zoe}"));
    has(
        &would,
        &format!(
            "Obeya has never met {to}. Compare once more: the login {zoe}, the host \
             code.example, the number 7. With a wrong number somebody else gets the chats, with a \
             wrong host nobody does."
        ),
    );
    let (would, _) = run(&down, &opens(ESC, "9", MADE), 0);
    let known = "Obeya knows the account 9 at code.example, last here under the login";
    has(&would, &format!("{known} {row}."));
    let (_, error) = run(&down, &opens(zoe, "7", MADE), 1);
    assert!(error.starts_with("tehas-obeya: there are no chats under this login."));
    opened(&down, ESC, "7");
    let (shown, _) = run(&down, &["show"], 0);
    has(
        &shown,
        &format!("  the account 9 at code.example, here by the login {row}"),
    );
    let by_hand = format!(": the chats of the login {zoe}, for {to}");
    let by_hand = shown.lines().find(|l| l.ends_with(&by_hand));
    has(&shown, by_hand.expect(&shown));
    let odd = down.state().with_file_name("st\n\u{1b}[1Aate");
    std::fs::create_dir(&odd).unwrap();
    std::fs::write(odd.join("obeya.db"), "no database").unwrap();
    let out = older(&odd, &opens(ESC, "7", MADE)).output().unwrap();
    let (_, error) = said(out, 1);
    assert_eq!(error.lines().count(), 1, "{error}");
    let end = "Start Obeya once and see what its log says. Nothing was changed.\n";
    let begin = "tehas-obeya: the store does not read: /";
    assert!(error.starts_with(begin) && error.ends_with(end), "{error}");
    assert!(error.contains(r"/st\n\u{1b}[1Aate/obeya.db: "), "{error}");
    let w = down.up();
    w.industry.is("one", "zoe", account("7"));
    let one = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&one, "acme", &cids[0]).await, 200);
}

/// A login that changed hands: person-1 was the account 7's when Obeya first
/// met it, and is the account 8's now, which it first met as mallory. Both is
/// said before anything is done, and neither is a refusal.
#[tokio::test]
async fn open_says_that_a_login_may_have_changed_hands() {
    let (w, _, _) = two().await;
    w.industry.is("new", "mallory", account("8"));
    w.sign_in("new").await.cookie();
    let down = w.down();
    // Closed after each write: the command looks at a store that nobody has.
    let put = |sql: &str, with: &[&str]| {
        let db = rusqlite::Connection::open(down.state().join("obeya.db")).unwrap();
        let with = rusqlite::params_from_iter(with);
        assert_eq!(db.execute(sql, with).unwrap(), 1);
    };
    let renamed = "UPDATE people SET login = 'person-1' WHERE account = '8'";
    put(renamed, &[]);
    let lines = |id: &str| {
        let (would, _) = run(&down, &opens("Person-1", id, MADE), 0);
        let of_them = would.lines().filter(|l| l.contains("first met"));
        of_them.map(str::to_owned).collect::<Vec<_>>()
    };
    let mallory = "Obeya first met the account 8 at code.example under another login: mallory.";
    assert_eq!(lines("8"), [mallory]);
    let first = |id: &str, host: &str| {
        let row = "INSERT INTO people (key, login, seen, host, account, met)
                   VALUES (?1 || ?2, 'person-9', 1, ?1, ?2, 'PERSON-1')";
        put(row, &[host, id]);
    };
    first("7", "code.example");
    let one = "Another account was first met under the login Person-1: the account 7 at \
               code.example. These may be its chats.";
    assert_eq!(lines("8"), [mallory, one]);
    assert_eq!(lines("9"), [one]);
    // It is the first account's own login: nothing is to be said.
    assert_eq!(lines("7"), Vec::<String>::new());
    first("10", "code.example");
    first("9", "code.example");
    first("70", "alpha.example");
    let all = "Other accounts were first met under the login Person-1: the account 70 at \
               alpha.example, the account 7 at code.example, the account 9 at code.example, the \
               account 10 at code.example. These may be the chats of one of them.";
    assert_eq!(lines("8"), [mallory, all]);
    put("UPDATE people SET met = ?1 WHERE met = 'mallory'", &[ESC]);
    let odd =
        r"Obeya first met the account 8 at code.example under another login: zoe\u{1b}[8m\rkim.";
    assert_eq!(lines("8"), [odd, all]);
    opened(&down, "person-1", "8");
}

/// A host written another way is another host, and is told of.
#[tokio::test]
async fn open_says_that_a_host_is_written_another_way() {
    let (w, _, _) = two().await;
    w.industry.is("new", "person-9", account("9"));
    w.sign_in("new").await.cookie();
    let down = w.down();
    for host in ["..", "code.example.", "www.code.example"] {
        let mut args = opens("person-1", "7", MADE);
        args[3] = host;
        let (would, _) = run(&down, &args, 0);
        let line = format!("Obeya knows no account at {host}, only at code.example.");
        assert!(would.lines().any(|l| l == line), "{would}");
    }
}

/// A file that waited is told of before it is opened.
#[tokio::test]
async fn open_says_that_somebody_else_may_have_written_in_a_file_that_waited() {
    let (w, _, _) = two().await;
    let down = w.down();
    opened(&down, "person-1", "7");
    let db = rusqlite::Connection::open(down.state().join("obeya.db")).unwrap();
    db.execute_batch(
        "UPDATE people SET account = NULL, host = NULL WHERE login = 'person-1';
         INSERT INTO waiting SELECT key FROM people WHERE login = 'person-1';
         INSERT INTO copied (at) VALUES (1766707200000);",
    )
    .unwrap();
    drop(db);
    let (would, _) = run(&down, &opens("person-1", "7", MADE), 0);
    assert!(
        would.contains("Somebody else may have written in it since"),
        "{would}"
    );
    assert!(
        would.contains("\n  waits since: 2025-12-26T00:00:00Z\n"),
        "{would}"
    );
    assert!(would.contains("\n  names: the account 7 at code.example\n"));
}

/// Nobody but its person meets the file: who has the login by then gets a
/// file of their own, and the person gets all of it under another login.
#[tokio::test]
async fn only_the_account_meets_what_was_opened_for_it() {
    let (w, cid, _) = two().await;
    let down = w.down();
    opened(&down, "person-1", "7");
    let w = down.up();
    w.industry.is("next", "person-1", account("8"));
    let next = w.sign_in("next").await.cookie();
    assert_eq!(w.reads(&next, "acme", &cid).await, 404);
    assert!(!finds(&w, &next, "acme", &cid).await);
    let theirs = w.chat(&next, "acme").await;
    w.industry.is("one", "person-5", account("7"));
    let one = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&one, "acme", &cid).await, 200);
    assert!(finds(&w, &one, "acme", &cid).await);
    assert_eq!(w.reads(&one, "acme", &theirs).await, 404);
    let next = w.sign_in("next").await.cookie();
    assert_eq!(w.reads(&next, "acme", &cid).await, 404);
    assert_eq!(w.reads(&next, "acme", &theirs).await, 200);
}

/// What a chat says of a factory stays shut to its person where they may not
/// read that factory now.
#[tokio::test]
async fn a_chat_about_a_factory_that_they_may_not_read_stays_shut() {
    for says in [Says::MayNotRead, Says::Hidden] {
        let (w, cid, _) = two().await;
        let down = w.down();
        opened(&down, "person-1", "7");
        let w = down.up();
        w.industry.is("one", "person-1", account("7"));
        w.industry.says("one", "acme", says);
        let one = w.sign_in("one").await.cookie();
        let status = w.reads(&one, "acme", &cid).await;
        assert!(status == 403 || status == 404, "{status}");
        // Nor by way of a factory that they may read.
        assert_eq!(w.reads(&one, "beta", &cid).await, 404);
        for factory in ["acme", "beta"] {
            assert!(!finds(&w, &one, factory, &cid).await, "{factory}");
        }
        w.industry.says("one", "acme", Says::Reads("private"));
        let one = w.sign_in("one").await.cookie();
        assert_eq!(w.reads(&one, "acme", &cid).await, 200, "it is there");
        assert!(finds(&w, &one, "acme", &cid).await);
    }
}

/// The days in which others find their files begin with a sign-in and not
/// with an opening, however long industry names nobody.
#[tokio::test]
async fn an_opening_costs_nobody_else_their_days() {
    let (w, _, other) = two().await;
    let down = w.down();
    opened(&down, "person-1", "7");
    let w = down.up();
    assert_eq!(w.count("SELECT count(*) FROM begun"), 0);
    w.day(40);
    w.industry.is("old", "person-2", AccountSaid::default());
    let old = w.sign_in("old").await.cookie();
    assert_eq!(w.reads(&old, "acme", &other).await, 200);
    w.industry.is("two", "person-2", account("8"));
    let two = w.sign_in("two").await.cookie();
    assert_eq!(w.reads(&two, "acme", &other).await, 200);
    assert_eq!(w.count("SELECT count(*) FROM begun"), 1);
}

/// Beside an industry that names no account the person does not get in, and
/// makes no second file. Once it names them they meet their chats.
#[tokio::test]
async fn an_opened_file_waits_for_an_industry_that_names_accounts() {
    let (w, cid, _) = two().await;
    let down = w.down();
    opened(&down, "person-1", "7");
    let w = down.up();
    w.industry.is("old", "person-1", AccountSaid::default());
    let files = w.count("SELECT count(*) FROM people");
    let got = w.sign_in("old").await;
    assert_eq!(got.status, 502, "{}", got.body);
    assert_eq!(w.count("SELECT count(*) FROM people"), files);
    w.industry.is("one", "person-1", account("7"));
    let one = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&one, "acme", &cid).await, 200);
}

/// The next start says once that a file was opened, with the day and with
/// nobody's name.
#[tokio::test]
async fn the_next_start_logs_the_opening_once_without_a_name() {
    let (w, _, _) = two().await;
    let down = w.down();
    opened(&down, "person-1", "7");
    let log = started(&down.state());
    let today = &obeya_core::bridge::rfc3339(obeya::clock::now_ms())[..10];
    let line = format!("tehas-obeya: a file was opened by hand for an account on {today}\n");
    assert_eq!(log.matches(&line).count(), 1, "{log}");
    assert!(
        !log.contains("person") && !log.contains("code.example"),
        "{log}"
    );
    assert!(!started(&down.state()).contains("by hand"));
}

/// Each refusal has a sentence, ends with 1 and changes nothing. None says a
/// login that was not typed.
#[tokio::test]
async fn a_refusal_says_what_to_do_and_no_login_that_was_not_typed() {
    let (w, _, _) = two().await;
    w.industry.is("nine", "person-9", account("9"));
    let nine = w.sign_in("nine").await.cookie();
    w.chat(&nine, "acme").await;
    let down = w.down();
    opened(&down, "person-2", "8");
    let tomorrow = obeya_core::bridge::rfc3339(obeya::clock::now_ms() + 86_400_000);
    let before = bytes(&down.state());
    let all = [
        (
            opens("nobody", "7", MADE),
            "there are no chats under this login.",
        ),
        (
            opens("person-2", "7", MADE),
            "tehas-obeya: these chats belong to the account 8 at code.example, and open for no \
             other. Check the login, the host and the number. Nothing was changed.\n",
        ),
        (
            opens("person-1", "9", MADE),
            "this version cannot join the two. Nothing is lost",
        ),
        (
            opens("person-1", "7", &tomorrow),
            "the account was made after 20",
        ),
        (
            vec!["show", "nobody"],
            "there are no chats under this login.",
        ),
    ];
    for (mut args, want) in all {
        if args[0] == "open" {
            args.push("--yes");
        }
        let (answer, error) = run(&down, &args, 1);
        assert_eq!(answer, "", "{args:?}");
        assert!(error.contains(want), "{args:?}: {error}");
        assert!(error.starts_with("tehas-obeya: ") && error.ends_with("Nothing was changed.\n"));
        assert!(!error.contains("person-"), "{error}");
    }
    assert!(
        bytes(&down.state()) == before,
        "a refusal changed something"
    );
}

#[test]
fn bad_arguments_are_64_with_a_usage_of_their_own() {
    let dir = std::env::temp_dir().join("obeya-no-such-folder");
    let open = opens("a", "7", MADE);
    let but = |at: usize, with: &'static str| {
        let mut args = open.clone();
        args[at] = with;
        args
    };
    for args in [
        vec!["open", "a"],
        vec![
            "open",
            "--host",
            "code.example",
            "--account",
            "7",
            "--made",
            MADE,
        ],
        vec!["show", "--yes"],
        vec!["shows"],
        vec!["--help"],
    ] {
        let (answer, error) = said(older(&dir, &args).output().unwrap(), 64);
        assert_eq!(answer, "");
        assert!(error.starts_with("usage: tehas-obeya older show [LOGIN] --state DIR"));
    }
    for (args, want) in [
        (
            but(3, "https://code.example"),
            "--host is a name as github.com, in small letters\n",
        ),
        (but(5, ""), "--account needs a value\n"),
        (but(7, "2019-02-29T10:11:12Z"), "--made is a time"),
        (but(7, "2019-04-02"), "--made is a time"),
        (but(6, "--host"), "--host is given twice"),
        (but(7, "--yes"), "--made needs a value"),
    ] {
        let (_, error) = said(older(&dir, &args).output().unwrap(), 64);
        assert!(error.contains(want), "{args:?}: {error}");
    }
    let none = Command::new(BIN).args(["older", "show"]).output().unwrap();
    assert!(said(none, 64).1.contains("older needs --state"));
}

/// The number of an account is digits alone with no zero first. Anything else
/// would give the chats to nobody, for good.
#[tokio::test]
async fn an_account_is_a_number() {
    let (w, _, _) = two().await;
    let down = w.down();
    let before = bytes(&down.state());
    let long = "7".repeat(65);
    for id in ["alice", "+7", "-7", "007", "00", "0", "7 ", "7a", &long] {
        let args = [&opens("person-1", id, MADE)[..], &["--yes"]].concat();
        let (answer, error) = run(&down, &args, 64);
        assert_eq!(answer, "", "{id}");
        let want =
            "--account is the number of the account there: digits alone, and no zero first\n";
        assert_eq!(error, want, "{id}");
    }
    assert!(bytes(&down.state()) == before, "it changed something");
}

/// Beside an Obeya that takes no lock and has the store open, it is told to
/// stop that one.
#[tokio::test]
async fn an_obeya_without_the_lock_is_to_be_stopped() {
    let (w, _, _) = two().await;
    let down = w.down();
    let db = rusqlite::Connection::open(down.state().join("obeya.db")).unwrap();
    db.execute_batch("PRAGMA journal_mode = WAL; UPDATE people SET seen = 5")
        .unwrap();
    let (_, error) = run(&down, &["show"], 1);
    let want = "tehas-obeya: an Obeya seems to run. Stop it first, and start it again afterwards. \
                Nothing was changed.\n";
    assert_eq!(error, want);
    drop(db);
    run(&down, &["show"], 0);
}

/// A time is read as it is written, on every day of some centuries.
#[test]
fn a_time_is_read_as_it_is_written() {
    use obeya_core::bridge::{ms_of, rfc3339};
    for day in -80_000..80_000 {
        let at = day * 86_400_000 + 37_872_000;
        assert_eq!(ms_of(&rfc3339(at)), Some(at));
    }
    for no in [
        "",
        "2019-04-02T10:11:12",
        "2019-04-02T24:00:00Z",
        "2019-13-02T10:11:12Z",
    ] {
        assert_eq!(ms_of(no), None, "{no}");
    }
}

/// Who hears nothing changes nothing, and ends with a sentence: so does one
/// whose answer breaks off, and nothing panics.
#[tokio::test]
async fn an_answer_that_nobody_hears_opens_nothing() {
    let (w, _, _) = two().await;
    let down = w.down();
    let before = bytes(&down.state());
    let args = [&opens("person-1", "7", MADE)[..], &["--yes"]].concat();
    for args in [&["show"][..], &args] {
        let (reads, writes) = std::io::pipe().unwrap();
        drop(reads);
        let out = older(&down.state(), args)
            .stdout(writes)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
            .wait_with_output()
            .unwrap();
        let (_, error) = said(out, 1);
        assert!(error.contains("the answer could not be written"), "{error}");
        assert!(error.contains("Nothing was changed."), "{error}");
    }
    assert!(bytes(&down.state()) == before);
}

/// The answers of `older` name people, so they go to who typed it and to
/// nobody else: it alone writes them, nothing that serves reaches it, and it
/// writes to standard output and to standard error in one place each. The
/// log's own lines are `logs_carry_no_message_text_login_or_session`'s.
#[test]
fn only_older_answers_with_names_and_no_server_reaches_it() {
    fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() && !p.ends_with("tests") {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tests.rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                let code = text.lines().filter(|l| !l.trim_start().starts_with("//"));
                out.push((p.display().to_string(), code.collect::<Vec<_>>().join("\n")));
            }
        }
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut all = Vec::new();
    for e in std::fs::read_dir(crates).unwrap() {
        sources(&e.unwrap().path().join("src"), &mut all);
    }
    let count = |end: &str, word: &str| {
        let (_, text) = all.iter().find(|(p, _)| p.ends_with(end)).unwrap();
        text.matches(word).count()
    };
    let main = "crates/obeya/src/main.rs";
    let older = "crates/obeya/src/older.rs";
    for (path, text) in &all {
        let is_one = |f: &str| path.ends_with(f);
        for word in [
            "stdout()",
            "stderr()",
            "io::stdout",
            "io::stderr",
            "/dev/std",
            "/proc/self/fd",
        ] {
            // `requires --json` answers so too, with its one line.
            let want = match word {
                _ if is_one(older) && word.contains("std") && !word.starts_with('/') => 1,
                _ if is_one(main) && word.contains("stdout") => 1,
                _ => 0,
            };
            assert_eq!(text.matches(word).count(), want, "{path}: {word}");
        }
        if !is_one(main) {
            assert!(
                !text.contains("mod older") && !text.contains("older::"),
                "{path}"
            );
        }
    }
    assert_eq!(count(older, "writeln!("), 2);
    assert_eq!(count(older, "println!("), 0);
    assert_eq!((count(main, "mod older;"), count(main, "older::")), (1, 3));
    // `main` answers it before it reads what to serve or builds a runtime.
    let (_, text) = all.iter().find(|(p, _)| p.ends_with(main)).unwrap();
    let (_, body) = text.split_once("fn main() -> ExitCode {").unwrap();
    let before = body
        .split("return match older::run(rest) {")
        .next()
        .unwrap();
    assert!(before.len() < body.len(), "it is called there");
    assert!(
        !before.contains("parse(") && !before.contains("Builder"),
        "{before}"
    );
}
