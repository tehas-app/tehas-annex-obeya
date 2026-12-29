use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use std::sync::atomic::Ordering;
use std::time::Duration;

use hyper::Method;
use serde_json::{Value, json};

use obeya_adapters::memory::{LocalMemory, VipuneMemory};
use obeya_core::outcomes::Down;
use obeya_port::memory::{Doc, Fail, Index, Memory};
use obeya_port::store::{Chat, ChatKind, Chats, Fail as StoreFail, Shared};
use obeya_store::SqliteStore;

use crate::common::{
    Ask, FakeIndex, FakeStore, MemoryPlay, Sent, StorePlay, TestDir, World, calls, own, results,
};

const F: &str = "/api/f/acme";

fn doc(cid: &str, seq: u64, text: &str) -> Doc {
    Doc {
        factory: "acme".into(),
        cid: cid.into(),
        seq,
        at: 1,
        who: "person".into(),
        text: text.into(),
    }
}

/// The real stores, with the chats the tests remember lines of. These
/// tests answer over the adapter, the one store they may name (OB-77f):
/// the fake's answers are the app tests' and the plays' business.
fn stores(dir: &TestDir) -> Arc<SqliteStore> {
    let s = Arc::new(SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap());
    for (login, cid) in [
        ("alice", "aaaaaaaa1"),
        ("alice", "aaaaaaaa2"),
        ("bob", "bbbbbbbb1"),
    ] {
        s.add_chat(&own(login), &chat(cid)).unwrap();
    }
    s
}

fn chat(cid: &str) -> Chat {
    Chat {
        cid: cid.to_owned(),
        factory: "acme".to_owned(),
        helper: "Puolukka".to_owned(),
        title: None,
        kind: ChatKind::Wizard,
        ticket: None,
        draft: None,
        kept: false,
        filed: None,
        pinned_at: None,
        unread: None,
        at: 1,
        version: 1,
    }
}

#[test]
fn a_line_of_a_chat_that_is_gone_is_not_remembered() {
    let dir = TestDir::new();
    let s = stores(&dir);
    let m = LocalMemory::new(s.clone());
    assert!(
        s.remove_chat(&own("alice"), "acme", "aaaaaaaa1")
            .unwrap()
            .done
    );
    m.add(&own("alice"), &doc("aaaaaaaa1", 3, "kept as it went"))
        .unwrap();
    m.add(&own("alice"), &doc("aaaaaaaa2", 1, "kept here"))
        .unwrap();
    let left = s.kept(&own("alice")).unwrap();
    assert_eq!(left.len(), 1);
}

#[test]
fn words_then_meaning_and_never_another_login() {
    let dir = TestDir::new();
    let m = LocalMemory::new(stores(&dir));
    m.add(
        &own("alice"),
        &doc("aaaaaaaa1", 1, "Sign-in feels slow today"),
    )
    .unwrap();
    m.add(
        &own("alice"),
        &doc("aaaaaaaa1", 2, "The console takes ages to load"),
    )
    .unwrap();
    m.add(
        &own("alice"),
        &doc("aaaaaaaa2", 1, "Wizard keeps answers across a reload"),
    )
    .unwrap();
    m.add(&own("bob"), &doc("bbbbbbbb1", 1, "slow and quiet"))
        .unwrap();
    let words = m.search_words(&own("alice"), "slow", 10).unwrap();
    assert_eq!(words.len(), 1);
    assert_eq!(words[0].seq, 1);
    assert!(!words[0].related);
    let meaning = m.search_meaning(&own("alice"), "slow", 10).unwrap();
    assert_eq!(meaning.len(), 1, "{meaning:?}");
    assert_eq!(
        (meaning[0].cid.as_str(), meaning[0].seq, meaning[0].related),
        ("aaaaaaaa1", 2, true)
    );
    assert!(
        m.search_words(&own("bob"), "console", 10)
            .unwrap()
            .is_empty()
    );
    assert!(
        m.search_meaning(&own("alice"), "#431", 10)
            .unwrap()
            .is_empty()
    );
    // FTS syntax in what a person types is only words.
    assert!(
        m.search_words(&own("alice"), "slow\" OR text:*", 10)
            .is_ok()
    );
}

