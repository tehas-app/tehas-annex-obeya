//! A chat made while a history is cleared goes with it, and its page is not
//! told (tehas-8d, 2026-11-29T10:28Z). So every call that page can still
//! make on that chat fails and writes nothing. These tests ask through the
//! page's own API, over the real store, and compare all that it keeps.
//!
//! The clearing is held where it has listed the chats, and memory has not
//! yet forgotten anything. No test sleeps to force an order. Each runtime
//! has several threads, so a clearing can be held on one of them too.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use hyper::Method;
use obeya_core::asks::DraftKind;
use obeya_port::store::{Act, Action, Choice, Choices, Draft, LineData, Press, Speaker};
use serde_json::{Value, json};

use crate::common::{Ask, Got, World, own, view};
use crate::gate::{Gate, LIMIT, until};
use crate::store::everything;

/// Repeats this module's tests, when asked to.
#[test]
fn repeated() {
    crate::gate::repeat::repeat(&["after_clear::"]);
}

const F: &str = "/api/f/acme";
const NOT_HERE: &str = "This chat is not here.";
/// Words that only the chat made during the clearing holds.
const WORDS: &str = "quixotic zebrafish";

/// Every call of the page's that names a chat in its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Call {
    View,
    Remove,
    Say,
    Choose,
    Press,
    Draft,
    File,
    Keep,
    Pin,
    Read,
    Upload,
}

const CALLS: [Call; 11] = [
    Call::View,
    Call::Remove,
    Call::Say,
    Call::Choose,
    Call::Press,
    Call::Draft,
    Call::File,
    Call::Keep,
    Call::Pin,
    Call::Read,
    Call::Upload,
];

impl Call {
    /// Its method, and what follows the chat in its address.
    fn route(self) -> (Method, &'static str) {
        match self {
            Call::View => (Method::GET, ""),
            Call::Remove => (Method::DELETE, ""),
            Call::Say => (Method::POST, "/say"),
            Call::Choose => (Method::POST, "/choose"),
            Call::Press => (Method::POST, "/press"),
            Call::Draft => (Method::PATCH, "/draft"),
            Call::File => (Method::POST, "/draft/file"),
            Call::Keep => (Method::POST, "/draft/keep"),
            Call::Pin => (Method::POST, "/pin"),
            Call::Read => (Method::POST, "/read"),
            Call::Upload => (Method::POST, "/files"),
        }
    }

    async fn ask(self, p: &Page) -> Got {
        let v = p.version;
        let body = match self {
            Call::View | Call::Read => None,
            Call::Remove => Some(json!({"log": false, "answers_ask": false})),
            Call::Say => Some(json!({"text": "Is it done", "files": [p.file], "version": v})),
            Call::Choose => Some(json!({"seq": p.choices, "choice": "c1", "version": v})),
            Call::Press => Some(json!({"seq": p.press, "version": v})),
            Call::Draft => Some(json!({"split": false, "subs": [], "version": v})),
            Call::File | Call::Keep => Some(json!({"version": v})),
            Call::Pin => Some(json!({"on": true})),
            Call::Upload => Some(json!({"name": "b.txt", "data": "YWJj"})),
        };
        let (method, rest) = self.route();
        let path = format!("{F}/chats/{}{rest}", p.cid);
        p.w.call(method, &path, body, Some(&p.cookie)).await
    }
}

/// What alice's page knows of the chat it made, as it last read it.
struct Page {
    w: Arc<World>,
    cookie: String,
    cid: String,
    version: u64,
    file: String,
    press: u64,
    choices: u64,
}

impl Page {
    fn kept(&self) -> Vec<(String, Vec<String>)> {
        everything(&self.w.dir.path().join("state"))
    }

    /// The asks that reached industry, the model and memory.
    fn asked(&self) -> (usize, usize, usize) {
        (
            self.w.industry.asked(),
            self.w.model.asked.lock().unwrap().len(),
            self.w.memory.heard.load(Ordering::SeqCst),
        )
    }

    async fn settled(&self) {
        let settled = tokio::time::timeout(LIMIT, self.w.app.settled()).await;
        assert!(settled.is_ok(), "nothing is left running");
    }

    async fn get(&self, path: &str) -> Got {
        let path = format!("{F}{path}");
        self.w
            .call(Method::GET, &path, None, Some(&self.cookie))
            .await
    }

