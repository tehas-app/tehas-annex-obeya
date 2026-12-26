//! An Obeya over its own store, and the industry, the memory and the model
//! that the laws of this program set: who a person is, who may read what,
//! and what does not end.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::{Method, Request};
use obeya::config::Factory;
use obeya::fixture::{FixtureIndustry, World as Sample};
use obeya::web::{App, Door, Out};
use obeya_adapters::industry::http::{FRAMED_HEADER, KEY_HEADER, RELAY_HEADER, SESSION_HEADER};
use obeya_adapters::industry::link::Keeper;
use obeya_adapters::memory::LocalMemory;
use obeya_core::answers::{
    Access, AccountSaid, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow,
    Hint, Me, Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Standing,
    Taken, TextAdded, Ticket, Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, DraftKind, FileAsk, MoveAsk, Press, ReleaseKind,
    ReportAsk,
};
use obeya_core::outcomes::{Down, Fail};
use obeya_port::industry::{Industry, On};
use obeya_port::memory::{self, Doc, Hit, Memory};
use obeya_port::model::{Answer, Failure, Message, Model, ToolSpec};
use obeya_port::random::{Failed, Random};
use obeya_port::store::{
    ChatKind, Chats as _, Command, Draft, Ledger as _, LineData, Lines as _, Owner, Queued,
    Shared as _, Speaker, Store,
};
use obeya_port::{Fut, Secret};
use obeya_store::SqliteStore;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::heard::Heard;

pub const KEY: &str = "k3y-of-industry-for-obeya-0123456789abcdef";
const URL: &str = "http://obeya.example.org";
const HOST: &str = "code.example";

/// The longest that memory is held, in real time.
const HELD: Duration = Duration::from_secs(20);

static DIRS: AtomicUsize = AtomicUsize::new(0);

/// A folder that goes away.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The account `id` at the tests' code host.
pub fn account(id: &str) -> AccountSaid {
    AccountSaid {
        account: Some(id.to_owned()),
        code_host: Some(HOST.to_owned()),
    }
}

/// What industry answers on somebody's access to a factory.
#[derive(Clone)]
pub enum Says {
    /// Their yes, for the account that the session is of.
    Reads(&'static str),
    /// A yes that names somebody else, or nobody.
    Names(AccountSaid),
    MayNotRead,
    Hidden,
    /// A yes, once `yes` has a permit.
    Waits,
    Fails(Fail),
    /// Nothing, ever.
    Nothing,
}

/// Industry: each session's person, and who may read what. The rest is the
/// fixture's.
pub struct Plays {
    rest: FixtureIndustry,
    people: Mutex<HashMap<String, Me>>,
    access: Mutex<HashMap<(String, String), Says>>,
    /// Every ask about a factory's access: the session, and the factory.
    pub asked: Mutex<Vec<(String, String)>>,
    /// The open streams of hints.
    hints: Mutex<Vec<mpsc::Sender<Hint>>>,
    pub yes: tokio::sync::Semaphore,
    /// The tickets that stand elsewhere than the fixture has them.
    pub moved: Mutex<HashMap<u64, String>>,
    /// Set, a draft's filing waits for a permit of `files`.
    pub filing_waits: AtomicBool,
    pub files: tokio::sync::Semaphore,
    /// Set, no stream of hints opens.
    pub no_hints: AtomicBool,
    /// Set, a read of the releases never ends; how many are under way.
    pub releases_hang: AtomicBool,
    pub hanging: AtomicUsize,
}

impl Plays {
    pub fn says(&self, frame: &str, factory: &str, how: Says) {
        let mut access = self.access.lock().unwrap();
        access.insert((frame.to_owned(), factory.to_owned()), how);
    }

    /// Industry's session `frame` is `login`'s, whose account is `said`.
    pub fn is(&self, frame: &str, login: &str, said: AccountSaid) {
        let me = Me {
            login: login.to_owned(),
            said,
        };
        self.people.lock().unwrap().insert(frame.to_owned(), me);
    }

    pub fn streams(&self) -> usize {
        let all = self.hints.lock().unwrap();
        all.iter().filter(|tx| !tx.is_closed()).count()
    }