/// The local index over a store that cannot be opened answers a failure,
/// once and never as no hits: the adapter does not retry (R6).
#[test]
fn local_memory_over_a_store_that_fails_is_a_failure_never_no_hits() {
    let dir = TestDir::new();
    let s = FakeStore::new(&dir.path().join("state"));
    s.play(StorePlay::Person(StoreFail::Unreadable));
    let s = Arc::new(s);
    let m = LocalMemory::new(s.clone());
    let opened = || s.opened.load(Ordering::SeqCst);
    assert_eq!(
        m.add(&own("alice"), &doc("aaaaaaaa1", 1, "kept")),
        Err(Fail::Down)
    );
    assert_eq!(opened(), 1);
    assert!(m.search_words(&own("alice"), "kept", 10).is_err());
    assert_eq!(opened(), 2);
    assert!(m.search_meaning(&own("alice"), "kept", 10).is_err());
    assert_eq!(opened(), 3);
    assert!(m.remove(&own("alice"), "acme", "aaaaaaaa1").is_err());
    assert_eq!(opened(), 4);
    assert!(m.clear(&own("alice"), None).is_err());
    assert_eq!(opened(), 5);
}

/// The local index over a fake of its port that fails answers the
/// failure, once per call and never as no hits: no store is under it, so
/// the adapter knows the port alone (R2, R7).
#[test]
fn local_memory_over_an_index_that_fails_is_a_failure_never_no_hits() {
    let dir = TestDir::new();
    let index = Arc::new(FakeIndex::new(dir.path()));
    let m = LocalMemory::new(index.clone());
    m.add(&own("alice"), &doc("aaaaaaaa1", 1, "kept")).unwrap();
    index.fail(Fail::Down);
    let heard = || index.heard.load(Ordering::SeqCst);
    assert_eq!(heard(), 1);
    assert_eq!(m.search_words(&own("alice"), "kept", 10), Err(Fail::Down));
    assert_eq!(heard(), 2);
    assert!(m.search_meaning(&own("alice"), "kept", 10).is_err());
    assert_eq!(heard(), 3);
    assert_eq!(
        m.remove(&own("alice"), "acme", "aaaaaaaa1"),
        Err(Fail::Down)
    );
    assert_eq!(m.clear(&own("alice"), None), Err(Fail::Down));
    assert_eq!(heard(), 5);
}

/// What memory asks of its port is words, by login: never a query of the
/// store's, never another person's lines.
#[test]
fn local_memory_asks_its_port_for_words_by_login() {
    let dir = TestDir::new();
    let index = Arc::new(FakeIndex::new(dir.path()));
    let m = LocalMemory::new(index.clone());
    m.add(
        &own("alice"),
        &doc("aaaaaaaa1", 1, "Sign-in feels slow today"),
    )
    .unwrap();
    m.add(&own("alice"), &doc("aaaaaaaa2", 1, "on track for 0.9"))
        .unwrap();
    m.add(&own("bob"), &doc("bbbbbbbb1", 1, "slow and quiet"))
        .unwrap();
    let hits = m.search_words(&own("alice"), "sLo\"*", 10).unwrap();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(
        (hits[0].cid.as_str(), hits[0].related),
        ("aaaaaaaa1", false)
    );
    // Nothing but letters and digits reaches the port: no words, no call.
    assert!(
        m.search_words(&own("alice"), "\" *", 10)
            .unwrap()
            .is_empty()
    );
    assert_eq!(index.heard.load(Ordering::SeqCst), 4);
    m.remove(&own("alice"), "acme", "aaaaaaaa1").unwrap();
    assert!(
        m.search_words(&own("alice"), "slow", 10)
            .unwrap()
            .is_empty()
    );
    assert_eq!(m.search_words(&own("bob"), "slow", 10).unwrap().len(), 1);
    m.clear(&own("alice"), None).unwrap();
    assert_eq!(index.kept(&own("alice")), Ok(vec![]));
}

/// A person's file that cannot be opened is the index down, never no
/// lines (OB-77f: the fake plays the opening; the adapter's own words
/// about the index, and that `home` names the person's folder, are
/// contract tests beside it in tests/it/store.rs).
#[test]
fn the_store_answers_memorys_port_with_words_never_fts_syntax() {
    let dir = TestDir::new();
    let f = FakeStore::new(&dir.path().join("other"));
    f.play(StorePlay::Person(StoreFail::Corrupt));
    assert_eq!(f.kept(&own("alice")), Err(Fail::Down));
    assert_eq!(f.home(&own("alice")), Err(Fail::Down));
}

#[test]
fn removal_and_clearing_reach_the_memory() {
    let dir = TestDir::new();
    let m = LocalMemory::new(stores(&dir));
    m.add(&own("alice"), &doc("aaaaaaaa1", 1, "on track for 0.9"))
        .unwrap();
    m.add(&own("alice"), &doc("aaaaaaaa2", 1, "back on track"))
        .unwrap();
    m.remove(&own("alice"), "acme", "aaaaaaaa1").unwrap();
    let hits = m.search_words(&own("alice"), "track", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].cid, "aaaaaaaa2");
    m.clear(&own("alice"), None).unwrap();
    assert!(
        m.search_words(&own("alice"), "track", 10)
            .unwrap()
            .is_empty()
    );
}