    /// All that is kept of the chat: each row with a cell that is its id
    /// or has its words, and its file.
    fn of_the_chat(&self) -> Vec<(String, Vec<String>)> {
        let mut kept = self.kept();
        kept.retain(|(place, cells)| {
            cells.iter().any(|c| *c == self.cid || c.contains(WORDS)) || place.ends_with(&self.file)
        });
        kept
    }

    fn nothing_is_of_the_chat(&self, what: &str) {
        assert_eq!(self.of_the_chat(), [], "{what}");
    }
}

/// alice, over the real store, with one chat she has written in. The
/// tickets are read, and industry takes a press on #431, a comment on it
/// and a filed draft.
async fn alice() -> (Arc<World>, String) {
    let w = Arc::new(World::over_real_store());
    let retry = json!([{"kind": "retry", "text": "Try again", "enabled": true, "why": null}]);
    for ask in [Ask::Ticket(431), Ask::Press(431)] {
        w.industry
            .set(ask, view(431, "needs_person", "Stopped", retry.clone()));
    }
    w.industry
        .set(Ask::Comment(431), json!({"url": "https://t/431#c"}));
    w.industry.set(
        Ask::File,
        json!({"number": 442, "url": "u", "subs": [], "epic": null,
               "release": {"slot": "backlog", "title": "0.11"}}),
    );
    let cookie = w.sign_in("alice").await;
    let tickets = format!("{F}/tickets");
    let r = w.call(Method::GET, &tickets, None, Some(&cookie)).await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = new_chat(&w, &cookie).await;
    say(&w, &cookie, &cid, "Is dark mode on track").await;
    w.app.settled().await;
    (w, cookie)
}

async fn new_chat(w: &World, cookie: &str) -> String {
    let path = format!("{F}/chats");
    let r = w
        .call(Method::POST, &path, Some(json!({})), Some(cookie))
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    r.body["chat"]["cid"].as_str().unwrap().to_owned()
}