    fn person(&self, frame: &str) -> Result<Me, Fail> {
        let people = self.people.lock().unwrap();
        people.get(frame).cloned().ok_or(Down::SignIn.into())
    }
}

/// The asks that no law here is about, answered by the field `$to`.
macro_rules! the_rest {
    ($to:tt) => {
        fn console<'a>(
            &'a self,
            on: On<'a>,
            n: u64,
            offset: Option<u64>,
        ) -> Fut<'a, Result<Console, Fail>> {
            self.$to.console(on, n, offset)
        }

        fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Flow, Fail>> {
            self.$to.flow(on, n)
        }

        fn may_report<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<ReportCan, Fail>> {
            self.$to.may_report(on)
        }

        fn skills<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Skills, Fail>> {
            self.$to.skills(on)
        }

        fn plan<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Answered<Planned>, Fail>> {
            self.$to.plan(on)
        }

        fn apply<'a>(
            &'a self,
            on: On<'a>,
            ask: &'a ApplyAsk,
        ) -> Fut<'a, Result<Answered<Applied>, Fail>> {
            self.$to.apply(on, ask)
        }

        fn move_unit<'a>(
            &'a self,
            on: On<'a>,
            ask: &'a MoveAsk,
        ) -> Fut<'a, Result<Answered<Placed>, Fail>> {
            self.$to.move_unit(on, ask)
        }

        fn prepare<'a>(
            &'a self,
            on: On<'a>,
            kind: ReleaseKind,
        ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
            self.$to.prepare(on, kind)
        }

        fn release<'a>(
            &'a self,
            on: On<'a>,
            kind: ReleaseKind,
        ) -> Fut<'a, Result<Answered<ReleasePressed>, Fail>> {
            self.$to.release(on, kind)
        }

        fn press<'a>(
            &'a self,
            on: On<'a>,
            n: u64,
            press: &'a Press,
        ) -> Fut<'a, Result<Answered<View>, Fail>> {
            self.$to.press(on, n, press)
        }

        fn close<'a>(
            &'a self,
            on: On<'a>,
            n: u64,
            close: &'a Close,
        ) -> Fut<'a, Result<Closed, Fail>> {
            self.$to.close(on, n, close)
        }

        fn add_point<'a>(
            &'a self,
            on: On<'a>,
            n: u64,
            point: &'a str,
        ) -> Fut<'a, Result<TextAdded, Fail>> {
            self.$to.add_point(on, n, point)
        }

        fn change<'a>(
            &'a self,
            on: On<'a>,
            n: u64,
            ask: &'a ChangeAsk,
        ) -> Fut<'a, Result<Changed, Fail>> {
            self.$to.change(on, n, ask)
        }

        fn comment<'a>(
            &'a self,
            on: On<'a>,
            n: u64,
            ask: &'a CommentAsk,
        ) -> Fut<'a, Result<Comment, Fail>> {
            self.$to.comment(on, n, ask)
        }

        fn report<'a>(&'a self, on: On<'a>, ask: &'a ReportAsk) -> Fut<'a, Result<Reported, Fail>> {
            self.$to.report(on, ask)
        }
    };
}

