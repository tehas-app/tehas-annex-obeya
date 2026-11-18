use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use obeya::memory::{Doc, LocalMemory, Memory, VipuneMemory};
use obeya::store::Stores;

use crate::common::TestDir;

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

fn stores(dir: &TestDir) -> Arc<Stores> {
    Arc::new(Stores::open(&dir.path().join("state")).unwrap())
}

#[test]
fn words_then_meaning_and_never_another_login() {
    let dir = TestDir::new();
    let m = LocalMemory::new(stores(&dir));
    m.add("alice", &doc("aaaaaaaa1", 1, "Sign-in feels slow today"))
        .unwrap();
    m.add(
        "alice",
        &doc("aaaaaaaa1", 2, "The console takes ages to load"),
    )
    .unwrap();
    m.add(
        "alice",
        &doc("aaaaaaaa2", 1, "Wizard keeps answers across a reload"),
    )
    .unwrap();
    m.add("bob", &doc("bbbbbbbb1", 1, "slow and quiet"))
        .unwrap();
    let words = m.search_words("alice", "slow", 10).unwrap();
    assert_eq!(words.len(), 1);
    assert_eq!(words[0].seq, 1);
    assert!(!words[0].related);
    let meaning = m.search_meaning("alice", "slow", 10).unwrap();
    assert_eq!(meaning.len(), 1, "{meaning:?}");
    assert_eq!(
        (meaning[0].cid.as_str(), meaning[0].seq, meaning[0].related),
        ("aaaaaaaa1", 2, true)
    );
    assert!(m.search_words("bob", "console", 10).unwrap().is_empty());
    assert!(m.search_meaning("alice", "#431", 10).unwrap().is_empty());
    // FTS syntax in what a person types is only words.
    assert!(m.search_words("alice", "slow\" OR text:*", 10).is_ok());
}

#[test]
fn removal_and_clearing_reach_the_memory() {
    let dir = TestDir::new();
    let m = LocalMemory::new(stores(&dir));
    m.add("alice", &doc("aaaaaaaa1", 1, "on track for 0.9"))
        .unwrap();
    m.add("alice", &doc("aaaaaaaa2", 1, "back on track"))
        .unwrap();
    m.remove("alice", "acme", "aaaaaaaa1").unwrap();
    let hits = m.search_words("alice", "track", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].cid, "aaaaaaaa2");
    m.clear("alice").unwrap();
    assert!(m.search_words("alice", "track", 10).unwrap().is_empty());
}

/// A stand-in `vipune` that keeps what it is given in its home, one line
/// each, and answers a search with all of it.
const VIPUNE: &str = r#"#!/bin/sh
store="$HOME/kept"
case "$1" in
  add) shift 4; printf '%s\n' "$1" >> "$store" ;;
  search)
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
    let m = VipuneMemory::new(Arc::clone(&s), bin);
    m.add("alice", &doc("aaaaaaaa1", 1, "the console is sluggish"))
        .unwrap();
    m.add("alice", &doc("aaaaaaaa2", 1, "dark colours"))
        .unwrap();
    m.add("bob", &doc("bbbbbbbb1", 1, "bob's own words"))
        .unwrap();
    let root = s.person("alice").unwrap().root().join("vipune");
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(kept.contains("sluggish") && !kept.contains("bob"));
    let hits = m.search_meaning("alice", "slow", 10).unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|h| h.related));
    m.remove("alice", "acme", "aaaaaaaa1").unwrap();
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(!kept.contains("sluggish") && kept.contains("dark colours"));
    m.clear("alice").unwrap();
    assert!(!root.join("kept").exists());
}