/// Stores as [`stores`], with one more chat of alice's, in beta, and a
/// line of hers kept there.
fn stores_in_two(dir: &TestDir) -> Arc<SqliteStore> {
    let s = stores(dir);
    let mut c = chat("aaaaaaaa3");
    c.factory = "beta".to_owned();
    s.add_chat(&own("alice"), &c).unwrap();
    s
}

fn in_beta(cid: &str, text: &str) -> Doc {
    Doc {
        factory: "beta".into(),
        ..doc(cid, 1, text)
    }
}

/// A clearing of one factory forgets that factory's lines of that person
/// alone: another factory's, and another person's, are still found.
#[test]
fn a_factorys_clearing_forgets_that_factorys_lines_alone() {
    let dir = TestDir::new();
    let m = LocalMemory::new(stores_in_two(&dir));
    m.add(&own("alice"), &doc("aaaaaaaa1", 1, "on track for 0.9"))
        .unwrap();
    m.add(&own("alice"), &in_beta("aaaaaaaa3", "beta on track"))
        .unwrap();
    m.add(&own("bob"), &doc("bbbbbbbb1", 1, "bob on track"))
        .unwrap();
    m.clear(&own("alice"), Some(&["acme"])).unwrap();
    let hits = m.search_words(&own("alice"), "track", 10).unwrap();
    assert_eq!(
        hits.iter().map(|h| h.cid.as_str()).collect::<Vec<_>>(),
        ["aaaaaaaa3"]
    );
    assert_eq!(m.search_words(&own("bob"), "track", 10).unwrap().len(), 1);
}

/// A stand-in `vipune` that keeps what it is given in its home, one line
/// each, and answers a search with all of it. The words come on standard
/// input when the last argument is `-`; every call's arguments are kept in
/// `args`, so a test sees that no words were among them.
const VIPUNE: &str = r#"#!/bin/sh
store="$HOME/kept"
printf '%s\n' "$*" >> "$HOME/args"
for last; do :; done
[ "$last" = "-" ] || exit 9
words=$(cat)
case "$1" in
  add) printf '%s\n' "$words" >> "$store" ;;
  search)
    printf '%s\n' "$words" >> "$HOME/asked"
    printf '{"results":['
    first=1
    if [ -f "$store" ]; then
      while IFS= read -r line; do
        [ $first -eq 1 ] || printf ','
        first=0
        printf '{"content":"%s","similarity":0.5}' "$line"
      done < "$store"
    fi
    printf ']}' ;;
esac
"#;

fn write_exe(path: &std::path::Path, text: &str) {
    // Written by a child, so no handle of this process keeps it busy.
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).unwrap();
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::process::Command::new("mv")
        .arg(&tmp)
        .arg(path)
        .status()
        .unwrap();
}

#[test]
fn vipune_keeps_a_store_per_person_and_forgets_by_refilling() {
    let dir = TestDir::new();
    let bin = dir.path().join("vipune");
    write_exe(&bin, VIPUNE);
    let s = stores(&dir);
    let m = VipuneMemory::new(s.clone(), bin, obeya::secrets::scrubbed);
    m.add(
        &own("alice"),
        &doc("aaaaaaaa1", 1, "the console is sluggish"),
    )
    .unwrap();
    m.add(&own("alice"), &doc("aaaaaaaa2", 1, "dark colours"))
        .unwrap();
    m.add(&own("bob"), &doc("bbbbbbbb1", 1, "bob's own words"))
        .unwrap();
    let root = s
        .person(&own("alice"))
        .unwrap()
        .root()
        .join(VipuneMemory::PROGRAM);
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(kept.contains("sluggish") && !kept.contains("bob"));
    let hits = m.search_meaning(&own("alice"), "slow", 10).unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|h| h.related));
    // The words went on standard input, never among the arguments.
    let asked = std::fs::read_to_string(root.join("asked")).unwrap();
    assert_eq!(asked, "slow\n");
    let args = std::fs::read_to_string(root.join("args")).unwrap();
    assert!(!args.is_empty());
    for word in ["sluggish", "dark", "colours", "slow", "obeya"] {
        assert!(!args.contains(word), "{word} in {args}");
    }
    m.remove(&own("alice"), "acme", "aaaaaaaa1").unwrap();
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(!kept.contains("sluggish") && kept.contains("dark colours"));
    m.clear(&own("alice"), None).unwrap();
    assert!(!root.join("kept").exists());
}