/// `on`, at the one factory that the fixture has.
fn there(on: On<'_>) -> On<'_> {
    On {
        session: on.session,
        factory: obeya::fixture::FACTORY,
    }
}

impl Industry for Plays {
    fn take<'a>(&'a self, code: &'a str, _verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        Box::pin(async move {
            Ok(Taken {
                session: code.to_owned(),
            })
        })
    }

    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        Box::pin(async move { self.person(session) })
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        self.rest.sign_out(session)
    }

    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        Box::pin(async move { Ok(self.access_named(on).await?.0) })
    }

    fn access_named<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<(Access, AccountSaid), Fail>> {
        Box::pin(async move {
            let of = (on.session.to_owned(), on.factory.to_owned());
            self.asked.lock().unwrap().push(of.clone());
            let me = self.person(on.session)?;
            let how = self.access.lock().unwrap().get(&of).cloned();
            let yes = |visibility: &str, can_read, said| {
                let st = Standing {
                    login: me.login.clone(),
                    can_read,
                    can_file: true,
                    visibility: visibility.to_owned(),
                    allowed: true,
                };
                Ok((Access::Granted(st), said))
            };
            match how.unwrap_or(Says::Reads("private")) {
                Says::Reads(visibility) => yes(visibility, true, me.said.clone()),
                Says::Names(said) => yes("private", true, said),
                Says::MayNotRead => yes("private", false, me.said.clone()),
                Says::Waits => {
                    self.yes.acquire().await.unwrap().forget();
                    yes("private", true, me.said.clone())
                }
                Says::Hidden => Ok((Access::Hidden, AccountSaid::default())),
                Says::Fails(f) => Err(f),
                Says::Nothing => std::future::pending().await,
            }
        })
    }

    fn hints<'a>(&'a self, _on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            if self.no_hints.load(Ordering::SeqCst) {
                return Err(Down::Unreachable);
            }
            let (tx, rx) = mpsc::channel(4);
            self.hints.lock().unwrap().push(tx);
            Ok(rx)
        })
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        Box::pin(async move {
            if self.releases_hang.load(Ordering::SeqCst) {
                self.hanging.fetch_add(1, Ordering::SeqCst);
                std::future::pending::<()>().await;
            }
            self.rest.releases(on).await
        })
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        Box::pin(async move {
            if self.filing_waits.load(Ordering::SeqCst) {
                self.hanging.fetch_add(1, Ordering::SeqCst);
                self.files.acquire().await.unwrap().forget();
            }
            self.rest.file(there(on), ask).await
        })
    }

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        Box::pin(async move {
            let mut all = self.rest.tickets(there(on)).await?;
            let moved = self.moved.lock().unwrap();
            for t in &mut all.tickets {
                if let Some(kind) = moved.get(&t.issue) {
                    t.state.kind.clone_from(kind);
                }
            }
            Ok(all)
        })
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>> {
        self.rest.ticket(there(on), n)
    }

    the_rest!(rest);
}

/// The same industry as one that names no account with a person's access: it
/// leaves that ask to the port.
struct Bare(Arc<Plays>);

impl Industry for Bare {
    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Fut<'a, Result<Taken, Fail>> {
        self.0.take(code, verifier)
    }

    fn me<'a>(&'a self, session: &'a str) -> Fut<'a, Result<Me, Fail>> {
        self.0.me(session)
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Fut<'a, Result<SignedOut, Fail>> {
        self.0.sign_out(session)
    }

    fn access<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Access, Fail>> {
        self.0.access(on)
    }

    fn hints<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        self.0.hints(on)
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Board, Fail>> {
        self.0.releases(on)
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a FileAsk) -> Fut<'a, Result<Filed, Fail>> {
        self.0.file(on, ask)
    }

    fn tickets<'a>(&'a self, on: On<'a>) -> Fut<'a, Result<Tickets, Fail>> {
        self.0.tickets(on)
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Fut<'a, Result<Ticket, Fail>> {
        self.0.ticket(on, n)
    }

    the_rest!(0);
}

/// Memory whose forgetting can be held, as a clearing that takes long.
pub struct Held {
    local: LocalMemory,
    /// Whether it is held, and how many wait.
    gate: (Mutex<(bool, usize)>, Condvar),
}

impl Held {
    pub fn hold(&self) {
        self.gate.0.lock().unwrap().0 = true;
    }

    pub fn let_go(&self) {
        self.gate.0.lock().unwrap().0 = false;
        self.gate.1.notify_all();
    }

    pub fn waiting(&self) -> usize {
        self.gate.0.lock().unwrap().1
    }

    fn pass(&self) {
        let (gate, opened) = &self.gate;
        let mut g = gate.lock().unwrap();
        g.1 += 1;
        // Not for ever, or a law that fails would never end.
        let (mut g, _) = opened.wait_timeout_while(g, HELD, |g| g.0).unwrap();
        g.1 -= 1;
    }
}

