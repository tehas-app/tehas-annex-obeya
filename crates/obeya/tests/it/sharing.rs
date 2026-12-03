//! The shared memory, fed as industry's answers arrive (#272): a ticket's
//! view and the releases board go in, as the factory's record, and no
//! person's line, login or comment ever does (AGENTS rule 3). A write
//! that fails is said, never silent (R6), and never fails the person's
//! answer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use hyper::Method;
use serde_json::{Value, json};

use obeya_port::memory::{Doc, Fail, Hit, Kind, Memory};

use crate::common::{Ask, World};

const F: &str = "/api/f/acme";

/// The shared memory as the tests see it: every item it was given, in
/// order, or a refusal of each while `refuses`.
#[derive(Default)]
struct Shared {
    kept: Mutex<Vec<Doc>>,
    refuses: AtomicBool,
}

impl Shared {
    fn kept(&self) -> Vec<Doc> {
        self.kept.lock().unwrap().clone()
    }
}

impl Memory for Shared {
    fn kind(&self) -> Kind {
        Kind::Shared
    }

    fn add(&self, login: &str, doc: &Doc) -> Result<(), Fail> {
        // The shared memory is asked as no one.
        assert_eq!(login, "");
        if self.refuses.load(Ordering::SeqCst) {
            return Err(Fail::Refused);
        }
        self.kept.lock().unwrap().push(doc.clone());
        Ok(())
    }

    fn search_words(&self, _: &str, _: &str, _: usize) -> Result<Vec<Hit>, Fail> {
        Ok(Vec::new())
    }

    fn search_meaning(&self, _: &str, _: &str, _: usize) -> Result<Vec<Hit>, Fail> {
        Ok(Vec::new())
    }

    fn remove(&self, _: &str, _: &str, _: &str) -> Result<(), Fail> {
        Err(Fail::Refused)
    }

    fn clear(&self, _: &str) -> Result<(), Fail> {
        Err(Fail::Refused)
    }
}

/// What a person's own words are marked with in these tests: none of
/// them may reach the shared memory.
const PRIVATE: [&str; 6] = [
    "alice",
    "zanzibarquokka",
    "helperwombat",
    "commentmarmot",
    "carolpresser",
    "beatracker",
];

/// #431 as industry answers it: its text, a logbook with the factory's
/// entries and a person's comment (a chat alice added to it), a question,
/// and a press of carol's waiting.
fn view_431() -> Value {
    let retry = json!([{"kind": "retry", "text": "Try again", "enabled": true, "why": null}]);
    let mut v = crate::common::view(431, "needs_person", "Stopped, needs a person", retry);
    v["title"] = json!("Index ticket titles and bodies");
    v["text"] = json!("## What\n\nSearch finds tickets by their bodies.");
    v["logbook"] = json!([
        {"who": "beatracker", "kind": "opened", "text": "Filed for the index work."},
        {"who": "alice", "kind": "comment",
         "text": "A chat about this ticket, added by @alice:\n\n**@alice**: commentmarmot"},
        {"who": null, "kind": "question", "text": "Index the bodies as well as the titles?"},
    ]);
    v["pending"] =
        json!({"kind": "retry", "choice": null, "by": "carolpresser", "at": 0, "stale": false});
    v
}

async fn world() -> (World, Arc<Shared>, String) {
    let shared = Arc::new(Shared::default());
    let w = World::with_shared_memory(shared.clone());
    let c = w.sign_in("alice").await;
    w.industry.set(Ask::Ticket(431), view_431());
    w.industry.set(Ask::Press(431), view_431());
    (w, shared, c)
}

fn texts(kept: &[Doc]) -> Vec<String> {
    kept.iter().map(|d| d.text.clone()).collect()
}