/// vipune's store, after a clearing of one factory, is refilled with the
/// lines of every other factory, and of no other person.
#[test]
fn vipune_forgets_one_factory_by_refilling_with_the_rest() {
    let dir = TestDir::new();
    let bin = dir.path().join("vipune");
    write_exe(&bin, VIPUNE);
    let s = stores_in_two(&dir);
    let m = VipuneMemory::new(s.clone(), bin, obeya::secrets::scrubbed);
    m.add(
        &own("alice"),
        &doc("aaaaaaaa1", 1, "the console is sluggish"),
    )
    .unwrap();
    m.add(&own("alice"), &in_beta("aaaaaaaa3", "dark colours"))
        .unwrap();
    m.add(&own("bob"), &doc("bbbbbbbb1", 1, "bob's own words"))
        .unwrap();
    m.clear(&own("alice"), Some(&["acme"])).unwrap();
    let root = s
        .person(&own("alice"))
        .unwrap()
        .root()
        .join(VipuneMemory::PROGRAM);
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(!kept.contains("sluggish") && kept.contains("dark colours"));
    assert!(!kept.contains("bob"));
}

/// A `vipune` that ends without success, or prints what is not its JSON.
const VIPUNE_REFUSES: &str = "#!/bin/sh\ncat > /dev/null\nexit 1\n";
const VIPUNE_GARBLES: &str = "#!/bin/sh\ncat > /dev/null\nprintf 'not json'\n";

#[test]
fn vipune_outcomes_are_named_and_never_read_as_no_hits() {
    let dir = TestDir::new();
    let s = stores(&dir);
    let refuses = dir.path().join("refuses");
    write_exe(&refuses, VIPUNE_REFUSES);
    let garbles = dir.path().join("garbles");
    write_exe(&garbles, VIPUNE_GARBLES);
    let line = doc("aaaaaaaa1", 1, "the console is sluggish");

    let m = VipuneMemory::new(
        s.clone(),
        dir.path().join("missing"),
        obeya::secrets::scrubbed,
    );
    assert_eq!(m.add(&own("alice"), &line), Err(Fail::Down));
    assert_eq!(m.search_meaning(&own("alice"), "slow", 10), Err(Fail::Down));
    // The words went into the local index all the same.
    assert_eq!(
        m.search_words(&own("alice"), "console", 10).unwrap().len(),
        1
    );

    let m = VipuneMemory::new(s.clone(), refuses, obeya::secrets::scrubbed);
    assert_eq!(m.add(&own("alice"), &line), Err(Fail::Refused));
    assert_eq!(
        m.search_meaning(&own("alice"), "slow", 10),
        Err(Fail::Refused)
    );
    // The removal is done once the store is dropped: a line that did not
    // go back in misses only meaning, and the removal still went through.
    assert_eq!(m.remove(&own("alice"), "acme", "aaaaaaaa2"), Ok(()));
    assert!(
        !m.search_words(&own("alice"), "console", 10)
            .unwrap()
            .is_empty()
    );

    let m = VipuneMemory::new(s.clone(), garbles, obeya::secrets::scrubbed);
    assert_eq!(m.add(&own("alice"), &line), Ok(()));
    assert_eq!(
        m.search_meaning(&own("alice"), "slow", 10),
        Err(Fail::Unreadable)
    );
}

/// Alice's chat with one line of hers and the helper's answer; its id.
async fn said(w: &World, cookie: &str, text: &str) -> String {
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(cookie),
        )
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.model.says("It is on track for 0.9.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": text, "files": [], "version": v})),
        Some(cookie),
    )
    .await;
    w.app.settled().await;
    cid
}

async fn found(w: &World, cookie: &str, q: &str) -> usize {
    let r = w
        .call(
            Method::GET,
            &format!("{F}/search?q={q}"),
            None,
            Some(cookie),
        )
        .await;
    r.body["messages"].as_array().unwrap().len()
}

#[tokio::test]
async fn memory_that_never_answers_keeps_the_line_and_fails_the_removal() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    w.memory.play(MemoryPlay::Never);
    let cid = said(&w, &alice, "Is dark mode on track").await;
    let chat = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&alice))
        .await;
    assert!(chat.body.to_string().contains("Is dark mode on track"));
    // A search that cannot be read is named, never nothing found.
    let r = w
        .call(
            Method::GET,
            &format!("{F}/search?q=track"),
            None,
            Some(&alice),
        )
        .await;
    assert_eq!(r.status, 503, "{}", r.body);
    let r = w.remove_chat(&alice, &cid, false).await;
    assert_eq!(r.status, 500);
}