impl Memory for Held {
    fn add(&self, owner: &Owner, doc: &Doc) -> Result<(), memory::Fail> {
        self.local.add(owner, doc)
    }

    fn search_words(&self, o: &Owner, words: &str, n: usize) -> Result<Vec<Hit>, memory::Fail> {
        self.local.search_words(o, words, n)
    }

    fn search_meaning(&self, o: &Owner, words: &str, n: usize) -> Result<Vec<Hit>, memory::Fail> {
        self.local.search_meaning(o, words, n)
    }

    fn remove(&self, owner: &Owner, factory: &str, cid: &str) -> Result<(), memory::Fail> {
        self.pass();
        self.local.remove(owner, factory, cid)
    }

    fn clear(&self, owner: &Owner, factories: Option<&[&str]>) -> Result<(), memory::Fail> {
        self.pass();
        self.local.clear(owner, factories)
    }
}

/// A model that says one thing, or nothing, ever.
#[derive(Default)]
pub struct Speaks {
    pub hangs: AtomicBool,
    pub asked: AtomicUsize,
}

impl Model for Speaks {
    fn ask<'a>(
        &'a self,
        _messages: &'a [Message],
        _tools: &'a [ToolSpec],
    ) -> Fut<'a, Result<Answer, Failure>> {
        Box::pin(async move {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if self.hangs.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            Ok(Answer {
                text: Some("Yes.".to_owned()),
                calls: Vec::new(),
                tokens: 10,
                cut: false,
            })
        })
    }
}

/// The machine's own source of ids. The next one asked for can be held: the
/// sign-in that a cookie is for asks for it as its last step, while no other
/// one may take that step.
#[derive(Default)]
pub struct Ids {
    /// Whether the next one is held, and how many are.
    gate: Mutex<(bool, usize)>,
    opened: Condvar,
}

impl Ids {
    pub fn hold_next(&self) {
        self.gate.lock().unwrap().0 = true;
    }

    pub fn let_go(&self) {
        *self.gate.lock().unwrap() = (false, 0);
        self.opened.notify_all();
    }

    pub fn held(&self) -> usize {
        self.gate.lock().unwrap().1
    }
}

impl Random for Ids {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Failed> {
        let mut gate = self.gate.lock().unwrap();
        if std::mem::take(&mut gate.0) {
            gate.1 = 1;
            // Not for ever, or a law that fails would never end.
            drop(self.opened.wait_timeout_while(gate, HELD, |g| g.1 > 0));
        } else {
            drop(gate);
        }
        obeya::random::System.fill(bytes)
    }
}

/// A body that never comes.
struct Never;

impl hyper::body::Body for Never {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<hyper::body::Frame<Bytes>, Self::Error>>> {
        std::task::Poll::Pending
    }
}

pub struct World {
    pub app: Arc<App>,
    pub industry: Arc<Plays>,
    pub memory: Arc<Held>,
    pub model: Arc<Speaks>,
    pub ids: Arc<Ids>,
    logged: Arc<Mutex<Vec<String>>>,
    heard: Arc<Heard>,
    dir: Dir,
    clock: Clock,
}

/// The store of a world that is stopped.
pub struct Stopped {
    dir: Dir,
    clock: Clock,
}

impl Stopped {
    pub fn state(&self) -> PathBuf {
        self.dir.0.join("state")
    }

    pub fn up(self) -> World {
        World::by(self.clock, self.dir, &["acme", "beta"], |i| i)
    }
}

/// The store's clock: when the world was made, and what it shows now.
#[derive(Clone)]
struct Clock(i64, Arc<AtomicI64>);

pub struct Got {
    pub status: u16,
    pub body: Value,
    cookie: Option<String>,
}

impl Got {
    /// The cookie of a sign-in that was let in.
    pub fn cookie(&self) -> String {
        let said = format!("no session: {} {}", self.status, self.body);
        assert_eq!(self.status, 200, "{said}");
        self.cookie.clone().expect(&said)
    }
}

impl World {
    pub fn new() -> World {
        World::at(World::dir(), &["acme", "beta"], |i| i)
    }

