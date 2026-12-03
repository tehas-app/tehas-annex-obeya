//! Reads of memory, scoped to who asks (#272): a reader is a person let
//! read one factory, and a read answers their own lines in it and the
//! shared items of that factory alone. Another person's lines, another
//! factory's items and a shared line that names a person are never in it
//! (AGENTS rule 3); a read that cannot be done is never nothing found
//! (AGENTS rule 4).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use hyper::Method;
use serde_json::json;

use obeya::web::{Reader, Who};
use obeya_core::decide::standing::Shut;
use obeya_port::memory::{Doc, Fail, Hit, Kind, Memory};

use crate::common::{Ask, World};

const F: &str = "/api/f/acme";

/// A shared memory that holds `held` and answers every search with all of
/// it, in order, whoever asks: the read alone decides what a reader sees.
/// Down while `down`.
#[derive(Default)]
struct Shared {
    held: Mutex<Vec<Hit>>,
    down: AtomicBool,
}

impl Shared {
    fn holding(hits: Vec<Hit>) -> Arc<Shared> {
        Arc::new(Shared {
            held: Mutex::new(hits),
            down: AtomicBool::new(false),
        })
    }
}

impl Memory for Shared {
    fn kind(&self) -> Kind {
        Kind::Shared
    }

    fn add(&self, _: &str, _: &Doc) -> Result<(), Fail> {
        Ok(())
    }

    fn search_words(&self, _: &str, _: &str, _: usize) -> Result<Vec<Hit>, Fail> {
        Ok(Vec::new())
    }

    fn search_meaning(&self, login: &str, _: &str, limit: usize) -> Result<Vec<Hit>, Fail> {
        // The shared store is no person's: it is asked as no one.
        assert_eq!(login, "");
        if self.down.load(Ordering::SeqCst) {
            return Err(Fail::Down);
        }
        let mut hits = self.held.lock().unwrap().clone();
        hits.truncate(limit);
        Ok(hits)
    }

    fn remove(&self, _: &str, _: &str, _: &str) -> Result<(), Fail> {
        Err(Fail::Refused)
    }

    fn clear(&self, _: &str) -> Result<(), Fail> {
        Err(Fail::Refused)
    }
}

fn hit(factory: &str, cid: &str, who: &str, snippet: &str) -> Hit {
    Hit {
        factory: factory.to_owned(),
        cid: cid.to_owned(),
        seq: 0,
        at: 0,
        who: who.to_owned(),
        snippet: snippet.to_owned(),
        related: true,
    }
}

fn who(login: &str) -> Who {
    Who {
        login: login.to_owned(),
        id: format!("cookie-{login}"),
        industry: format!("frame-{login}"),
    }
}

async fn reader(w: &World, login: &str, factory: &str) -> Reader {
    w.app.reader(&who(login), factory).await.unwrap()
}

fn cids(hits: &[Hit]) -> Vec<(&str, &str)> {
    hits.iter()
        .map(|h| (h.factory.as_str(), h.cid.as_str()))
        .collect()
}

/// The shared store holds the items of every factory any reader opened:
/// a reader of acme reads acme's alone, a reader of beta beta's alone.
#[tokio::test]
async fn a_reader_reads_the_shared_items_of_their_factory_alone() {
    let shared = Shared::holding(vec![
        hit("acme", "ticket-12", "factory", "acme twelve"),
        hit("beta", "ticket-7", "factory", "beta seven"),
        hit("acme", "release-3", "factory", "acme release"),
        hit("gamma", "ticket-1", "factory", "gamma one"),
    ]);
    let w = World::with_shared_memory(shared);
    let acme = reader(&w, "alice", "acme").await;
    assert_eq!((acme.login(), acme.factory()), ("alice", "acme"));
    let got = w.app.recall(&acme, "twelve", 10).unwrap();
    assert_eq!(
        cids(&got.shared),
        vec![("acme", "ticket-12"), ("acme", "release-3")]
    );
    let beta = reader(&w, "alice", "beta").await;
    let got = w.app.recall(&beta, "seven", 10).unwrap();
    assert_eq!(cids(&got.shared), vec![("beta", "ticket-7")]);
}

/// A shared line that names a person, not the factory's record, is never
/// a reader's, even of their own factory: the shared memory is read as
/// the factory's record alone.
#[tokio::test]
async fn a_shared_line_naming_a_person_is_never_read() {
    let shared = Shared::holding(vec![
        hit("acme", "ticket-12", "bob", "bob's own zanzibarquokka"),
        hit("acme", "ticket-12", "alice", "alice's own words"),
        hit("acme", "ticket-13", "factory", "the record"),
    ]);
    let w = World::with_shared_memory(shared);
    let r = reader(&w, "alice", "acme").await;
    let got = w.app.recall(&r, "words", 10).unwrap();
    assert_eq!(cids(&got.shared), vec![("acme", "ticket-13")]);
    assert!(got.shared.iter().all(|h| h.who == "factory"));
}