#[tokio::test]
async fn memory_that_answers_late_still_finds_the_lines() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    w.memory.play(MemoryPlay::Late(Duration::from_millis(20)));
    said(&w, &alice, "Is dark mode on track").await;
    let before = w.memory.heard.load(Ordering::SeqCst);
    assert_eq!(found(&w, &alice, "track").await, 2);
    assert!(w.memory.heard.load(Ordering::SeqCst) > before);
}

#[tokio::test]
async fn memory_that_answers_unreadably_fails_the_clearing() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    said(&w, &alice, "Is dark mode on track").await;
    w.memory.play(MemoryPlay::Unreadable);
    // A search that cannot be read is named, never nothing found.
    let r = w
        .call(
            Method::GET,
            &format!("{F}/search?q=track"),
            None,
            Some(&alice),
        )
        .await;
    assert_eq!(r.status, 503, "{}", r.body);
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 500);
}

#[tokio::test]
async fn a_helper_is_told_a_failed_memory_cannot_be_searched() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    said(&w, &alice, "Is dark mode on track").await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&alice),
        )
        .await;
    let next = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.memory.play(MemoryPlay::Never);
    w.model
        .push(calls("", &[("search_memory", json!({"words": "track"}))]));
    w.model.says("It cannot be searched now.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{next}/say"),
        Some(json!({"text": "what did I say", "files": [], "version": v})),
        Some(&alice),
    )
    .await;
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap();
    let results = results(asked.last().unwrap());
    assert!(
        results[0].contains("cannot be searched just now"),
        "{}",
        results[0]
    );
    assert!(!results[0].contains("found"), "{}", results[0]);
}

#[tokio::test]
async fn a_page_search_that_cannot_be_read_is_never_nothing_found() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    said(&w, &alice, "Is dark mode on track").await;
    let empty = w
        .call(
            Method::GET,
            &format!("{F}/search?q=zzqx"),
            None,
            Some(&alice),
        )
        .await;
    assert_eq!(empty.status, 200, "{}", empty.body);
    assert_eq!(empty.body["messages"], json!([]), "{}", empty.body);
    w.memory.play(MemoryPlay::Never);
    let down = w
        .call(
            Method::GET,
            &format!("{F}/search?q=track"),
            None,
            Some(&alice),
        )
        .await;
    assert_eq!(down.status, 503, "{}", down.body);
    assert_eq!(down.body["error"], "Search cannot be read just now.");
    assert!(down.body.get("messages").is_none(), "{}", down.body);
}

#[tokio::test]
async fn a_helper_search_that_finds_nothing_is_not_a_failure() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    said(&w, &alice, "Is dark mode on track").await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&alice),
        )
        .await;
    let next = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.model
        .push(calls("", &[("search_memory", json!({"words": "zzqx"}))]));
    w.model.says("Nothing was said of it.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{next}/say"),
        Some(json!({"text": "what did I say", "files": [], "version": v})),
        Some(&alice),
    )
    .await;
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap();
    let results = results(asked.last().unwrap());
    assert!(results[0].contains("\"found\":[]"), "{}", results[0]);
    assert!(!results[0].contains("cannot be searched"), "{}", results[0]);
}

#[tokio::test]
async fn a_search_by_meaning_that_fails_keeps_the_words_found() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    said(&w, &alice, "Is dark mode on track").await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&alice),
        )
        .await;
    let next = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.memory.play(MemoryPlay::MeaningDown);
    assert_eq!(found(&w, &alice, "track").await, 2);
    w.model
        .push(calls("", &[("search_memory", json!({"words": "track"}))]));
    w.model.says("You asked about dark mode.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{next}/say"),
        Some(json!({"text": "what did I say", "files": [], "version": v})),
        Some(&alice),
    )
    .await;
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap();
    let results = results(asked.last().unwrap());
    assert!(results[0].contains("dark mode"), "{}", results[0]);
    assert!(!results[0].contains("cannot be searched"), "{}", results[0]);
}

#[tokio::test]
async fn memory_that_refuses_is_said_so_never_nothing_found() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    said(&w, &alice, "Is dark mode on track").await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&alice),
        )
        .await;
    let next = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.memory.play(MemoryPlay::Refused);
    let r = w
        .call(
            Method::GET,
            &format!("{F}/search?q=track"),
            None,
            Some(&alice),
        )
        .await;
    assert_eq!(r.status, 503, "{}", r.body);
    assert_eq!(r.body["error"], "Search cannot be read just now.");
    assert!(r.body.get("messages").is_none(), "{}", r.body);
    // The helper is told memory cannot be searched, never that it found
    // nothing.
    w.model
        .push(calls("", &[("search_memory", json!({"words": "track"}))]));
    w.model.says("It cannot be searched now.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{next}/say"),
        Some(json!({"text": "what did I say", "files": [], "version": v})),
        Some(&alice),
    )
    .await;
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap();
    let results = results(asked.last().unwrap());
    assert!(
        results[0].contains("cannot be searched just now"),
        "{}",
        results[0]
    );
    assert!(!results[0].contains("found"), "{}", results[0]);
}

