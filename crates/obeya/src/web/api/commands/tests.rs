//! Of two presses of one person on their commands the last one holds. Which
//! comes first is made certain here: a press is held up where it has read
//! and has not yet written, which only the app's own tests can do.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::BodyExt as _;
use obeya_core::answers::{
    Access, Answered, Applied, Board, Changed, Closed, Comment, Console, Filed, Flow, Hint, Me,
    Placed, Planned, ReleasePressed, ReportCan, Reported, SignedOut, Skills, Taken, TextAdded,
    Ticket, Tickets, View,
};
use obeya_core::asks::{
    ApplyAsk, ChangeAsk, Close, CommentAsk, FileAsk, MoveAsk, Press as TicketPress, ReleaseKind,
    ReportAsk,
};
use obeya_core::outcomes::{Down, Fail};
use obeya_port::Fut;
use obeya_port::industry::{Asker, Feed, Industry, On, Stream};
use obeya_port::memory::{self, Doc, Hit, Memory};
use obeya_port::model::{Answer, Failure, Message, Model, ToolSpec};
use obeya_port::store::{Action, ChatKind, Owner};
use tokio::task::JoinHandle;

use super::super::super::chat;
use super::super::super::file_calls::PLACE_WAIT;
use super::*;
use crate::config::{Config, Factory, Limits, MemoryKind, Obeya, WorkshopReach};

const TEXT: &str = "Look at it twice.";
const CID: &str = "h2j4k6m8n";

/// Industry, a stream and a model that no press on a command asks.
struct Never;

macro_rules! never_asked {
    ($($name:ident($($arg:ident: $of:ty),*) -> $out:ty;)*) => {
        $(fn $name<'a>(&'a self, $(_: $of),*) -> Fut<'a, $out> {
            unreachable!("{} is asked", stringify!($name))
        })*
    };
}

