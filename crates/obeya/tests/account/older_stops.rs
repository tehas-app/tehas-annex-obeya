//! The state folder is one's at a time: who serves holds it, and so does who
//! opens a file by hand. Either may be killed, and the next one goes on.

use std::io::{BufRead as _, BufReader, PipeReader, Read as _, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::older::{MADE, bytes, older, opens, started};
use crate::world::{World, account};

/// A program that is killed when the test ends, in any way.
struct Runs(Child);

impl Runs {
    fn killed(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

impl Drop for Runs {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// An Obeya that serves from `state`: it, once it says that it does.
fn serves(state: &Path) -> Runs {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tehas-obeya"))
        .args(["serve", "--fixture", "--listen", "127.0.0.1:0", "--state"])
        .arg(state)
        .stderr(Stdio::piped())
        .spawn()
        .map(Runs)
        .unwrap();
    let mut said = String::new();
    let mut lines = BufReader::new(child.0.stderr.take().unwrap()).lines();
    while !said.contains("the fixture serves") {
        said = lines.next().expect(&said).unwrap();
    }
    std::thread::spawn(move || lines.for_each(drop));
    child
}

fn yes() -> Vec<&'static str> {
    [&opens("person-1", "7", MADE)[..], &["--yes"]].concat()
}

/// person-1 has a chat from before accounts, and account 7 an empty file.
async fn left() -> (crate::world::Stopped, String) {
    let w = World::new();
    let (_, cid) = w.earlier("person-1", "acme").await;
    w.industry.is("seven", "person-5", account("7"));
    w.sign_in("seven").await.cookie();
    (w.down(), cid)
}

/// The lock of account 7's own file, which the command waits for once it has
/// noted what it is about to do.
fn held(state: &Path) -> std::fs::File {
    let db = rusqlite::Connection::open(state.join("obeya.db")).unwrap();
    let key = "SELECT key FROM people WHERE account = '7'";
    let key: String = db.query_row(key, [], |r| r.get(0)).unwrap();
    let held = state.join("people").join(key).with_extension("files-lock");
    let held = std::fs::File::create(held).unwrap();
    held.lock().unwrap();
    held
}

/// Waits until the command has noted it.
fn is_noted(state: &Path) {
    let db = rusqlite::Connection::open(state.join("obeya.db")).unwrap();
    for _ in 0..200 {
        let n = db.query_row("SELECT count(*) FROM by_hand", [], |r| r.get::<_, i64>(0));
        if n == Ok(1) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("it is never noted");
}

/// What a start says beside the command.
const IN_HAND: &str = "tehas-obeya: somebody's older chats are being opened by hand, or looked \
                       at: Obeya starts once that has ended\n";

/// person-1's login made longer than any pipe holds.
fn long(state: &Path) {
    let db = rusqlite::Connection::open(state.join("obeya.db")).unwrap();
    let long = "UPDATE people SET login = 'Q' || hex(zeroblob(1000000)) || 'Z'
                WHERE account IS NULL";
    assert_eq!(db.execute(long, []).unwrap(), 1);
}

/// `older` with `args`, which has begun to print to a pipe that nobody reads
/// on: it, the rest of the pipe and the first byte.
fn stuck(state: &Path, args: &[&str]) -> (Runs, PipeReader, String) {
    let (mut reads, writes) = std::io::pipe().unwrap();
    let command = older(state, args).stdout(writes).spawn().map(Runs).unwrap();
    let mut first = [0];
    reads.read_exact(&mut first).unwrap();
    (command, reads, char::from(first[0]).to_string())
}

/// A list that somebody leaves open in a pager keeps no Obeya from starting,
/// nor does what an opening would do, and nothing of it was still to be read.
#[tokio::test]
async fn a_list_that_nobody_reads_on_keeps_no_obeya_from_starting() {
    let (down, _) = left().await;
    let state = down.state();
    long(&state);
    let asks = opens("person-1", "7", MADE);
    for args in [&["show"][..], &["show", "person-1"], &asks] {
        let whole = older(&state, args).output().unwrap();
        let (mut command, mut rest, mut text) = stuck(&state, args);
        serves(&state).killed();
        assert_eq!(command.0.try_wait().unwrap(), None, "it prints still");
        rest.read_to_string(&mut text).unwrap();
        assert!(command.0.wait().unwrap().success());
        assert!(text.len() > 2_000_000 && text.as_bytes() == whole.stdout);
    }
}

/// While somebody reads what an opening is about to do, no Obeya starts.
#[tokio::test]
async fn an_opening_that_nobody_reads_on_keeps_the_store() {
    let (down, _) = left().await;
    let state = down.state();
    long(&state);
    let (mut command, _rest, _) = stuck(&state, &yes());
    assert_eq!(started(&state), IN_HAND);
    assert_eq!(command.0.try_wait().unwrap(), None, "it prints still");
}

/// Nor does one before the opening has said that it is done.
#[tokio::test]
async fn an_opening_keeps_the_store_to_its_last_word() {
    let (down, _) = left().await;
    let state = down.state();
    let held = held(&state);
    let (mut reads, writes) = std::io::pipe().unwrap();
    let end = format!("/proc/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(&writes));
    // The same pipe once more, by which a write to it when it is full fails
    // and does not wait (O_NONBLOCK).
    let fills = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(0o4000)
        .open(end);
    let mut fills = fills.unwrap();
    let mut command = older(&state, &yes())
        .stdout(writes)
        .spawn()
        .map(Runs)
        .unwrap();
    is_noted(&state);
    while fills.write(&[b'.'; 4096]).is_ok() {}
    drop((fills, held));
    let db = rusqlite::Connection::open(state.join("obeya.db")).unwrap();
    let given = "SELECT count(*) FROM by_hand h JOIN people p ON p.key = h.key AND p.account = '7'";
    let is_given = || db.query_row(given, [], |r| r.get::<_, i64>(0)) == Ok(1);
    let mut tries = (0..200).take_while(|_| {
        std::thread::sleep(Duration::from_millis(20));
        !is_given()
    });
    assert_eq!(tries.nth(199), None, "it is never given");
    for _ in 0..20 {
        assert_eq!(started(&state), IN_HAND);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(command.0.try_wait().unwrap(), None, "it has not said it");
    let mut text = String::new();
    reads.read_to_string(&mut text).unwrap();
    assert!(command.0.wait().unwrap().success());
    assert!(text.contains("Opened. The chats belong to the account 7 at code.example now"));
    serves(&state).killed();
}

/// Whoever stops listening once the file is being opened is told all the same
/// that it was, where they still hear it, and it ends as done.
#[tokio::test]
async fn an_opening_whose_last_answer_is_not_heard_does_not_look_undone() {
    let (down, _) = left().await;
    let state = down.state();
    let held = held(&state);
    let mut command = older(&state, &yes())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    is_noted(&state);
    drop(command.stdout.take());
    drop(held);
    let out = command.wait_with_output().unwrap();
    let error = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{error}");
    let says = "tehas-obeya: the chats were opened, and only that answer could not be written\n";
    assert_eq!(error, says);
    let shown = older(&state, &["show"]).output().unwrap();
    let shown = String::from_utf8(shown.stdout).unwrap();
    assert!(shown.contains("Opened by hand: 1\n"), "{shown}");
}

/// Beside a server, or the one that is left of two, it does nothing. A server
/// that was killed holds nothing back, neither the command nor a start.
#[tokio::test]
async fn a_kill_of_obeya_lets_go_of_the_store() {
    let (down, cid) = left().await;
    let state = down.state();
    let (mut one, mut two) = (serves(&state), serves(&state));
    for last in [&mut one, &mut two] {
        for args in [&["show"][..], &yes()] {
            let out = older(&state, args).output().unwrap();
            assert_eq!(out.status.code(), Some(1));
            let error = String::from_utf8(out.stderr).unwrap();
            assert!(error.contains("Obeya runs. Stop it first"), "{error}");
        }
        last.killed();
    }
    serves(&state).killed();
    let out = older(&state, &yes()).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let w = down.up();
    w.industry.is("seven", "person-5", account("7"));
    let seven = w.sign_in("seven").await.cookie();
    assert_eq!(w.reads(&seven, "acme", &cid).await, 200);
}

/// The command is killed while it waits for a file that somebody holds, with
/// the opening noted and no more. While it is there no Obeya starts, which
/// says why and ends with 1. After it one starts, and the command, run again,
/// opens the file.
#[tokio::test]
async fn a_kill_of_the_command_lets_go_of_the_store() {
    let (down, cid) = left().await;
    let state = down.state();
    let held = held(&state);
    let mut command = older(&state, &yes())
        .stdout(Stdio::null())
        .spawn()
        .map(Runs)
        .unwrap();
    is_noted(&state);
    let start = started(&state);
    assert_eq!(start, IN_HAND);
    assert_eq!(command.0.try_wait().unwrap(), None, "it waits still");
    command.killed();
    drop(held);
    serves(&state).killed();
    let out = older(&state, &yes()).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let w = down.up();
    w.industry.is("seven", "person-5", account("7"));
    let seven = w.sign_in("seven").await.cookie();
    assert_eq!(w.reads(&seven, "acme", &cid).await, 200);
}

/// The lock leaves nothing behind that could be read-only or another's, and a
/// start needs no more of the folder than before.
#[tokio::test]
async fn the_lock_is_no_file() {
    let (down, _) = left().await;
    let names = |state: &Path| -> Vec<_> { bytes(state).into_iter().map(|(p, _)| p).collect() };
    let before = names(&down.state());
    let out = older(&down.state(), &["show"]).output().unwrap();
    assert!(out.status.success());
    assert_eq!(names(&down.state()), before);
    let mut serving = serves(&down.state());
    let is_known = |p: &std::path::PathBuf| {
        let name = p.file_name().unwrap().to_string_lossy();
        let known = ["obeya.db", "obeya.db-wal", "obeya.db-shm", "people"];
        p.parent().is_none_or(|of| !of.ends_with("state")) || known.contains(&&*name)
    };
    let now = names(&down.state());
    assert_eq!(now.iter().find(|p| !is_known(p)), None);
    serving.killed();
}