/// Whether the person's pages heard that chat `cid` is gone.
async fn heard_gone(live: &mut crate::web::Live, cid: &str) -> bool {
    let (said, _) = crate::web::heard(live).await;
    said.iter()
        .any(|e| e.event == "gone" && e.data["cid"] == cid)
}

async fn still_reads(w: &World, cookie: &str, cid: &str) -> bool {
    let r = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(cookie))
        .await;
    r.status == 200 && r.body.to_string().contains("Is dark mode on track")
}

#[tokio::test]
async fn memory_that_refuses_a_removal_leaves_the_chat_and_a_retry_removes_it() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = said(&w, &alice, "Is dark mode on track").await;
    let mut live = crate::web::stream(&w, &alice).await;
    w.memory.play(MemoryPlay::Refused);
    let r = w.remove_chat(&alice, &cid, false).await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(
        r.body["error"],
        "Something went wrong on Obeya's side. Try again soon."
    );
    assert!(!heard_gone(&mut live, &cid).await);
    w.memory.answers();
    assert!(still_reads(&w, &alice, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 2);
    let r = w.remove_chat(&alice, &cid, false).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert!(heard_gone(&mut live, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 0);
}

#[tokio::test]
async fn a_store_that_fails_a_removal_after_memory_says_the_lines_are_gone() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = said(&w, &alice, "Is dark mode on track").await;
    let mut live = crate::web::stream(&w, &alice).await;
    w.store.play(StorePlay::Removal(StoreFail::Unwritable));
    let r = w.remove_chat(&alice, &cid, false).await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(
        r.body["error"],
        "This chat is gone from search, but it could not be removed. Try again soon."
    );
    assert!(!heard_gone(&mut live, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 0);
    assert!(still_reads(&w, &alice, &cid).await);
    w.store.answers();
    let r = w.remove_chat(&alice, &cid, false).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert!(heard_gone(&mut live, &cid).await);
}

/// One key per removal: the logbook entry is posted before memory and the
/// store remove the chat, and a removal retried after the store failed
/// sends the same key, so industry answers the first press's url and the
/// entry is posted once.
#[tokio::test]
async fn a_logged_removal_retried_after_the_store_failed_posts_the_entry_once() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&alice))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    w.industry
        .set(Ask::Comment(431), json!({"url": "https://t/431#c"}));
    w.store.play(StorePlay::Removal(StoreFail::Unwritable));
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(w.industry.calls(&Ask::Comment(431)).len(), 1);
    w.store.answers();
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["logged"], "https://t/431#c");
    let calls = w.industry.calls(&Ask::Comment(431));
    assert_eq!(calls.len(), 2, "the first press and the retry");
    let key = |i: usize| match &calls[i].sent {
        Sent::Comment(a) => a.key.clone(),
        other => panic!("a comment, not {other:?}"),
    };
    assert_eq!(key(0), Some(format!("chat-removal {cid}")));
    assert_eq!(key(0), key(1), "a retry sends the same key");
    assert_eq!(w.industry.comment_posts(431), 1, "one logbook entry");
}

/// A comment of the person's sent again with the same name and words after
/// its answer was lost is the same press to industry: posted once. Other
/// words under the name, and a comment with no name, are presses of their
/// own, and a name that does not hold sends nothing.
#[tokio::test]
async fn a_comment_sent_again_after_a_lost_answer_is_posted_once() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    w.industry
        .set(Ask::Comment(431), json!({"url": "https://t/431#c"}));
    let say = async |body: Value| {
        let path = format!("{F}/t/431/comment");
        w.call(Method::POST, &path, Some(body), Some(&alice)).await
    };
    let named =
        |text: &str, press: &str| json!({"text": text, "answers_ask": false, "press": press});
    let r = say(named("It fails.", "0a1b-2c")).await;
    assert_eq!((r.status, &r.body["url"]), (200, &json!("https://t/431#c")));
    w.industry.fail(Ask::Comment(431), Down::Unheard);
    let r = say(named(" It fails. ", "0a1b-2c")).await;
    assert_eq!((r.status, &r.body["url"]), (200, &json!("https://t/431#c")));
    let keys: Vec<Option<String>> = w
        .industry
        .calls(&Ask::Comment(431))
        .iter()
        .map(|c| match &c.sent {
            Sent::Comment(a) => a.key.clone(),
            other => panic!("a comment, not {other:?}"),
        })
        .collect();
    assert_eq!(keys.len(), 2);
    assert!(keys[0].is_some() && keys[0] == keys[1], "{keys:?}");
    assert_eq!(w.industry.comment_posts(431), 1);
    // A press whose end industry does not know yet posts nothing, and says so.
    w.industry.comment_on_way(431);
    let r = say(named("Other words.", "0a1b-2c")).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(w.industry.comment_posts(431), 1);
    w.industry
        .set(Ask::Comment(431), json!({"url": "https://t/431#d"}));
    let r = say(named("Other words.", "0a1b-2c")).await;
    assert_eq!((r.status, &r.body["url"]), (200, &json!("https://t/431#d")));
    assert_eq!(w.industry.comment_posts(431), 2);
    let before = w.industry.calls(&Ask::Comment(431)).len();
    for press in [json!(""), json!("a b"), json!(7), json!("x".repeat(65))] {
        let r = say(json!({"text": "It fails.", "answers_ask": false, "press": press})).await;
        assert_eq!(r.status, 400, "{press}: {}", r.body);
    }
    assert_eq!(w.industry.calls(&Ask::Comment(431)).len(), before);
}