impl Industry for Never {
    never_asked! {
        access(on: On<'a>) -> Result<Access, Fail>;
        take(code: &'a str, verifier: &'a str) -> Result<Taken, Fail>;
        me(session: &'a str) -> Result<Me, Fail>;
        sign_out(session: &'a str) -> Result<SignedOut, Fail>;
        tickets(on: On<'a>) -> Result<Tickets, Fail>;
        releases(on: On<'a>) -> Result<Board, Fail>;
        ticket(on: On<'a>, n: u64) -> Result<Ticket, Fail>;
        console(on: On<'a>, n: u64, offset: Option<u64>) -> Result<Console, Fail>;
        flow(on: On<'a>, n: u64) -> Result<Flow, Fail>;
        may_report(on: On<'a>) -> Result<ReportCan, Fail>;
        skills(on: On<'a>) -> Result<Skills, Fail>;
        hints(on: On<'a>) -> Result<tokio::sync::mpsc::Receiver<Hint>, Down>;
        plan(on: On<'a>) -> Result<Answered<Planned>, Fail>;
        apply(on: On<'a>, ask: &'a ApplyAsk) -> Result<Answered<Applied>, Fail>;
        move_unit(on: On<'a>, ask: &'a MoveAsk) -> Result<Answered<Placed>, Fail>;
        prepare(on: On<'a>, kind: ReleaseKind) -> Result<Answered<ReleasePressed>, Fail>;
        release(on: On<'a>, kind: ReleaseKind) -> Result<Answered<ReleasePressed>, Fail>;
        press(on: On<'a>, n: u64, press: &'a TicketPress) -> Result<Answered<View>, Fail>;
        close(on: On<'a>, n: u64, close: &'a Close) -> Result<Closed, Fail>;
        add_point(on: On<'a>, n: u64, point: &'a str) -> Result<TextAdded, Fail>;
        change(on: On<'a>, n: u64, ask: &'a ChangeAsk) -> Result<Changed, Fail>;
        comment(on: On<'a>, n: u64, ask: &'a CommentAsk) -> Result<Comment, Fail>;
        file(on: On<'a>, ask: &'a FileAsk) -> Result<Filed, Fail>;
        report(on: On<'a>, ask: &'a ReportAsk) -> Result<Reported, Fail>;
    }
}

impl Stream for Never {
    never_asked! { keep(asker: Arc<dyn Asker>, factory: &'a str) -> Feed; }
}

impl Model for Never {
    never_asked! {
        ask(messages: &'a [Message], tools: &'a [ToolSpec]) -> Result<Answer, Failure>;
    }
}

/// Memory that takes what it hears and finds nothing.
struct Empty;

impl Memory for Empty {
    fn add(&self, _: &Owner, _: &Doc) -> Result<(), memory::Fail> {
        Ok(())
    }
    fn search_words(&self, _: &Owner, _: &str, _: usize) -> Result<Vec<Hit>, memory::Fail> {
        Ok(Vec::new())
    }
    fn search_meaning(&self, _: &Owner, _: &str, _: usize) -> Result<Vec<Hit>, memory::Fail> {
        Ok(Vec::new())
    }
    fn remove(&self, _: &Owner, _: &str, _: &str) -> Result<(), memory::Fail> {
        Ok(())
    }
    fn clear(&self, _: &Owner, _: Option<&[&str]>) -> Result<(), memory::Fail> {
        Ok(())
    }
}

fn config() -> Config {
    Config {
        obeya: Obeya {
            listen: "127.0.0.1:8766".parse().expect("an address"),
            url: "http://obeya.example.org".to_owned(),
            model: "m".to_owned(),
            pool: "p".to_owned(),
            limits: Limits::default(),
            attachments: true,
            memory: MemoryKind::Local,
            experimental: false,
        },
        gateway_url: "http://gateway.example.org".to_owned(),
        workshop: WorkshopReach {
            url: "http://industry.example.org".to_owned(),
            landing: "http://industry.example.org".to_owned(),
        },
        industry_version: (),
        industry_apis: Default::default(),
        factories: [("acme".to_owned(), Factory { dashboard: None })].into(),
    }
}

/// An app over a store of its own, and two people in it.
struct Room {
    app: Arc<App>,
    one: Who,
    two: Who,
    dir: PathBuf,
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// What the tests read of an answer.
#[derive(Debug, Default, Deserialize)]
struct Said {
    error: Option<String>,
    command: Option<Shown>,
}

#[derive(Debug, Deserialize)]
struct Shown {
    shared: bool,
}

type Press = JoinHandle<(u16, Said)>;

fn body(said: impl ToString) -> Body {
    Body::of(&Bytes::from(said.to_string())).expect("an object")
}

async fn read(r: R) -> (u16, Said) {
    let status = r.status().as_u16();
    let bytes = r.into_body().collect().await.expect("it is whole");
    let said = serde_json::from_slice(&bytes.to_bytes());
    (status, said.expect("it reads"))
}

/// The end of a press, which comes.
async fn ends(press: Press) -> (u16, Said) {
    let end = tokio::time::timeout(Duration::from_secs(30), press).await;
    end.expect("it ends").expect("it does not die")
}

impl Room {
    fn new() -> Room {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let n = MADE.fetch_add(1, Ordering::SeqCst);
        let name = format!("obeya-order-{}-{n}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).expect("a folder of its own");
        let stores = obeya_store::SqliteStore::open(&dir, || 100).expect("the store opens");
        let app = App::new(
            config(),
            Arc::new(Never),
            |_| Arc::new(Never),
            Arc::new(Never),
            Arc::new(Empty),
            Arc::new(stores),
            None,
        );
        let who = |login: &str| Who {
            owner: app.stores.owner(login).expect("they are known"),
            id: String::new(),
            industry: String::new(),
        };
        let (one, two) = (who("person-1"), who("person-2"));
        let app = Arc::new(app);
        Room { app, one, two, dir }
    }

    /// `/check` of `who`'s, shared or not.
    async fn has(&self, who: &Who, shared: bool) {
        assert_eq!(ends(self.adds(who, shared)).await.0, 201);
    }

    fn adds(&self, who: &Who, shared: bool) -> Press {
        let (app, who) = (Arc::clone(&self.app), who.clone());
        let said = body(json!({"name": "check", "text": TEXT, "shared": shared}));
        tokio::spawn(async move { read(add_command(&app, &who, "acme", &said).await).await })
    }

    fn shares(&self, who: &Who, shared: bool) -> Press {
        let (app, who) = (Arc::clone(&self.app), who.clone());
        let said = body(json!({"shared": shared}));
        tokio::spawn(
            async move { read(share_command(&app, &who, "acme", "check", &said).await).await },
        )
    }

    fn deletes(&self, who: &Who) -> Press {
        let (app, who) = (Arc::clone(&self.app), who.clone());
        tokio::spawn(async move { read(remove_command(&app, &who, "acme", "check").await).await })
    }

    /// The next press that has read stays there until it is told to go on,
    /// or for half a minute.
    fn holds_the_next(&self) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (came, is_there) = mpsc::channel();
        let (go, goes) = mpsc::channel();
        self.app.command_presses.read.set(move || {
            let _ = came.send(());
            let _ = goes.recv_timeout(Duration::from_secs(30));
        });
        (is_there, go)
    }

    /// `press`, once it has come to where [`Room::holds_the_next`] holds it.
    async fn held(&self, press: impl FnOnce() -> Press) -> (Press, mpsc::Sender<()>) {
        let (is_there, go) = self.holds_the_next();
        let press = press();
        until(|| is_there.try_recv().is_ok()).await;
        (press, go)
    }

    /// `press`, made while another one of `who`'s is held up: it waits, and
    /// is given the time to do all that it would do if it did not.
    async fn waits(&self, who: &Who, press: impl FnOnce() -> Press) -> Press {
        let press = press();
        until(|| self.app.command_presses.count(&who.owner) == 2 || press.is_finished()).await;
        for _ in 0..60 {
            assert!(!press.is_finished(), "it did not wait for the one before");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        press
    }

    /// The texts that the team sees.
    fn team(&self) -> Vec<String> {
        let all = self.app.stores.shared_commands("acme").expect("it reads");
        all.into_iter().map(|c| c.text).collect()
    }

    /// Whether `who`'s own page says that `/check` is shared.
    fn says(&self, owner: &Owner) -> Option<bool> {
        let all = self.app.stores.commands(owner, "acme").expect("it reads");
        all.iter().find(|c| c.name == "check").map(|c| c.shared)
    }
}

/// Goes on when `is_so`, which comes.
async fn until(is_so: impl Fn() -> bool) {
    for _ in 0..4_000 {
        if is_so() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("it does not come");
}

#[tokio::test]
async fn a_stop_after_a_share_that_is_under_way_holds() {
    let r = Room::new();
    r.has(&r.one, false).await;
    let (share, go) = r.held(|| r.shares(&r.one, true)).await;
    let stop = r.waits(&r.one, || r.shares(&r.one, false)).await;
    go.send(()).expect("it goes on");
    assert_eq!(ends(share).await.0, 200);
    let (status, said) = ends(stop).await;
    let shared = said.command.map(|c| c.shared);
    assert_eq!((status, shared), (200, Some(false)));
    assert_eq!(r.team(), Vec::<String>::new());
    assert_eq!(r.says(&r.one.owner), Some(false));
    assert_eq!(r.app.command_presses.people(), 0, "no lock is left");
}

#[tokio::test]
async fn a_delete_after_a_share_that_is_under_way_holds() {
    let r = Room::new();
    r.has(&r.one, false).await;
    let (share, go) = r.held(|| r.shares(&r.one, true)).await;
    let delete = r.waits(&r.one, || r.deletes(&r.one)).await;
    go.send(()).expect("it goes on");
    assert_eq!(ends(share).await.0, 200);
    assert_eq!(ends(delete).await.0, 200);
    assert_eq!(r.team(), Vec::<String>::new());
    assert_eq!(r.says(&r.one.owner), None);
}

#[tokio::test]
async fn a_share_after_a_stop_that_is_under_way_holds() {
    let r = Room::new();
    r.has(&r.one, true).await;
    let (stop, go) = r.held(|| r.shares(&r.one, false)).await;
    let share = r.waits(&r.one, || r.shares(&r.one, true)).await;
    go.send(()).expect("it goes on");
    assert_eq!(ends(stop).await.0, 200);
    assert_eq!(ends(share).await.0, 200);
    assert_eq!(r.team(), [TEXT]);
    assert_eq!(r.says(&r.one.owner), Some(true));
}

/// A share that comes after a delete finds nothing to share.
#[tokio::test]
async fn a_share_after_a_delete_that_is_under_way_shares_nothing() {
    let r = Room::new();
    r.has(&r.one, true).await;
    let (delete, go) = r.held(|| r.deletes(&r.one)).await;
    let share = r.waits(&r.one, || r.shares(&r.one, true)).await;
    go.send(()).expect("it goes on");
    assert_eq!(ends(delete).await.0, 200);
    assert_eq!(ends(share).await.0, 404);
    assert_eq!(r.team(), Vec::<String>::new());
    assert_eq!(r.says(&r.one.owner), None);
}

/// The page that shared goes away. The share itself goes on, and what is
/// pressed next still waits for it.
#[tokio::test]
async fn a_share_whose_request_went_away_still_has_its_turn() {
    let r = Room::new();
    r.has(&r.one, false).await;
    let (share, go) = r.held(|| r.shares(&r.one, true)).await;
    share.abort();
    assert!(share.await.expect_err("it went away").is_cancelled());
    let stop = r.waits(&r.one, || r.shares(&r.one, false)).await;
    go.send(()).expect("it goes on");
    assert_eq!(ends(stop).await.0, 200);
    assert_eq!(r.team(), Vec::<String>::new());
    assert_eq!(r.says(&r.one.owner), Some(false));
}

/// One that goes away while it waits does nothing later and is not waited
/// for.
#[tokio::test]
async fn a_press_that_goes_away_while_it_waits_does_nothing() {
    let r = Room::new();
    r.has(&r.one, false).await;
    let (stop, go) = r.held(|| r.shares(&r.one, false)).await;
    let share = r.waits(&r.one, || r.shares(&r.one, true)).await;
    share.abort();
    assert!(share.await.expect_err("it went away").is_cancelled());
    assert_eq!(r.app.command_presses.count(&r.one.owner), 1);
    go.send(()).expect("it goes on");
    assert_eq!(ends(stop).await.0, 200);
    until(|| r.app.command_presses.people() == 0).await;
    assert_eq!(r.team(), Vec::<String>::new());
}

#[tokio::test]
async fn nobody_waits_for_another_persons_press() {
    let r = Room::new();
    r.has(&r.one, false).await;
    r.has(&r.two, false).await;
    let (share, go) = r.held(|| r.shares(&r.one, true)).await;
    for shared in [true, false, true] {
        assert_eq!(ends(r.shares(&r.two, shared)).await.0, 200);
    }
    assert!(!share.is_finished());
    assert_eq!(r.team(), [TEXT], "person-2's");
    go.send(()).expect("it goes on");
    assert_eq!(ends(share).await.0, 200);
    assert_eq!(r.team(), [TEXT, TEXT]);
}

/// A press waits as long as it would for a place. Then it says that it was
/// not done, and it is not done later.
#[tokio::test]
async fn a_press_that_waited_its_time_says_so_and_does_nothing_later() {
    let r = Room::new();
    r.has(&r.one, false).await;
    let turn = r.app.command_presses.turn(&r.one.owner).await;
    assert!(turn.is_some());
    tokio::time::pause();
    let share = r.shares(&r.one, true);
    let settle = async || {
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
    };
    settle().await;
    tokio::time::advance(PLACE_WAIT - Duration::from_millis(10)).await;
    settle().await;
    assert!(!share.is_finished(), "it waits its whole time");
    tokio::time::advance(Duration::from_millis(20)).await;
    settle().await;
    assert!(share.is_finished(), "the wait has an end");
    tokio::time::resume();
    let (status, said) = ends(share).await;
    let why = said.error.unwrap_or_default();
    assert_eq!(status, 500);
    assert!(why.ends_with("Try again soon."), "{why}");
    drop(turn);
    assert_eq!(r.app.command_presses.people(), 0);
    assert_eq!(r.team(), Vec::<String>::new());
    assert_eq!(r.says(&r.one.owner), Some(false));
}

/// What is shared is the text of the row when its turn comes.
#[tokio::test]
async fn a_share_that_waited_shares_the_text_as_it_is_now() {
    let r = Room::new();
    r.has(&r.one, false).await;
    let turn = r.app.command_presses.turn(&r.one.owner).await;
    let share = r.waits(&r.one, || r.shares(&r.one, true)).await;
    let own = r.app.stores.commands(&r.one.owner, "acme");
    let mut c = own.expect("it reads").remove(0);
    c.text = "Look at it once.".to_owned();
    let saved = r.app.stores.save_command(&r.one.owner, "acme", &c, 101);
    saved.expect("it is another text");
    drop(turn);
    assert_eq!(ends(share).await.0, 200);
    assert_eq!(r.team(), ["Look at it once."]);
}

/// Every way to a person's commands waits for the press before it: one
/// added, and what the helper does with them in a chat.
#[tokio::test]
async fn a_command_is_added_and_defined_and_shared_in_a_chat_in_its_turn() {
    let r = Room::new();
    let (app, owner) = (Arc::clone(&r.app), r.one.owner.clone());
    let turn = app.command_presses.turn(&owner).await;
    let add = r.waits(&r.one, || r.adds(&r.one, true)).await;
    assert_eq!(r.says(&owner), None);
    drop(turn);
    assert_eq!(ends(add).await.0, 201);
    assert_eq!(r.team(), [TEXT]);

    let made = app
        .stores
        .make_chat(&owner, "acme", CID, ChatKind::Wizard, None, None, 100);
    made.expect("it is made").expect("it is a new one");
    let turn = app.command_presses.turn(&owner).await;
    let define = r
        .waits(&r.one, || {
            let (app, owner) = (Arc::clone(&app), owner.clone());
            let text = "/define again: Look at it again.".to_owned();
            tokio::spawn(async move {
                chat::respond(app, owner, "acme".to_owned(), CID.to_owned(), 1, text).await;
                (0, Said::default())
            })
        })
        .await;
    let named = |name: &str| {
        let own = app.stores.commands(&owner, "acme").expect("it reads");
        own.into_iter().find(|c| c.name == name).map(|c| c.shared)
    };
    assert_eq!(named("again"), None);
    drop(turn);
    ends(define).await;
    assert_eq!(named("again"), Some(false));

    let lines = app.stores.lines(&owner, CID).expect("they read");
    let line = lines.into_iter().next_back().expect("the helper's answer");
    let choices = line.data.choices.as_ref().expect("it offers something");
    let share = choices
        .items
        .iter()
        .find(|c| matches!(&c.action, Action::Share { name } if name == "again"));
    let id = share.expect("to share it").id.clone();
    let turn = app.command_presses.turn(&owner).await;
    let shares = r
        .waits(&r.one, || {
            let (app, who) = (Arc::clone(&app), r.one.clone());
            tokio::spawn(async move {
                let done = chat::choose(&app, &who, "acme", CID, line, &id).await;
                (u16::from(done.is_ok()), Said::default())
            })
        })
        .await;
    assert_eq!(r.team(), [TEXT]);
    drop(turn);
    assert_eq!(ends(shares).await.0, 1);
    assert_eq!(r.team().len(), 2);
    assert_eq!(named("again"), Some(true));
}