/// At most `limit` shared items, counted after the scoping: another
/// factory's items do not take a reader's places.
#[tokio::test]
async fn the_limit_counts_the_readers_items() {
    let mut held = vec![hit("beta", "ticket-7", "factory", "beta"); 3];
    held.push(hit("acme", "ticket-1", "factory", "acme one"));
    held.push(hit("acme", "ticket-2", "factory", "acme two"));
    held.push(hit("acme", "ticket-3", "factory", "acme three"));
    let w = World::with_shared_memory(Shared::holding(held));
    let r = reader(&w, "alice", "acme").await;
    let got = w.app.recall(&r, "one", 2).unwrap();
    assert_eq!(
        cids(&got.shared),
        vec![("acme", "ticket-1"), ("acme", "ticket-2")]
    );
}

/// Only a person the factory lets read it is a reader: a factory the
/// tracker hides from them, one they may not read, and one Obeya does not
/// serve give no reader, so nothing of theirs is read.
#[tokio::test]
async fn no_reader_where_the_factory_does_not_let_them_read() {
    let w = World::with_shared_memory(Shared::holding(vec![hit(
        "beta",
        "ticket-7",
        "factory",
        "beta seven",
    )]));
    w.industry.hidden("beta");
    assert_eq!(
        w.app.reader(&who("alice"), "beta").await.unwrap_err(),
        Shut::NotReader
    );
    w.industry.set_on(
        "acme",
        Ask::Access,
        json!({"login": "carol", "can_read": false, "can_file": false, "visibility": "private", "allowed": true}),
    );
    assert_eq!(
        w.app.reader(&who("carol"), "acme").await.unwrap_err(),
        Shut::NotReader
    );
    assert_eq!(
        w.app.reader(&who("alice"), "gamma").await.unwrap_err(),
        Shut::NoObeya
    );
}

/// A person's own lines are theirs alone: bob, a reader of the same
/// factory, finds none of what alice said in her ticket's chat, whatever
/// words he asks with, while she finds it in her own.
#[tokio::test]
async fn a_reader_never_reads_another_persons_lines() {
    let w = World::with_shared_memory(Shared::holding(Vec::new()));
    let c = w.sign_in("alice").await;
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
    w.model.says("Noted.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "my own zanzibarquokka", "files": [], "version": got["chat"]["version"]})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;

    let alice = reader(&w, "alice", "acme").await;
    let got = w.app.recall(&alice, "zanzibarquokka", 10).unwrap();
    assert_eq!(got.own.len(), 1, "{got:?}");
    assert_eq!(got.own[0].cid, cid);

    let bob = reader(&w, "bob", "acme").await;
    for words in ["zanzibarquokka", "my own", "own"] {
        let got = w.app.recall(&bob, words, 10).unwrap();
        assert!(got.own.is_empty(), "{words}: {got:?}");
        assert!(got.shared.is_empty(), "{words}: {got:?}");
    }
    // Her line, read as alice in beta, is not in beta's reads either.
    let beta = reader(&w, "alice", "beta").await;
    assert!(
        w.app
            .recall(&beta, "zanzibarquokka", 10)
            .unwrap()
            .own
            .is_empty()
    );
}

/// A shared memory that is down makes the read unreadable, named in the
/// log, never an empty list read as nothing found.
#[tokio::test]
async fn a_shared_memory_that_is_down_is_never_nothing_found() {
    let shared = Shared::holding(vec![hit("acme", "ticket-12", "factory", "twelve")]);
    let w = World::with_shared_memory(shared.clone());
    let r = reader(&w, "alice", "acme").await;
    shared.down.store(true, Ordering::SeqCst);
    assert_eq!(w.app.recall(&r, "twelve", 10), None);
    assert_eq!(w.logged("shared memory: down").len(), 1);
    shared.down.store(false, Ordering::SeqCst);
    assert_eq!(w.app.recall(&r, "twelve", 10).unwrap().shared.len(), 1);
}

/// With the local setting there is no shared memory: a read has no shared
/// items, and the reader's own lines are read as ever.
#[tokio::test]
async fn with_the_local_setting_a_read_has_no_shared_items() {
    let w = World::new();
    assert!(!w.app.shares());
    let r = reader(&w, "alice", "acme").await;
    let got = w.app.recall(&r, "anything", 10).unwrap();
    assert!(got.shared.is_empty() && got.own.is_empty());
}