/// Says `text` in the chat, and the model says one thing back.
async fn say(w: &World, cookie: &str, cid: &str, text: &str) {
    let path = format!("{F}/chats/{cid}");
    let r = w.call(Method::GET, &path, None, Some(cookie)).await;
    let version = r.body["chat"]["version"].clone();
    w.model.says("Yes, for 0.9.");
    let body = json!({"text": text, "files": [], "version": version});
    let r = w
        .call(
            Method::POST,
            &format!("{path}/say"),
            Some(body),
            Some(cookie),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
}

/// Fills the chat through the page and the store's port, so that each call
/// has something to change: a message and its answer, a file, a press, an
/// open choice, a draft and an unread mark.
async fn filled(w: &Arc<World>, cookie: &str, cid: String) -> Page {
    let asked = w.model.asked.lock().unwrap().len();
    let mut live = crate::web::stream(w, cookie).await;
    say(w, cookie, &cid, WORDS).await;
    turn_done(&mut live, &cid).await;
    assert!(
        w.model.asked.lock().unwrap().len() > asked,
        "the model is asked"
    );
    assert!(!busy(w, &cid), "the answer is kept");
    filled_by_the_store(w, cookie, cid).await
}

/// Waits until the page is told that the turn in chat `cid` is done. A turn
/// keeps its answer, and then its unread mark, which moves the chat's
/// version; only then is the page told. A version read before that is
/// refused as stale by the next call that names it.
async fn turn_done(live: &mut crate::web::Live, cid: &str) {
    crate::web::told(live, |e| e.event == "done" && e.data["cid"] == cid).await;
}

/// Whether the chat's turn is still under way, as the page is told.
fn busy(w: &World, cid: &str) -> bool {
    let lines = w.app.stores.lines(&own("alice"), cid).unwrap();
    lines.last().is_none_or(|l| l.who == Speaker::Person)
}

async fn filled_by_the_store(w: &Arc<World>, cookie: &str, cid: String) -> Page {
    let path = format!("{F}/chats/{cid}");
    let body = json!({"name": "a.txt", "data": "YWJj"});
    let r = w
        .call(
            Method::POST,
            &format!("{path}/files"),
            Some(body),
            Some(cookie),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    let file = r.body["file"]["id"].as_str().unwrap().to_owned();
    let line = |text: &str, data: LineData| {
        let at = w.app.now();
        let (line, _) = w
            .app
            .stores
            .append(&own("alice"), &cid, at, Speaker::Helper, text, data)
            .unwrap();
        line.seq
    };
    let press = line(
        "Try it again?",
        LineData {
            press: Some(Press {
                action: Act::of("retry"),
                label: "Try again".to_owned(),
                n: 431,
            }),
            ..LineData::default()
        },
    );
    let choices = line(
        "Shall I?",
        LineData {
            choices: Some(Choices {
                offer: false,
                items: vec![Choice::new(0, "Yes", Action::Reply)],
                chosen: None,
            }),
            ..LineData::default()
        },
    );
    let draft = Draft {
        kind: DraftKind::Idea,
        title: "Charts".to_owned(),
        body: "Dark".to_owned(),
        epic: None,
        split: false,
        subs: vec![],
        filed: None,
        shaped: None,
    };
    let stores = &w.app.stores;
    stores.set_draft(&own("alice"), &cid, Some(&draft)).unwrap();
    let version = stores
        .set_unread(&own("alice"), &cid, Some("a reply"))
        .unwrap();
    Page {
        w: Arc::clone(w),
        cookie: cookie.to_owned(),
        cid,
        version: u64::from(version),
        file,
        press,
        choices,
    }
}

/// A clearing, held once it has listed the chats.
async fn clearing(w: &Arc<World>, cookie: &str) -> (Gate, tokio::task::JoinHandle<Got>) {
    let mut gate = Gate::at(&w.memory.at_forget, vec![]);
    let (w2, cookie) = (Arc::clone(w), cookie.to_owned());
    let cleared = tokio::spawn(async move { w2.clear_history(&cookie).await });
    gate.comes_off_the_runtime("the clearing").await;
    (gate, cleared)
}

async fn done(cleared: tokio::task::JoinHandle<Got>) -> Got {
    let r = tokio::time::timeout(LIMIT, cleared).await;
    r.expect("the clearing is answered").unwrap()
}

/// The page of a chat made, and filled, during a clearing that then
/// committed. The count says that it was cleared too. The other pages hear
/// only of the chat that was listed, so the clearing did list before.
async fn cleared() -> Page {
    let (w, cookie) = alice().await;
    let mut live = crate::web::stream(&w, &cookie).await;
    let (gate, cleared) = clearing(&w, &cookie).await;
    let cid = new_chat(&w, &cookie).await;
    let page = filled(&w, &cookie, cid).await;
    gate.open();
    let r = done(cleared).await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["removed"]["chats"], 2, "both chats are cleared");
    page.settled().await;
    let (said, _) = crate::web::heard(&mut live).await;
    let gone: Vec<&Value> = said
        .iter()
        .filter(|e| e.event == "gone")
        .map(|e| &e.data["cid"])
        .collect();
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert!(!gone.contains(&&json!(page.cid)), "its page is not told");
    page.nothing_is_of_the_chat("the clearing is done");
    page
}

/// The same chat, filled the same way, with no clearing.
async fn kept() -> Page {
    let (w, cookie) = alice().await;
    let cid = new_chat(&w, &cookie).await;
    let page = filled(&w, &cookie, cid).await;
    page.settled().await;
    // What finds nothing after a clearing finds all of it here.
    let found = page.of_the_chat();
    for place in ["db chats", "db lines", "db files", "db memory", &page.file] {
        let here = found.iter().any(|(p, _)| p.contains(place));
        assert!(here, "{place} is not in {found:?}");
    }
    page
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn each_call_on_a_chat_that_a_clearing_took_writes_nothing() {
    for call in CALLS {
        // On a chat that stays, each call is done, and all but the view
        // change something. So each has something to write, or to send.
        let page = kept().await;
        let (before, asked) = (page.kept(), page.asked());
        let r = call.ask(&page).await;
        page.settled().await;
        let changed = page.kept() != before || page.asked() != asked;
        assert!((200..300).contains(&r.status), "{call:?}: {}", r.text);
        assert_eq!(changed, call != Call::View, "{call:?}: {}", r.text);
        let there = r.status;

        let page = cleared().await;
        let (before, asked) = (page.kept(), page.asked());
        let r = call.ask(&page).await;
        page.settled().await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (404, Some(NOT_HERE)),
            "{call:?}: {}",
            r.text
        );
        assert_eq!(page.kept(), before, "{call:?}: something was written");
        assert_eq!(page.asked(), asked, "{call:?}: something was asked");
        page.nothing_is_of_the_chat(&format!("{call:?}"));
        println!("{call:?}: {there} on a chat that stays, 404 \"{NOT_HERE}\" after the clearing");
    }
}

/// The list above is every route in the API with a chat in its address.
#[test]
fn every_route_that_names_a_chat_is_in_the_list() {
    let api = concat!(env!("CARGO_MANIFEST_DIR"), "/src/web/api.rs");
    let api = std::fs::read_to_string(api).unwrap();
    let mut routes = BTreeSet::new();
    for line in api.lines() {
        let Some((head, rest)) = line.split_once("[\"chats\", cid") else {
            continue;
        };
        let (_, method) = head.split_once("Method::").expect("a route has its method");
        let (rest, _) = rest.split_once(']').expect("its address ends");
        let rest: String = rest.replace(", ", "/").replace('"', "");
        routes.insert((method.trim_end_matches(", ").to_owned(), rest));
    }
    let listed: BTreeSet<_> = CALLS
        .iter()
        .map(|c| c.route())
        .map(|(m, rest)| (m.to_string(), rest.to_owned()))
        .collect();
    assert_eq!(listed.len(), CALLS.len());
    assert_eq!(routes, listed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_read_shows_anything_of_a_chat_that_a_clearing_took() {
    let page = cleared().await;
    for word in ["quixotic", "zebrafish", "track"] {
        let r = page.get(&format!("/search?q={word}")).await;
        assert_eq!(r.status, 200, "{}", r.text);
        assert_eq!(r.body["messages"], json!([]), "{word}: {}", r.text);
    }
    let state = page.get("/state").await;
    assert_eq!(state.status, 200, "{}", state.text);
    assert_eq!(state.body["chats"], json!([]), "{}", state.text);
    for text in [
        &state.text,
        &page.get(&format!("/chats/{}", page.cid)).await.text,
    ] {
        assert!(!text.contains(WORDS), "{text}");
    }
    assert!(!state.text.contains(&page.cid), "{}", state.text);
}

/// A chat can be reached from others: a message can mention it, and a choice
/// can continue in it or send to it. A clearing takes every chat, so no such
/// choice outlives it. These are put in a chat made after it, all the same.
/// Each is refused, and only that other chat keeps anything.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn another_chat_cannot_write_to_a_chat_that_a_clearing_took() {
    let page = cleared().await;
    let (w, cookie) = (&page.w, &page.cookie);
    let other = new_chat(w, cookie).await;
    say(w, cookie, &other, &format!("See #{}", page.cid)).await;
    page.settled().await;
    page.nothing_is_of_the_chat("a mention");
    let to = [
        Action::Sendto {
            cid: page.cid.clone(),
            seq: 1,
        },
        Action::Continue {
            cid: page.cid.clone(),
            seq: Some(1),
        },
    ];
    for action in to {
        let what = format!("{action:?}");
        let data = LineData {
            choices: Some(Choices {
                offer: true,
                items: vec![Choice::new(0, "There", action)],
                chosen: None,
            }),
            ..LineData::default()
        };
        let at = w.app.now();
        let stores = &w.app.stores;
        let (line, version) = stores
            .append(&own("alice"), &other, at, Speaker::Helper, "Where?", data)
            .unwrap();
        let count = || w.model.asked.lock().unwrap().len();
        let asked = (w.industry.asked(), count());
        let body = json!({"seq": line.seq, "choice": "c1", "version": version});
        let path = format!("{F}/chats/{other}/choose");
        let r = w.call(Method::POST, &path, Some(body), Some(cookie)).await;
        page.settled().await;
        let closed = "That choice is no longer open.";
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (409, Some(closed)),
            "{what}"
        );
        assert_eq!((w.industry.asked(), count()), asked, "{what}");
        // The id is in the choice, so only whole cells and words are looked
        // at. The refusal leaves the choice marked as chosen in that chat.
        page.nothing_is_of_the_chat(&what);
        let chosen = stores
            .line(&own("alice"), &other, line.seq)
            .unwrap()
            .unwrap();
        let chosen = chosen.data.choices.unwrap().chosen;
        println!("{what}: 409 \"{closed}\", and in the other chat chosen={chosen:?}");
    }
}

/// A ticket's calls find its chat by the ticket's number. Once the clearing
/// has taken it, they write to no chat that is gone. Opening the ticket
/// makes another chat, with nothing of the old one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tickets_calls_do_not_reach_its_chat_that_a_clearing_took() {
    let (w, cookie) = alice().await;
    let (gate, cleared) = clearing(&w, &cookie).await;
    w.model.says("This ticket is open.");
    let mut live = crate::web::stream(&w, &cookie).await;
    let path = format!("{F}/t/431");
    let r = w.call(Method::GET, &path, None, Some(&cookie)).await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    // Its first words are kept before the turn ends, and the turn's unread
    // mark then moves the chat's version. So the page reads the version
    // once it is told that the turn is done.
    turn_done(&mut live, &cid).await;
    let lines = w.app.stores.lines(&own("alice"), &cid).unwrap();
    let introduced = lines.iter().any(|l| l.who == Speaker::Helper);
    assert!(introduced, "the ticket's chat has its first words");
    let page = filled(&w, &cookie, cid).await;
    gate.open();
    let r = done(cleared).await;
    assert_eq!(r.body["removed"]["chats"], 2, "{}", r.text);
    page.settled().await;
    page.nothing_is_of_the_chat("the clearing is done");

    let path = format!("{F}/t/431/comment");
    let body = json!({"text": "Seen", "answers_ask": false});
    let r = w
        .call(Method::POST, &path, Some(body), Some(&page.cookie))
        .await;
    page.settled().await;
    println!("a comment on its ticket: {} {}", r.status, r.text);
    assert_eq!(r.status, 200, "{}", r.text);
    page.nothing_is_of_the_chat("a comment on its ticket");

    let path = format!("{F}/t/431/act");
    let body = json!({"kind": "retry"});
    let r = w
        .call(Method::POST, &path, Some(body), Some(&page.cookie))
        .await;
    page.settled().await;
    println!("a press on its ticket: {} {}", r.status, r.text);
    assert_eq!(r.status, 200, "{}", r.text);
    page.nothing_is_of_the_chat("a press on its ticket");

    w.model.says("This ticket is open.");
    let r = page.get("/t/431").await;
    page.settled().await;
    let new = r.body["chat"]["cid"].as_str().unwrap();
    assert_ne!(new, page.cid, "its chat is another one");
    assert!(!r.text.contains(WORDS), "{}", r.text);
    page.nothing_is_of_the_chat("the ticket opened again");
}