    /// Obeya on an industry that leaves the port's default as it is.
    pub fn bare() -> World {
        World::at(World::dir(), &["acme", "beta"], |i| Arc::new(Bare(i)))
    }

    /// Obeya on a store that one from before accounts has left, just raised:
    /// each of `people` has the chat `cid` in acme, a watch row for it and
    /// the shared command `check` with `text`, and the copy has them too.
    pub fn raised(people: &[(&str, &str, &str)]) -> World {
        let dir = World::dir();
        let state = dir.0.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let db = rusqlite::Connection::open(state.join("obeya.db")).unwrap();
        db.execute_batch(
            "CREATE TABLE people (key TEXT PRIMARY KEY, login TEXT NOT NULL, seen INTEGER NOT NULL);
             CREATE TABLE watch (key TEXT NOT NULL, factory TEXT NOT NULL, issue INTEGER NOT NULL,
               cid TEXT NOT NULL, PRIMARY KEY (key, factory, issue, cid)) WITHOUT ROWID;
             CREATE INDEX watch_issue ON watch (factory, issue);
             CREATE TABLE commands (factory TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL,
               by TEXT NOT NULL, cid TEXT, at INTEGER NOT NULL,
               PRIMARY KEY (factory, name, by)) WITHOUT ROWID;
             PRAGMA user_version = 1;",
        )
        .unwrap();
        let keys = World::dir();
        let keys = SqliteStore::open(&keys.0, obeya::clock::now_ms).unwrap();
        for (login, cid, text) in people {
            let key = keys.owner(login).unwrap();
            db.execute("INSERT INTO people VALUES (?1, ?2, 5)", [key.key(), login])
                .unwrap();
            db.execute(
                "INSERT INTO watch VALUES (?1, 'acme', 431, ?2)",
                [key.key(), cid],
            )
            .unwrap();
            db.execute(
                "INSERT INTO commands VALUES ('acme', 'check', ?1, ?2, NULL, 5)",
                [text, login],
            )
            .unwrap();
        }
        drop(db);
        let s = SqliteStore::open(&state, obeya::clock::now_ms).unwrap();
        for (login, cid, text) in people {
            let owner = s.owner(login).unwrap();
            s.make_chat(&owner, "acme", cid, ChatKind::Wizard, None, None, 5)
                .unwrap()
                .unwrap();
            let command = Command {
                name: "check".to_owned(),
                text: (*text).to_owned(),
                by: None,
                cid: None,
                shared: true,
                builtin: false,
            };
            s.save_command(&owner, "acme", &command, 5).unwrap();
        }
        drop(s);
        let w = World::at(dir, &["acme", "beta"], |i| i);
        for (login, ..) in people {
            w.industry
                .is(&format!("old-{login}"), login, AccountSaid::default());
        }
        w
    }

    /// The rights of the copy of the shared file.
    pub fn copy_is(&self, mode: u32) {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(self.copy(), mode).unwrap();
    }

    fn copy(&self) -> PathBuf {
        self.state().join("obeya.db.before-2")
    }

    /// Whether `word` is in the bytes of the copy.
    pub fn copy_holds(&self, word: &str) -> bool {
        let bytes = std::fs::read(self.copy()).unwrap();
        bytes.windows(word.len()).any(|w| w == word.as_bytes())
    }

    /// Takes the command `check` out of the own file of who goes by `login`
    /// alone.
    pub fn forgets_command(&self, login: &str) {
        let s = SqliteStore::open(&self.state(), obeya::clock::now_ms).unwrap();
        let owner = s.owner(login).unwrap();
        assert!(s.remove_command(&owner, "acme", "check").unwrap());
    }