/// Ticket 431's chat, with one line of the person's in it.
async fn ticket_said(w: &World, cookie: &str) -> String {
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(cookie))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.model.says("It is on track for 0.9.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Is dark mode on track", "files": [], "version": v})),
        Some(cookie),
    )
    .await;
    w.app.settled().await;
    cid
}

/// Industry's answer that a press of the removal's key is already on its
/// way keeps the removal pending: 409 with Obeya's own sentence, the chat
/// kept and nothing posted. The person tries again, and once industry
/// posts the key the retry gets its url, removes the chat and posts no
/// second entry.
#[tokio::test]
async fn a_removal_whose_key_is_on_its_way_stays_pending_and_posts_nothing_new() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = ticket_said(&w, &alice).await;
    assert!(still_reads(&w, &alice, &cid).await);
    // The first press went out and no answer came back.
    w.industry.fail(Ask::Comment(431), Down::Unheard);
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_ne!(r.status, 200, "{}", r.body);
    assert!(still_reads(&w, &alice, &cid).await, "the chat stays");
    // Industry still holds that press: the retry is on its way.
    w.industry.comment_on_way(431);
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(
        r.body["error"],
        "The logbook entry is already on its way to the ticket. Try removing the chat again in a moment."
    );
    assert!(r.body.get("removed").is_none(), "{}", r.body);
    assert!(still_reads(&w, &alice, &cid).await, "the chat is kept");
    assert_eq!(w.industry.calls(&Ask::Comment(431)).len(), 2);
    assert_eq!(w.industry.comment_posts(431), 0, "nothing new posted");
    // Industry posts the key: the next retry gets that url.
    w.industry
        .set(Ask::Comment(431), json!({"url": "https://t/431#c"}));
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["removed"], true, "{}", r.body);
    assert_eq!(r.body["logged"], "https://t/431#c");
    assert!(!still_reads(&w, &alice, &cid).await, "the chat is gone");
    assert_eq!(w.industry.calls(&Ask::Comment(431)).len(), 3);
    assert_eq!(w.industry.comment_posts(431), 1, "one logbook entry");
}

/// A server error is never told as logged: the chat stays, and the retry
/// with the same key posts the entry once.
#[tokio::test]
async fn a_removal_whose_logbook_post_meets_a_server_error_is_not_told_it_was_logged() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = ticket_said(&w, &alice).await;
    w.industry.fail(Ask::Comment(431), Down::Unreachable);
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 502, "{}", r.body);
    assert!(
        r.body.get("logged").is_none_or(|v| v.is_null()),
        "{}",
        r.body
    );
    assert!(still_reads(&w, &alice, &cid).await, "the chat stays");
    w.industry
        .set(Ask::Comment(431), json!({"url": "https://t/431#c"}));
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["logged"], "https://t/431#c");
    assert_eq!(w.industry.calls(&Ask::Comment(431)).len(), 2);
    assert_eq!(w.industry.comment_posts(431), 1, "one logbook entry");
}

#[tokio::test]
async fn memory_that_refuses_the_clearing_leaves_the_history_and_a_retry_clears_it() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = said(&w, &alice, "Is dark mode on track").await;
    let mut live = crate::web::stream(&w, &alice).await;
    w.memory.play(MemoryPlay::Refused);
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(
        r.body["error"],
        "Something went wrong on Obeya's side. Try again soon."
    );
    assert!(!heard_gone(&mut live, &cid).await);
    w.memory.answers();
    assert!(still_reads(&w, &alice, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 2);
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["removed"]["chats"], 1);
    assert!(heard_gone(&mut live, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 0);
}