/// A reply under way when the clearing commits: the model has been asked and
/// has not answered. What it then says is kept nowhere.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_reply_under_way_as_a_clearing_commits_is_kept_nowhere() {
    let (w, cookie) = alice().await;
    let (gate, cleared) = clearing(&w, &cookie).await;
    let cid = new_chat(&w, &cookie).await;
    let page = filled(&w, &cookie, cid).await;
    let held = Arc::new(tokio::sync::Notify::new());
    *w.model.gate.lock().unwrap() = Some(Arc::clone(&held));
    let asked = w.model.asked.lock().unwrap().len();
    say(&w, &cookie, &page.cid, "And then").await;
    // The third handle is the model's, held before it answers.
    until("the model is asked", || Arc::strong_count(&held) > 2).await;
    gate.open();
    let r = done(cleared).await;
    assert_eq!(r.body["removed"]["chats"], 2, "{}", r.text);
    page.nothing_is_of_the_chat("the clearing is done");
    let heard = w.memory.heard.load(Ordering::SeqCst);

    held.notify_one();
    page.settled().await;
    assert_eq!(w.model.asked.lock().unwrap().len(), asked + 1);
    let heard_since = w.memory.heard.load(Ordering::SeqCst) - heard;
    assert_eq!(heard_since, 0, "nothing of the reply is sent to memory");
    for (place, cells) in page.kept() {
        let said = cells.iter().any(|c| c.contains("for 0.9"));
        assert!(!said, "the reply is kept: {place}: {cells:?}");
    }
    page.nothing_is_of_the_chat("the reply has come");
}