    fn dir() -> Dir {
        let n = DIRS.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("obeya-acct-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    /// Obeya started again on the same store, serving `factories`.
    pub fn again(self, factories: &[&str]) -> World {
        let World {
            app, dir, clock, ..
        } = self;
        drop(app);
        World::by(clock, dir, factories, |i| i)
    }

    /// Obeya stopped, with its store left as it is.
    pub fn down(self) -> Stopped {
        let World {
            app, dir, clock, ..
        } = self;
        drop(app);
        Stopped { dir, clock }
    }

    /// Obeya started again after the store was put back to its copy, as the
    /// way back is described, and an Obeya from before accounts has served
    /// it: with that one each of `wrote`, a login and a chat id, made a chat
    /// in acme.
    pub fn back_and_up_again(self, wrote: &[(&str, &str)]) -> World {
        let state = self.state();
        let World {
            app, dir, clock, ..
        } = self;
        drop(app);
        for end in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(state.join(format!("obeya.db{end}")));
        }
        std::fs::rename(state.join("obeya.db.before-2"), state.join("obeya.db")).unwrap();
        let db = rusqlite::Connection::open(state.join("obeya.db")).unwrap();
        for (login, cid) in wrote {
            // A person's own file is the same for both. One that is there
            // already is written in, beside a shared file of its own.
            let aside = World::dir();
            let people = aside.0.join("people");
            std::fs::create_dir(&people).unwrap();
            let s = SqliteStore::open(&aside.0, obeya::clock::now_ms).unwrap();
            let owner = s.owner(login).unwrap();
            let file = |of: &Path| of.join(owner.key()).with_extension("db");
            let own = state.join("people");
            if file(&own).exists() {
                std::fs::copy(file(&own), file(&people)).unwrap();
            }
            s.make_chat(&owner, "acme", cid, ChatKind::Wizard, None, None, 5)
                .unwrap()
                .unwrap();
            drop(s);
            std::fs::copy(file(&people), file(&own)).unwrap();
            db.execute(
                "INSERT INTO people (key, login, seen) VALUES (?1, ?2, 6)
                 ON CONFLICT (key) DO UPDATE SET seen = excluded.seen",
                [owner.key(), login],
            )
            .unwrap();
        }
        drop(db);
        World::by(clock, dir, &["acme", "beta"], |i| i)
    }

    /// Sets the store's clock to `days` after the world was made.
    pub fn day(&self, days: i64) {
        let at = self.clock.0 + days * 86_400_000;
        self.clock.1.store(at, Ordering::SeqCst);
    }

    /// The store's clock shows that day right before it answers the next
    /// `question`.
    pub fn day_comes_before(&self, question: &'static str, days: i64) {
        let (at, shows) = (self.clock.0 + days * 86_400_000, Arc::clone(&self.clock.1));
        self.heard
            .before(question, move || shows.store(at, Ordering::SeqCst));
    }

    /// The store's clock goes on for `n` minutes.
    pub fn minutes(&self, n: i64) {
        self.clock.1.fetch_add(n * 60_000, Ordering::SeqCst);
    }

    fn at(dir: Dir, factories: &[&str], asked: fn(Arc<Plays>) -> Arc<dyn Industry>) -> World {
        let now = obeya::clock::now_ms();
        World::by(Clock(now, Arc::new(now.into())), dir, factories, asked)
    }

    fn by(
        clock: Clock,
        dir: Dir,
        factories: &[&str],
        asked: fn(Arc<Plays>) -> Arc<dyn Industry>,
    ) -> World {
        let shows = Arc::clone(&clock.1);
        let now = move || shows.load(Ordering::SeqCst);
        let stores = SqliteStore::open(&dir.0.join("state"), now).unwrap();
        let heard = Arc::new(Heard::beside(stores));
        let stores: Arc<dyn Store> = heard.clone();
        let industry = Arc::new(Plays {
            rest: FixtureIndustry(Arc::new(Sample::new())),
            people: Mutex::default(),
            access: Mutex::default(),
            asked: Mutex::default(),
            hints: Mutex::default(),
            yes: tokio::sync::Semaphore::new(0),
            moved: Mutex::default(),
            filing_waits: AtomicBool::new(false),
            files: tokio::sync::Semaphore::new(0),
            no_hints: AtomicBool::new(false),
            releases_hang: AtomicBool::new(false),
            hanging: AtomicUsize::new(0),
        });
        let memory = Arc::new(Held {
            local: LocalMemory::new(stores.clone()),
            gate: Default::default(),
        });
        let model = Arc::new(Speaks::default());
        let ids = Arc::new(Ids::default());
        let mut site = obeya::fixture::site("obeya.example.org", None);
        site.factories = factories
            .iter()
            .map(|f| ((*f).to_owned(), Factory { dashboard: None }))
            .collect();
        let logged = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&logged);
        let app = App::new(
            site,
            asked(industry.clone()),
            |i| Arc::new(Keeper::new(i)),
            model.clone(),
            memory.clone(),
            stores,
            Some(Secret::new(KEY)),
        )
        .with_random(ids.clone())
        .with_door(Door {
            key: KEY_HEADER,
            session: SESSION_HEADER,
            framed: FRAMED_HEADER,
            relay: RELAY_HEADER,
        })
        .with_log(move |said| into.lock().unwrap().push(said.to_string()));
        World {
            app: Arc::new(app),
            industry,
            memory,
            model,
            ids,
            logged,
            heard,
            dir,
            clock,
        }
    }