#[tokio::test]
async fn a_store_that_fails_the_clearing_after_memory_says_the_lines_are_gone() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = said(&w, &alice, "Is dark mode on track").await;
    let mut live = crate::web::stream(&w, &alice).await;
    w.store.play(StorePlay::Removal(StoreFail::Unwritable));
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(
        r.body["error"],
        "Your history is gone from search, but it could not be cleared. Try again soon."
    );
    assert!(!heard_gone(&mut live, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 0);
    assert!(still_reads(&w, &alice, &cid).await);
    w.store.answers();
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["removed"]["chats"], 1);
    assert!(heard_gone(&mut live, &cid).await);
}

/// The clearing of factory acme alone, confirmed, as the embedded room
/// view asks it.
async fn clear_acme(w: &World, cookie: &str) -> crate::common::Got {
    w.call(
        Method::POST,
        &format!("{F}/history/clear"),
        Some(json!({"confirm": "clear"})),
        Some(cookie),
    )
    .await
}

/// A factory's clearing fails as the whole one does: memory that refuses
/// leaves everything, and a store that fails after memory leaves the
/// chat, gone from search only; a retry clears it.
#[tokio::test]
async fn a_factorys_clearing_that_fails_midway_leaves_what_the_whole_one_leaves() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = said(&w, &alice, "Is dark mode on track").await;
    let mut live = crate::web::stream(&w, &alice).await;
    w.memory.play(MemoryPlay::Refused);
    let r = clear_acme(&w, &alice).await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(
        r.body["error"],
        "Something went wrong on Obeya's side. Try again soon."
    );
    w.memory.answers();
    assert!(still_reads(&w, &alice, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 2);
    w.store.play(StorePlay::Removal(StoreFail::Unwritable));
    let r = clear_acme(&w, &alice).await;
    assert_eq!(r.status, 500, "{}", r.body);
    assert_eq!(
        r.body["error"],
        "Your history is gone from search, but it could not be cleared. Try again soon."
    );
    assert!(!heard_gone(&mut live, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 0);
    assert!(still_reads(&w, &alice, &cid).await);
    w.store.answers();
    let r = clear_acme(&w, &alice).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["removed"]["chats"], 1);
    assert!(heard_gone(&mut live, &cid).await);
}

#[tokio::test]
async fn a_removal_whose_after_step_fails_is_still_a_removal() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = said(&w, &alice, "Is dark mode on track").await;
    let mut live = crate::web::stream(&w, &alice).await;
    w.store.play(StorePlay::AfterRemoval(StoreFail::Busy));
    let r = w.remove_chat(&alice, &cid, false).await;
    // The chat is gone, so the person is never told it is still there.
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["removed"], true);
    assert!(heard_gone(&mut live, &cid).await);
    assert!(!still_reads(&w, &alice, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 0);
    assert_eq!(w.logged(&format!("chat {cid}: removed; after it")).len(), 1);
    // A retry changes nothing and says so.
    let r = w.remove_chat(&alice, &cid, false).await;
    assert_eq!(r.status, 404, "{}", r.body);
    assert!(!heard_gone(&mut live, &cid).await);
}

#[tokio::test]
async fn a_clearing_whose_after_step_fails_is_still_a_clearing() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = said(&w, &alice, "Is dark mode on track").await;
    let mut live = crate::web::stream(&w, &alice).await;
    w.store.play(StorePlay::AfterRemoval(StoreFail::Busy));
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["removed"]["chats"], 1);
    assert!(heard_gone(&mut live, &cid).await);
    assert!(!still_reads(&w, &alice, &cid).await);
    assert_eq!(found(&w, &alice, "track").await, 0);
    assert_eq!(w.logged("a history was cleared; after it").len(), 1);
    // A retry clears nothing more and tells the pages nothing.
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["removed"]["chats"], 0);
    assert!(!heard_gone(&mut live, &cid).await);
}

/// The program's name is the adapter's, not the composition root's: the
/// constant is what main.rs names the binary by, and what names each
/// person's store folder. (OB-7G, R1.)
#[test]
fn vipune_names_its_program() {
    assert_eq!(VipuneMemory::PROGRAM, "vipune");
    let dir = TestDir::new();
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let s = stores(&dir);
    let m = VipuneMemory::new(s.clone(), bin, obeya::secrets::scrubbed);
    m.add(
        &own("alice"),
        &doc("aaaaaaaa1", 1, "the program's own name"),
    )
    .unwrap();
    // The store folder is the constant, not a second written word.
    let root = s
        .person(&own("alice"))
        .unwrap()
        .root()
        .join(VipuneMemory::PROGRAM);
    assert!(root.join("kept").exists());
}