/// Every field of every item, for the privacy checks.
fn every_field(kept: &[Doc]) -> String {
    kept.iter()
        .map(|d| {
            format!(
                "{} {} {} {} {} {}",
                d.factory, d.cid, d.seq, d.at, d.who, d.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn a_persons_lines_and_names_never_reach_the_shared_memory() {
    let (w, shared, c) = world().await;
    // The board, read with the tickets.
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    // Alice's chat about #431, a line of hers in it and the helper's
    // answer, then her press.
    w.model.says("helperwombat says the index is stopped.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let got = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&c))
        .await
        .body;
    w.model.says("helperwombat agrees.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "my own note zanzibarquokka", "files": [], "version": got["chat"]["version"]})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    w.app.settled().await;

    let kept = shared.kept();
    let all = every_field(&kept);
    // The factory's record is there: the ticket's head, its entries the
    // factory wrote, and the releases.
    assert!(
        kept.iter().any(|d| d.cid == "ticket-431"
            && d.seq == 0
            && d.text.contains("Search finds tickets")),
        "{all}"
    );
    assert!(
        kept.iter()
            .any(|d| d.cid == "ticket-431" && d.text.contains("Filed for the index work")),
        "{all}"
    );
    assert!(
        kept.iter()
            .any(|d| d.cid == "ticket-431" && d.text.contains("Index the bodies as well")),
        "{all}"
    );
    for n in [5, 6, 7] {
        assert!(
            kept.iter().any(|d| d.cid == format!("release-{n}")),
            "{all}"
        );
    }
    // Nothing of a person's: not her lines, the helper's answers in her
    // chat, her comment, her login, who pressed or who wrote an entry.
    for word in PRIVATE {
        assert!(!all.contains(word), "{word} in the shared memory:\n{all}");
    }
    assert!(
        kept.iter()
            .all(|d| d.who == "factory" && d.factory == "acme")
    );
    assert!(kept.iter().all(|d| d.cid != cid), "{all}");
    // Her line is in her own memory.
    let hers = w
        .memory
        .search_words("alice", "zanzibarquokka", 10)
        .unwrap();
    assert_eq!(hers.len(), 1, "{hers:?}");
    assert_eq!(hers[0].cid, cid);
}

#[tokio::test]
async fn an_item_is_written_once_and_again_only_when_it_changed() {
    let (w, shared, c) = world().await;
    for _ in 0..2 {
        let r = w
            .call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
            .await;
        assert_eq!(r.status, 200, "{}", r.text);
        w.app.settled().await;
    }
    let first = shared.kept();
    // The head, the opened entry and the question: the comment is not
    // the factory's.
    assert_eq!(
        first.iter().map(|d| d.seq).collect::<Vec<_>>(),
        vec![0, 1, 3],
        "{:?}",
        texts(&first)
    );
    let mut v = view_431();
    v["logbook"]
        .as_array_mut()
        .unwrap()
        .push(json!({"who": "beatracker", "kind": "closed", "text": "Done."}));
    w.industry.set(Ask::Ticket(431), v);
    w.call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    w.app.settled().await;
    let after = shared.kept();
    assert_eq!(after.len(), first.len() + 1, "{:?}", texts(&after));
    let new = after.last().unwrap();
    assert_eq!((new.cid.as_str(), new.seq), ("ticket-431", 4));
    assert!(new.text.contains("(closed): Done."), "{}", new.text);
}

#[tokio::test]
async fn a_failed_shared_write_is_said_and_the_next_answer_writes_it() {
    let (w, shared, c) = world().await;
    shared.refuses.store(true, Ordering::SeqCst);
    let r = w
        .call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    // The person's answer is as it would be without the shared memory.
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["title"], "Index ticket titles and bodies");
    w.app.settled().await;
    assert!(shared.kept().is_empty());
    let said = w.logged("shared memory: acme ticket-431 0 was not kept: refused");
    assert_eq!(said.len(), 1, "{:?}", w.logged("shared memory"));
    assert_eq!(w.logged("shared memory").len(), 3);

    shared.refuses.store(false, Ordering::SeqCst);
    w.call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    w.app.settled().await;
    assert_eq!(
        shared.kept().iter().map(|d| d.seq).collect::<Vec<_>>(),
        vec![0, 1, 3]
    );
}

#[tokio::test]
async fn with_the_local_setting_nothing_is_shared() {
    let w = World::new();
    assert!(w.app.shared_memory.is_none());
    let c = w.sign_in("alice").await;
    w.industry.set(Ask::Ticket(431), view_431());
    let r = w
        .call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    w.app.settled().await;
    assert!(w.logged("shared memory").is_empty());
}