    /// What the store was asked since this was last called, in order.
    pub fn heard(&self) -> Vec<String> {
        self.heard.taken()
    }

    pub fn state(&self) -> PathBuf {
        self.dir.0.join("state")
    }

    async fn send(&self, req: hyper::http::request::Builder, body: Option<Value>) -> Got {
        let b = body.map(|b| b.to_string()).unwrap_or_default();
        let req = req.body(Full::new(Bytes::from(b))).unwrap();
        let r = Arc::clone(&self.app).handle(req).await;
        let status = r.status().as_u16();
        let cookie = r.headers().get("set-cookie").map(|c| {
            let c = c.to_str().unwrap();
            c.split(';').next().unwrap().to_owned()
        });
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        Got {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            cookie,
        }
    }

    pub async fn call(&self, m: Method, path: &str, body: Option<Value>, cookie: &str) -> Got {
        let req = Request::builder().method(m).uri(path);
        let req = req.header("origin", URL).header("cookie", cookie);
        self.send(req, body).await
    }

    /// The status of a call whose body never comes.
    pub async fn never_sent(&self, path: &str, cookie: &str) -> u16 {
        let req = Request::builder().method(Method::POST).uri(path);
        let req = req.header("origin", URL).header("cookie", cookie);
        let req = req.body(Never).unwrap();
        Arc::clone(&self.app).handle(req).await.status().as_u16()
    }

    /// A read through industry's door, as the person of `frame`.
    pub async fn at_door(&self, frame: &str, path: &str) -> Got {
        let req = Request::builder().uri(path);
        let req = req.header(KEY_HEADER, KEY).header(SESSION_HEADER, frame);
        self.send(req, None).await
    }

    /// Signs the person of industry's session `frame` in.
    pub async fn sign_in(&self, frame: &str) -> Got {
        let ask = json!({"code": frame, "verifier": "v".repeat(43)});
        self.call(Method::POST, "/api/session", Some(ask), "").await
    }

    /// Signs `login` in as an industry without accounts names them, and
    /// makes a chat of theirs in `factory`: their cookie, and its id.
    pub async fn earlier(&self, login: &str, factory: &str) -> (String, String) {
        let frame = format!("old-{login}");
        self.industry.is(&frame, login, AccountSaid::default());
        let cookie = self.sign_in(&frame).await.cookie();
        let cid = self.chat(&cookie, factory).await;
        (cookie, cid)
    }

    pub async fn chat(&self, cookie: &str, factory: &str) -> String {
        let path = format!("/api/f/{factory}/chats");
        let r = self
            .call(Method::POST, &path, Some(json!({})), cookie)
            .await;
        assert_eq!(r.status, 201, "{}", r.body);
        r.body["chat"]["cid"].as_str().unwrap().to_owned()
    }

    /// The status of a read of chat `cid`.
    pub async fn reads(&self, cookie: &str, factory: &str, cid: &str) -> u16 {
        let path = format!("/api/f/{factory}/chats/{cid}");
        self.call(Method::GET, &path, None, cookie).await.status
    }

    /// A live stream of factory acme.
    pub async fn live(&self, cookie: &str) -> Out {
        let req = Request::builder()
            .uri("/api/f/acme/live")
            .header("cookie", cookie)
            .body(Full::new(Bytes::new()))
            .unwrap();
        let r = Arc::clone(&self.app).handle(req).await;
        assert_eq!(r.status(), 200);
        r.into_body()
    }

    /// The same through industry's door, for the person of `frame`.
    pub async fn live_at_door(&self, frame: &str) -> Out {
        let req = Request::builder()
            .uri("/api/f/acme/live")
            .header(KEY_HEADER, KEY)
            .header(SESSION_HEADER, frame)
            .body(Full::new(Bytes::new()))
            .unwrap();
        let r = Arc::clone(&self.app).handle(req).await;
        assert_eq!(r.status(), 200);
        r.into_body()
    }

    /// Keeps a line in chat `cid` of who goes by `login` alone, said while
    /// its ticket was frozen and not answered yet.
    pub fn waits_in(&self, login: &str, cid: &str) {
        let s = SqliteStore::open(&self.state(), obeya::clock::now_ms).unwrap();
        let data = LineData {
            queued: Some(Queued::Waiting),
            ..LineData::default()
        };
        let owner = s.owner(login).unwrap();
        s.append(&owner, cid, 6, Speaker::Person, "Is it done?", data)
            .unwrap();
    }

    /// The lock that a call holds while it changes the attachments of who
    /// goes by `login`, taken by another process.
    pub fn attachments_held(&self, login: &str) -> std::fs::File {
        let db = rusqlite::Connection::open(self.state().join("obeya.db")).unwrap();
        let sql = "SELECT key FROM people WHERE login = ?1";
        let key: String = db.query_row(sql, [login], |r| r.get(0)).unwrap();
        let path = self.state().join("people").join(key);
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path.with_extension("files-lock"))
            .unwrap();
        file.lock().unwrap();
        file
    }

    /// What the shared file of the store answers `sql`.
    pub fn count(&self, sql: &str) -> i64 {
        let db = rusqlite::Connection::open(self.state().join("obeya.db")).unwrap();
        db.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    /// How many files belong to an account.
    pub fn numbered(&self) -> i64 {
        self.count("SELECT count(*) FROM people WHERE account IS NOT NULL")
    }

    /// The file of who goes by `login`, in the hands of another process that
    /// writes in it: Obeya's own calls to it hold it, and wait.
    pub fn is_written(&self, login: &str) -> rusqlite::Connection {
        let db = rusqlite::Connection::open(self.state().join("obeya.db")).unwrap();
        let key: String = db
            .query_row("SELECT key FROM people WHERE login = ?1", [login], |r| {
                r.get(0)
            })
            .unwrap();
        let path = self.state().join("people").join(key).with_extension("db");
        let own = rusqlite::Connection::open(path).unwrap();
        own.execute_batch("BEGIN IMMEDIATE").unwrap();
        own
    }

    /// Puts a draft into chat `cid` of who goes by `login` alone: the chat's
    /// version with it.
    pub fn draft(&self, login: &str, cid: &str) -> u32 {
        let s = SqliteStore::open(&self.state(), obeya::clock::now_ms).unwrap();
        let draft = Draft {
            kind: DraftKind::Problem,
            title: "A title".to_owned(),
            body: "What is wrong.".to_owned(),
            epic: None,
            split: false,
            subs: Vec::new(),
            filed: None,
            shaped: None,
        };
        let owner = s.owner(login).unwrap();
        s.set_draft(&owner, cid, Some(&draft)).unwrap()
    }

    /// Changes the shared file of the store as `sql` says.
    pub fn shared(&self, sql: &str) {
        let db = rusqlite::Connection::open(self.state().join("obeya.db")).unwrap();
        db.execute_batch(sql).unwrap();
    }

    /// The server's log lines that hold `part`.
    pub fn logged(&self, part: &str) -> Vec<String> {
        let all = self.logged.lock().unwrap();
        all.iter().filter(|l| l.contains(part)).cloned().collect()
    }
}

pub fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/account-samples")
}
