use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use hyper::Method;
use serde_json::json;

use obeya_adapters::memory::{LocalMemory, VipuneMemory};
use obeya_core::outcomes::Down;
use obeya_port::memory::{Doc, Fail, Index, Kind, Memory};
use obeya_port::store::{Chat, ChatKind, Chats, Fail as StoreFail, Shared};
use obeya_store::SqliteStore;

use crate::common::{
    Ask, FakeIndex, FakeStore, MemoryPlay, Sent, StorePlay, TestDir, VIPUNE, VIPUNE_KEEPS, World,
    calls, results, vipune_models,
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
        s.add_chat(login, &chat(cid)).unwrap();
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
    assert!(s.remove_chat("alice", "acme", "aaaaaaaa1").unwrap().done);
    m.add("alice", &doc("aaaaaaaa1", 3, "kept as it went"))
        .unwrap();
    m.add("alice", &doc("aaaaaaaa2", 1, "kept here")).unwrap();
    let left = s.kept("alice").unwrap();
    assert_eq!(left.len(), 1);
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
        m.add("alice", &doc("aaaaaaaa1", 1, "kept")),
        Err(Fail::Down)
    );
    assert_eq!(opened(), 1);
    assert!(m.search_words("alice", "kept", 10).is_err());
    assert_eq!(opened(), 2);
    assert!(m.search_meaning("alice", "kept", 10).is_err());
    assert_eq!(opened(), 3);
    assert!(m.remove("alice", "acme", "aaaaaaaa1").is_err());
    assert_eq!(opened(), 4);
    assert!(m.clear("alice").is_err());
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
    m.add("alice", &doc("aaaaaaaa1", 1, "kept")).unwrap();
    index.fail(Fail::Down);
    let heard = || index.heard.load(Ordering::SeqCst);
    assert_eq!(heard(), 1);
    assert_eq!(m.search_words("alice", "kept", 10), Err(Fail::Down));
    assert_eq!(heard(), 2);
    assert!(m.search_meaning("alice", "kept", 10).is_err());
    assert_eq!(heard(), 3);
    assert_eq!(m.remove("alice", "acme", "aaaaaaaa1"), Err(Fail::Down));
    assert_eq!(m.clear("alice"), Err(Fail::Down));
    assert_eq!(heard(), 5);
}

/// What memory asks of its port is words, by login: never a query of the
/// store's, never another person's lines.
#[test]
fn local_memory_asks_its_port_for_words_by_login() {
    let dir = TestDir::new();
    let index = Arc::new(FakeIndex::new(dir.path()));
    let m = LocalMemory::new(index.clone());
    m.add("alice", &doc("aaaaaaaa1", 1, "Sign-in feels slow today"))
        .unwrap();
    m.add("alice", &doc("aaaaaaaa2", 1, "on track for 0.9"))
        .unwrap();
    m.add("bob", &doc("bbbbbbbb1", 1, "slow and quiet"))
        .unwrap();
    let hits = m.search_words("alice", "sLo\"*", 10).unwrap();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(
        (hits[0].cid.as_str(), hits[0].related),
        ("aaaaaaaa1", false)
    );
    // Nothing but letters and digits reaches the port: no words, no call.
    assert!(m.search_words("alice", "\" *", 10).unwrap().is_empty());
    assert_eq!(index.heard.load(Ordering::SeqCst), 4);
    m.remove("alice", "acme", "aaaaaaaa1").unwrap();
    assert!(m.search_words("alice", "slow", 10).unwrap().is_empty());
    assert_eq!(m.search_words("bob", "slow", 10).unwrap().len(), 1);
    m.clear("alice").unwrap();
    assert_eq!(index.kept("alice"), Ok(vec![]));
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
    assert_eq!(f.kept("alice"), Err(Fail::Down));
    assert_eq!(f.home("alice"), Err(Fail::Down));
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

/// The one model cache the tests' `vipune` stores read: laid out as the
/// samples' `MANIFEST` names it, made once.
fn models() -> std::path::PathBuf {
    static MODELS: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    MODELS
        .get_or_init(|| {
            let dir =
                std::env::temp_dir().join(format!("obeya-test-models-{}", std::process::id()));
            vipune_models(&dir)
        })
        .clone()
}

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
    let m = VipuneMemory::new(s.clone(), bin, models(), obeya::secrets::scrubbed);
    m.add("alice", &doc("aaaaaaaa1", 1, "the console is sluggish"))
        .unwrap();
    m.add("alice", &doc("aaaaaaaa2", 1, "dark colours"))
        .unwrap();
    m.add("bob", &doc("bbbbbbbb1", 1, "bob's own words"))
        .unwrap();
    let root = s
        .person("alice")
        .unwrap()
        .root()
        .join(VipuneMemory::PROGRAM);
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(kept.contains("sluggish") && !kept.contains("bob"));
    let hits = m.search_meaning("alice", "slow", 10).unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|h| h.related));
    // The words went on standard input, never among the arguments.
    let asked = std::fs::read_to_string(root.join("asked")).unwrap();
    assert_eq!(asked, "slow\n");
    // Every start was `vipune mcp` with no word of hers.
    let args = std::fs::read_to_string(root.join("args")).unwrap();
    assert!(!args.is_empty());
    assert!(args.lines().all(|l| l == "--project obeya mcp"), "{args}");
    for word in ["sluggish", "dark", "colours", "slow"] {
        assert!(!args.contains(word), "{word} in {args}");
    }
    m.remove("alice", "acme", "aaaaaaaa1").unwrap();
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(!kept.contains("sluggish") && kept.contains("dark colours"));
    m.clear("alice").unwrap();
    assert!(!root.join("kept").exists());
}

/// The stand-in `vipune` with each `store_memory` answer padded to over
/// 64 KiB, so a refill of more than 16 lines prints more than 1 MiB.
fn vipune_long_answers() -> String {
    let script = VIPUNE
        .replacen(
            "store=\"$HOME/kept\"\n",
            "store=\"$HOME/kept\"\npad=$(head -c 65536 /dev/zero | tr '\\0' x)\n",
            1,
        )
        .replacen(
            r#""isError":false}}\n' "$id" "$id""#,
            r#""isError":false},"pad":"%s"}\n' "$id" "$id" "$pad""#,
            1,
        );
    assert_eq!(script.matches("$pad").count(), 1, "{script}");
    script
}

/// The 1 MiB bound is each answer's, never a talk's: a refill of 20
/// lines, whose answers print 1.3 MiB in one talk, keeps every line
/// (#272: before, the talk was cut off at its 1 MiB and the rest of the
/// lines lost meaning).
#[test]
fn a_refill_whose_answers_pass_one_mib_keeps_every_line() {
    let dir = TestDir::new();
    let bin = dir.path().join("vipune");
    write_exe(&bin, &vipune_long_answers());
    let s = stores(&dir);
    let m = VipuneMemory::new(s.clone(), bin, models(), obeya::secrets::scrubbed);
    m.add("alice", &doc("aaaaaaaa1", 1, "the console is sluggish"))
        .unwrap();
    for n in 1..=20 {
        m.add(
            "alice",
            &doc("aaaaaaaa2", n, &format!("line number {n} ends")),
        )
        .unwrap();
    }
    m.remove("alice", "acme", "aaaaaaaa1").unwrap();
    let root = s
        .person("alice")
        .unwrap()
        .root()
        .join(VipuneMemory::PROGRAM);
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(!kept.contains("sluggish"), "{kept}");
    for n in 1..=20 {
        assert!(
            kept.contains(&format!("line number {n} ends")),
            "{n}: {kept}"
        );
    }
    assert_eq!(kept.lines().count(), 20, "{kept}");
    assert_eq!(m.search_meaning("alice", "slow", 30).unwrap().len(), 20);
}

/// A `vipune` that ends without success before it answers, or prints
/// what is not MCP's JSON.
const VIPUNE_REFUSES: &str = "#!/bin/sh\nexit 1\n";
const VIPUNE_GARBLES: &str = "#!/bin/sh\nprintf 'not json\\n'\ncat > /dev/null\n";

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
        models(),
        obeya::secrets::scrubbed,
    );
    assert_eq!(m.add("alice", &line), Err(Fail::Down));
    assert_eq!(m.search_meaning("alice", "slow", 10), Err(Fail::Down));
    // The words went into the local index all the same.
    assert_eq!(m.search_words("alice", "console", 10).unwrap().len(), 1);

    let m = VipuneMemory::new(s.clone(), refuses, models(), obeya::secrets::scrubbed);
    assert_eq!(m.add("alice", &line), Err(Fail::Refused));
    assert_eq!(m.search_meaning("alice", "slow", 10), Err(Fail::Refused));
    // The removal is done once the store is dropped: a line that did not
    // go back in misses only meaning, and the removal still went through.
    assert_eq!(m.remove("alice", "acme", "aaaaaaaa2"), Ok(()));
    assert!(!m.search_words("alice", "console", 10).unwrap().is_empty());

    let m = VipuneMemory::new(s.clone(), garbles, models(), obeya::secrets::scrubbed);
    assert_eq!(m.add("alice", &line), Err(Fail::Unreadable));
    assert_eq!(m.search_meaning("alice", "slow", 10), Err(Fail::Unreadable));
}

/// Without the model placed in the shared cache, `vipune` is never
/// started, as it would download the model into the store's home: every
/// call is `Down`, the person's words are still kept in their index, and
/// the shared memory is not made (#272). A cache with the revision named
/// and a file of the model missing is not the model placed, nor one whose
/// ref ends in a newline.
#[test]
fn vipune_is_never_started_without_its_model_placed() {
    let dir = TestDir::new();
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let s = stores(&dir);
    let placed = vipune_models(&dir.path().join("placed"));
    assert!(VipuneMemory::model_placed(&placed));
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let part = vipune_models(&dir.path().join("part"));
    let repo = std::fs::read_dir(placed.join("hub"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name();
    let snapshots = part.join("hub").join(&repo).join("snapshots");
    for snapshot in std::fs::read_dir(&snapshots).unwrap() {
        std::fs::remove_file(snapshot.unwrap().path().join("onnx/model.onnx")).unwrap();
    }
    // A ref ending in a newline: hf-hub, which `vipune` 0.20.3 reads the
    // cache with, reads it untrimmed and finds no snapshot by that name.
    let newline = vipune_models(&dir.path().join("newline"));
    let refs = newline.join("hub").join(&repo).join("refs");
    for r in std::fs::read_dir(&refs).unwrap() {
        let r = r.unwrap().path();
        let commit = std::fs::read_to_string(&r).unwrap();
        std::fs::write(&r, format!("{commit}\n")).unwrap();
    }
    for (n, models) in [empty, part, newline].into_iter().enumerate() {
        assert!(!VipuneMemory::model_placed(&models), "{models:?}");
        let m = VipuneMemory::new(
            s.clone(),
            bin.clone(),
            models.clone(),
            obeya::secrets::scrubbed,
        );
        let line = doc("aaaaaaaa1", 1, "the console is sluggish");
        assert_eq!(m.add("alice", &line), Err(Fail::Down));
        assert_eq!(m.search_meaning("alice", "slow", 10), Err(Fail::Down));
        // Her words went into her index all the same, once a start.
        assert_eq!(m.search_words("alice", "console", 10).unwrap().len(), n + 1);
        let home = dir.path().join("shared");
        assert_eq!(
            VipuneMemory::shared(home.clone(), bin.clone(), models, obeya::secrets::scrubbed).err(),
            Some(Fail::Down)
        );
        let alices = s
            .person("alice")
            .unwrap()
            .root()
            .join(VipuneMemory::PROGRAM);
        assert!(!alices.join("args").exists());
        assert!(!home.join(VipuneMemory::PROGRAM).join("args").exists());
    }
}

/// What `vipune` answers is kept only when it says the line was added:
/// a tool's own failure is `Refused`, an answer of another status
/// `Unreadable`, and neither is read as kept (#272).
#[test]
fn only_a_line_vipune_says_it_added_is_kept() {
    let dir = TestDir::new();
    let s = stores(&dir);
    let line = doc("aaaaaaaa1", 1, "the console is sluggish");
    for (name, from, to, fail) in [
        (
            "tool-fails",
            r#""isError":false}}\n' "$id" "$id""#,
            r#""isError":true}}\n' "$id" "$id""#,
            Fail::Refused,
        ),
        (
            "other-status",
            r#"\\"status\\":\\"added\\""#,
            r#"\\"status\\":\\"kept\\""#,
            Fail::Unreadable,
        ),
    ] {
        let bin = dir.path().join(name);
        let script = VIPUNE.replace(from, to);
        assert_ne!(script, VIPUNE, "{name}");
        write_exe(&bin, &script);
        let m = VipuneMemory::new(s.clone(), bin, models(), obeya::secrets::scrubbed);
        assert_eq!(m.add("alice", &line), Err(fail), "{name}");
        let home = dir.path().join(format!("{name}-shared"));
        let shared = VipuneMemory::shared(
            home.clone(),
            dir.path().join(name),
            models(),
            obeya::secrets::scrubbed,
        )
        .unwrap();
        assert_eq!(shared.add("", &line), Err(fail), "{name}");
        let record = std::fs::read_to_string(home.join("items.json")).unwrap_or_default();
        assert!(!record.contains("aaaaaaaa1"), "{name}: {record}");
    }
}

/// A line kept after its chat is gone is not kept in the index, and so
/// never reaches `vipune` either: a turn that ends after its chat was
/// removed leaves no words in the person's store (#272, AGENTS rule 3).
#[test]
fn vipune_never_takes_a_line_its_chat_no_longer_has() {
    let dir = TestDir::new();
    let bin = dir.path().join("vipune");
    write_exe(&bin, VIPUNE);
    let s = stores(&dir);
    let m = VipuneMemory::new(s.clone(), bin, models(), obeya::secrets::scrubbed);
    m.add("alice", &doc("aaaaaaaa2", 1, "dark colours"))
        .unwrap();
    assert!(s.remove_chat("alice", "acme", "aaaaaaaa1").unwrap().done);
    m.add("alice", &doc("aaaaaaaa1", 3, "kept as it went"))
        .unwrap();
    let root = s
        .person("alice")
        .unwrap()
        .root()
        .join(VipuneMemory::PROGRAM);
    let kept = std::fs::read_to_string(root.join("kept")).unwrap();
    assert!(kept.contains("dark colours"), "{kept}");
    assert!(!kept.contains("kept as it went"), "{kept}");
}

/// A stand-in `vipune` as [`VIPUNE`], whose keeping of a line with the
/// word `late` marks that it has started, beside the store, and then
/// takes two seconds before it keeps the line, making its home again if
/// it is gone, as `vipune` makes its database: a turn's write that is
/// under way when a removal refills the store.
fn vipune_late() -> String {
    let late = VIPUNE.replace(
        VIPUNE_KEEPS,
        r#"case "$words" in *late*) : > "$HOME/../adding"; sleep 2 ;; esac
      mkdir -p "$HOME"
      printf '%s\n' "$words" >> "$store""#,
    );
    assert_ne!(late, VIPUNE);
    late
}

/// The refill race of #262's review: a line whose write to `vipune` is
/// under way when its chat's removal refills the store is not left in
/// the store made again. A write and a refill of one person's store take
/// turns, so the refill drops the line or the line was never kept.
#[test]
fn a_line_vipune_takes_while_its_chat_is_removed_is_not_left_in_the_store() {
    let dir = TestDir::new();
    let bin = dir.path().join("vipune");
    write_exe(&bin, &vipune_late());
    let s = stores(&dir);
    let m = Arc::new(VipuneMemory::new(
        s.clone(),
        bin,
        models(),
        obeya::secrets::scrubbed,
    ));
    m.add("alice", &doc("aaaaaaaa2", 1, "dark colours"))
        .unwrap();
    let person = s.person("alice").unwrap().root().to_owned();
    let writer = {
        let m = Arc::clone(&m);
        std::thread::spawn(move || m.add("alice", &doc("aaaaaaaa1", 2, "a late answer")))
    };
    let started = std::time::Instant::now();
    while !person.join("adding").exists() {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the write started"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    m.remove("alice", "acme", "aaaaaaaa1").unwrap();
    assert!(s.remove_chat("alice", "acme", "aaaaaaaa1").unwrap().done);
    let _ = writer.join().unwrap();
    let kept = std::fs::read_to_string(person.join(VipuneMemory::PROGRAM).join("kept")).unwrap();
    assert!(kept.contains("dark colours"), "{kept}");
    assert!(!kept.contains("a late answer"), "{kept}");
}

/// The same race for a clearing: a line whose write to `vipune` is under
/// way when the person's history is cleared is not left in the store the
/// clearing made again, as the write and the refill take turns.
#[test]
fn a_line_vipune_takes_while_the_history_is_cleared_is_not_left_in_the_store() {
    let dir = TestDir::new();
    let bin = dir.path().join("vipune");
    write_exe(&bin, &vipune_late());
    let s = stores(&dir);
    let m = Arc::new(VipuneMemory::new(
        s.clone(),
        bin,
        models(),
        obeya::secrets::scrubbed,
    ));
    let person = s.person("alice").unwrap().root().to_owned();
    let writer = {
        let m = Arc::clone(&m);
        std::thread::spawn(move || m.add("alice", &doc("aaaaaaaa1", 2, "a late answer")))
    };
    let started = std::time::Instant::now();
    while !person.join("adding").exists() {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the write started"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    m.clear("alice").unwrap();
    assert_eq!(s.clear("alice").unwrap().done.chats, 2);
    let _ = writer.join().unwrap();
    let kept = std::fs::read_to_string(person.join(VipuneMemory::PROGRAM).join("kept"))
        .unwrap_or_default();
    assert!(!kept.contains("a late answer"), "{kept}");
}

/// One port, two kinds (#272): a person's lines, kept in their own memory
/// and in their own vipune store, are never what a search of the shared
/// memory returns, whoever asks; shared items are kept in the shared
/// store alone, which is no person's folder. Each memory says its kind.
#[test]
fn a_shared_read_never_reaches_a_persons_lines() {
    let dir = TestDir::new();
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let s = stores(&dir);
    let local = LocalMemory::new(s.clone());
    let personal = VipuneMemory::new(s.clone(), bin.clone(), models(), obeya::secrets::scrubbed);
    let home = dir.path().join("state").join("shared");
    let shared =
        VipuneMemory::shared(home.clone(), bin, models(), obeya::secrets::scrubbed).unwrap();
    assert_eq!(local.kind(), Kind::Personal);
    assert_eq!(personal.kind(), Kind::Personal);
    assert_eq!(shared.kind(), Kind::Shared);

    let private = "alice's own console is sluggish";
    local.add("alice", &doc("aaaaaaaa1", 1, private)).unwrap();
    personal
        .add("alice", &doc("aaaaaaaa2", 1, private))
        .unwrap();
    let item = Doc {
        factory: "acme".into(),
        cid: "ticket-12".into(),
        seq: 1,
        at: 1,
        who: "industry".into(),
        text: "the release ships the console fix".into(),
    };
    shared.add("alice", &item).unwrap();

    for login in ["alice", "bob"] {
        let hits = shared.search_meaning(login, "console", 10).unwrap();
        assert_eq!(hits.len(), 1, "{login}: {hits:?}");
        assert_eq!(hits[0].cid, "ticket-12", "{login}: {hits:?}");
        assert!(
            hits.iter().all(|h| !h.snippet.contains("sluggish")),
            "{login}: {hits:?}"
        );
        // The shared store has no index of words, so none of a person's.
        assert!(
            shared
                .search_words(login, "sluggish", 10)
                .unwrap()
                .is_empty()
        );
    }

    // The shared item is in the shared store alone, and the shared store
    // holds no person's line.
    let shared_kept =
        std::fs::read_to_string(home.join(VipuneMemory::PROGRAM).join("kept")).unwrap();
    assert!(shared_kept.contains("console fix"), "{shared_kept}");
    assert!(!shared_kept.contains("sluggish"), "{shared_kept}");
    let alices = s
        .person("alice")
        .unwrap()
        .root()
        .join(VipuneMemory::PROGRAM);
    assert!(!alices.starts_with(&home));
    let alice_kept = std::fs::read_to_string(alices.join("kept")).unwrap();
    assert!(alice_kept.contains("sluggish"), "{alice_kept}");
    assert!(!alice_kept.contains("console fix"), "{alice_kept}");
    assert!(
        local
            .search_words("alice", "release", 10)
            .unwrap()
            .is_empty()
    );
    // The person's own memory is still theirs alone: her two lines, one
    // through each personal memory, in her own index.
    assert_eq!(
        local.search_words("alice", "sluggish", 10).unwrap().len(),
        2
    );
    assert!(
        local
            .search_words("bob", "sluggish", 10)
            .unwrap()
            .is_empty()
    );

    // Forgetting one shared item is not built yet: refused, never done in
    // silence, and the shared store is left as it was.
    assert_eq!(
        shared.remove("alice", "acme", "ticket-12"),
        Err(Fail::Refused)
    );
    assert_eq!(shared.clear("alice"), Err(Fail::Refused));
    assert_eq!(
        std::fs::read_to_string(home.join(VipuneMemory::PROGRAM).join("kept")).unwrap(),
        shared_kept
    );
}

/// Over the app and a stand-in `vipune`, as `main.rs` composes them: what
/// a person says in a ticket's chat, the helper's answer there and the
/// person's login stay out of the shared store, while the ticket's own
/// record goes in (AGENTS rule 3, #272).
#[tokio::test]
async fn the_shared_store_holds_the_tickets_record_and_no_persons_line() {
    let bins = TestDir::new();
    let bin = bins.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let home = bins.path().join("shared");
    let shared =
        VipuneMemory::shared(home.clone(), bin, models(), obeya::secrets::scrubbed).unwrap();
    let w = World::with_shared_memory(Arc::new(shared));
    let c = w.sign_in("alice").await;
    let mut v = crate::common::view(431, "needs_person", "Stopped", json!([]));
    v["title"] = json!("Index ticket titles and bodies");
    v["text"] = json!("Search finds tickets by their bodies.");
    v["pending"] =
        json!({"kind": "retry", "choice": null, "by": "carolpresser", "at": 0, "stale": false});
    w.industry.set(Ask::Ticket(431), v);
    w.model.says("helperwombat looked at it.");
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
    w.model.says("helperwombat again.");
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

    let kept = std::fs::read_to_string(home.join(VipuneMemory::PROGRAM).join("kept")).unwrap();
    assert!(
        kept.contains("[obeya acme ticket-431 0 0 factory] #431 Index ticket titles and bodies"),
        "{kept}"
    );
    assert!(
        kept.contains("Search finds tickets by their bodies."),
        "{kept}"
    );
    for word in [
        "alice",
        "zanzibarquokka",
        "helperwombat",
        "carolpresser",
        cid.as_str(),
    ] {
        assert!(!kept.contains(word), "{word} in the shared store: {kept}");
    }
    // Her line is in her own memory alone.
    assert_eq!(
        w.memory
            .search_words("alice", "zanzibarquokka", 10)
            .unwrap()
            .len(),
        1
    );
}

/// Over the app and a stand-in `vipune` that answers a search with all it
/// holds, as `main.rs` composes them: tickets read in acme and in beta go
/// into the one shared store, and a reader of acme recalls acme's ticket
/// alone, as the factory's record; a person the tracker hides acme from is
/// no reader of it (#272).
#[tokio::test]
async fn a_reader_recalls_from_the_shared_store_only_the_factory_they_read() {
    let bins = TestDir::new();
    let bin = bins.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let home = bins.path().join("shared");
    let shared =
        VipuneMemory::shared(home.clone(), bin, models(), obeya::secrets::scrubbed).unwrap();
    let w = World::with_shared_memory(Arc::new(shared));
    let c = w.sign_in("alice").await;
    let mut v = crate::common::view(431, "needs_person", "Stopped", json!([]));
    v["title"] = json!("Index ticket titles and bodies");
    w.industry.set_on("acme", Ask::Ticket(431), v);
    let mut v = crate::common::view(77, "needs_person", "Stopped", json!([]));
    v["title"] = json!("Beta's own secret plan");
    v["factory"] = json!("beta");
    w.industry.set_on("beta", Ask::Ticket(77), v);
    for (f, n) in [("acme", 431), ("beta", 77)] {
        let r = w
            .call(
                Method::GET,
                &format!("/api/f/{f}/t/{n}/view"),
                None,
                Some(&c),
            )
            .await;
        assert_eq!(r.status, 200, "{}", r.text);
    }
    w.app.settled().await;
    let kept = std::fs::read_to_string(home.join(VipuneMemory::PROGRAM).join("kept")).unwrap();
    assert!(kept.contains("Beta's own secret plan"), "{kept}");

    let who = obeya::web::Who {
        login: "alice".to_owned(),
        id: "cookie-alice".to_owned(),
        industry: "frame-alice".to_owned(),
    };
    let acme = w.app.reader(&who, "acme").await.unwrap();
    let got = w.app.recall(&acme, "index titles", 10).unwrap();
    assert!(!got.shared.is_empty(), "{got:?}");
    for h in &got.shared {
        assert_eq!((h.factory.as_str(), h.cid.as_str()), ("acme", "ticket-431"));
        assert_eq!(h.who, "factory");
        assert!(!h.snippet.contains("Beta"), "{h:?}");
    }

    w.industry.hidden("beta");
    let bob = obeya::web::Who {
        login: "bob".to_owned(),
        id: "cookie-bob".to_owned(),
        industry: "frame-bob".to_owned(),
    };
    assert!(w.app.reader(&bob, "beta").await.is_err());
}

/// The shared memory is made only once its program answered a first
/// search in the shared store: a missing program is `Down`, one that ends
/// without success `Refused`, one that answers in a shape memory cannot
/// read `Unreadable`, so Obeya stops before it serves (AGENTS rule 4).
#[test]
fn the_shared_memory_is_made_only_once_its_program_answers() {
    let dir = TestDir::new();
    let home = dir.path().join("shared");
    let refuses = dir.path().join("refuses");
    write_exe(&refuses, VIPUNE_REFUSES);
    let garbles = dir.path().join("garbles");
    write_exe(&garbles, VIPUNE_GARBLES);
    let made = |bin: std::path::PathBuf| {
        VipuneMemory::shared(home.clone(), bin, models(), obeya::secrets::scrubbed)
            .map(|m| m.kind())
    };
    assert_eq!(made(dir.path().join("missing")), Err(Fail::Down));
    assert_eq!(made(refuses), Err(Fail::Refused));
    assert_eq!(made(garbles), Err(Fail::Unreadable));
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    assert_eq!(made(bin), Ok(Kind::Shared));
    // The first search was read-only and named no words among the
    // arguments.
    let root = home.join(VipuneMemory::PROGRAM);
    assert!(!root.join("kept").exists());
    let args = std::fs::read_to_string(root.join("args")).unwrap();
    assert!(!args.is_empty());
    assert!(args.lines().all(|l| l == "--project obeya mcp"), "{args}");
    let sent = std::fs::read_to_string(root.join("sent")).unwrap();
    assert!(
        sent.contains(r#""name":"search_memories""#) && sent.contains(r#""no_touch":true"#),
        "{sent}"
    );
    assert!(!sent.contains("store_memory"), "{sent}");
}

/// A shared item as the shared memory's writer gives it: the factory's
/// record, at 0, in no one's name.
fn item(cid: &str, text: &str) -> Doc {
    Doc {
        factory: "acme".into(),
        cid: cid.into(),
        seq: 0,
        at: 0,
        who: "factory".into(),
        text: text.into(),
    }
}

/// The lines the shared store under `home` holds.
fn shared_kept(home: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(home.join(VipuneMemory::PROGRAM).join("kept"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// How many lines of `lines` hold `word`.
fn holding(lines: &[String], word: &str) -> usize {
    lines.iter().filter(|l| l.contains(word)).count()
}

/// The shared store holds each item once (#272): an item written again,
/// in the same run or after a restart (the memory made again over the
/// same folder), is not a second copy, and `vipune` is not asked to add
/// it again.
#[test]
fn a_shared_item_written_again_after_a_restart_is_kept_once() {
    let dir = TestDir::new();
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let home = dir.path().join("shared");
    let head = item("ticket-12", "#12 the release ships the console fix");
    let release = item("release-5", "Release 0.9 (version 0.9.0)");
    let m = VipuneMemory::shared(
        home.clone(),
        bin.clone(),
        models(),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    m.add("", &head).unwrap();
    m.add("", &release).unwrap();
    m.add("", &head).unwrap();
    drop(m);
    let m = VipuneMemory::shared(home.clone(), bin, models(), obeya::secrets::scrubbed).unwrap();
    m.add("", &head).unwrap();
    m.add("", &release).unwrap();
    let kept = shared_kept(&home);
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert_eq!(holding(&kept, "console fix"), 1, "{kept:?}");
    assert_eq!(holding(&kept, "Release 0.9"), 1, "{kept:?}");
    let sent = std::fs::read_to_string(home.join(VipuneMemory::PROGRAM).join("sent")).unwrap();
    assert_eq!(
        sent.lines()
            .filter(|l| l.contains(r#""name":"store_memory""#))
            .count(),
        2,
        "{sent}"
    );
}

/// A changed text takes the older one's place (#272): the store holds
/// the newer line of the item alone, and every other item still once.
#[test]
fn a_changed_shared_item_takes_the_older_ones_place() {
    let dir = TestDir::new();
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let home = dir.path().join("shared");
    let m = VipuneMemory::shared(
        home.clone(),
        bin.clone(),
        models(),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    m.add("", &item("ticket-12", "#12 Stopped, needs a person"))
        .unwrap();
    m.add("", &item("release-5", "Release 0.9")).unwrap();
    m.add("", &item("ticket-12", "#12 Done")).unwrap();
    let kept = shared_kept(&home);
    assert_eq!(holding(&kept, "ticket-12"), 1, "{kept:?}");
    assert_eq!(holding(&kept, "#12 Done"), 1, "{kept:?}");
    assert_eq!(holding(&kept, "Stopped"), 0, "{kept:?}");
    assert_eq!(holding(&kept, "Release 0.9"), 1, "{kept:?}");
    // And it stays so after a restart.
    drop(m);
    let m = VipuneMemory::shared(home.clone(), bin, models(), obeya::secrets::scrubbed).unwrap();
    m.add("", &item("ticket-12", "#12 Done")).unwrap();
    assert_eq!(shared_kept(&home), kept);
}

/// A write that did not finish leaves no copy the store's record does not
/// know of (#272): a `vipune` that kept the line and then failed, a crash
/// between the store and its record, or a store kept before its record
/// was, is made again from the record, so the item is still held once.
#[test]
fn a_change_left_unfinished_makes_the_shared_store_again() {
    let dir = TestDir::new();
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    // Keeps the line it is given, then ends without success.
    let fails = dir.path().join("fails");
    let keeps_then_fails = VIPUNE.replace(VIPUNE_KEEPS, &format!("{VIPUNE_KEEPS}; exit 1"));
    assert_ne!(keeps_then_fails, VIPUNE);
    write_exe(&fails, &keeps_then_fails);
    let home = dir.path().join("shared");
    let head = item("ticket-12", "#12 the console fix");

    let m = VipuneMemory::shared(home.clone(), fails, models(), obeya::secrets::scrubbed).unwrap();
    assert_eq!(m.add("", &head), Err(Fail::Refused));
    assert_eq!(holding(&shared_kept(&home), "console fix"), 1);
    drop(m);
    // Written again, by a `vipune` that answers: once.
    let m = VipuneMemory::shared(
        home.clone(),
        bin.clone(),
        models(),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    m.add("", &head).unwrap();
    assert_eq!(holding(&shared_kept(&home), "console fix"), 1);
    drop(m);

    // A crash after `vipune` kept a line and before the record said so:
    // the mark is left, and the line the record does not know is gone at
    // the next start.
    let root = home.join(VipuneMemory::PROGRAM);
    std::fs::write(home.join("changing"), b"").unwrap();
    let mut kept = std::fs::read_to_string(root.join("kept")).unwrap();
    kept.push_str("[obeya acme ticket-13 0 0 factory] #13 a line half written\n");
    std::fs::write(root.join("kept"), kept).unwrap();
    let m = VipuneMemory::shared(
        home.clone(),
        bin.clone(),
        models(),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    let kept = shared_kept(&home);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(holding(&kept, "console fix"), 1, "{kept:?}");
    assert!(!home.join("changing").exists());
    drop(m);

    // A store with no record beside it: what it holds is not known, so it
    // is dropped, and the item written again is held once.
    std::fs::remove_file(home.join("items.json")).unwrap();
    let m = VipuneMemory::shared(home.clone(), bin, models(), obeya::secrets::scrubbed).unwrap();
    assert!(shared_kept(&home).is_empty());
    m.add("", &head).unwrap();
    assert_eq!(holding(&shared_kept(&home), "console fix"), 1);

    // The same while it runs, with no restart between: a write that left
    // the mark and a line the record does not know of, then the next
    // write, even of an item the store holds as it is, makes the store
    // again from the record.
    std::fs::write(home.join("changing"), b"").unwrap();
    let mut kept = std::fs::read_to_string(root.join("kept")).unwrap();
    kept.push_str("[obeya acme ticket-14 0 0 factory] #14 a line the record never had\n");
    std::fs::write(root.join("kept"), kept).unwrap();
    m.add("", &head).unwrap();
    let kept = shared_kept(&home);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(holding(&kept, "console fix"), 1, "{kept:?}");
    assert!(!home.join("changing").exists());
}

/// A `vipune` that is gone, or that answers but takes no line, loses
/// nothing the shared store's record knows (#272): across two writes and
/// a start each, the record and the mark stay as they were, a `vipune`
/// that is gone leaves the store too, and once it answers again the store
/// is made again from the record, each item once.
#[test]
fn the_shared_record_outlives_a_vipune_that_is_down_across_two_writes() {
    let dir = TestDir::new();
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let home = dir.path().join("shared");
    let head = item("ticket-12", "#12 the console fix");
    let release = item("release-5", "Release 0.9");
    let m = VipuneMemory::shared(
        home.clone(),
        bin.clone(),
        models(),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    m.add("", &head).unwrap();
    m.add("", &release).unwrap();
    let record = std::fs::read(home.join("items.json")).unwrap();
    let kept = shared_kept(&home);
    assert_eq!(kept.len(), 2, "{kept:?}");
    let same = |what: &str| {
        assert_eq!(
            std::fs::read(home.join("items.json")).unwrap(),
            record,
            "the record after {what}"
        );
        assert!(home.join("changing").exists(), "the mark after {what}");
    };

    // Gone: a new item, then a changed one, which makes the store again.
    std::fs::remove_file(&bin).unwrap();
    assert_eq!(m.add("", &item("ticket-13", "#13 new")), Err(Fail::Down));
    assert_eq!(m.add("", &item("ticket-12", "#12 Done")), Err(Fail::Down));
    same("two writes while it is gone");
    assert_eq!(shared_kept(&home), kept);
    drop(m);
    assert_eq!(
        VipuneMemory::shared(
            home.clone(),
            bin.clone(),
            models(),
            obeya::secrets::scrubbed
        )
        .err(),
        Some(Fail::Down)
    );
    same("a start while it is gone");
    assert_eq!(shared_kept(&home), kept);

    // It answers a search and takes no line: the store is made again
    // with nothing in it, and the record still says what it should hold.
    let takes_none = VIPUNE.replace(VIPUNE_KEEPS, "exit 1");
    assert_ne!(takes_none, VIPUNE);
    write_exe(&bin, &takes_none);
    assert_eq!(
        VipuneMemory::shared(
            home.clone(),
            bin.clone(),
            models(),
            obeya::secrets::scrubbed
        )
        .err(),
        Some(Fail::Refused)
    );
    same("a start that took no line");

    // Back: made again from the record, each item once, the mark gone.
    write_exe(&bin, VIPUNE);
    let m = VipuneMemory::shared(home.clone(), bin, models(), obeya::secrets::scrubbed).unwrap();
    let back = shared_kept(&home);
    assert_eq!(back.len(), 2, "{back:?}");
    assert_eq!(holding(&back, "console fix"), 1, "{back:?}");
    assert_eq!(holding(&back, "Release 0.9"), 1, "{back:?}");
    assert!(!home.join("changing").exists());
    m.add("", &release).unwrap();
    assert_eq!(shared_kept(&home), back);
}

/// A `vipune` that answers a search and takes no line, met while Obeya
/// runs: two writes, each making the store again, keep the record and
/// the mark (#272).
#[test]
fn the_shared_record_outlives_a_vipune_that_takes_no_line_across_two_writes() {
    let dir = TestDir::new();
    let bin = dir.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let home = dir.path().join("shared");
    let m = VipuneMemory::shared(
        home.clone(),
        bin.clone(),
        models(),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    m.add("", &item("ticket-12", "#12 the console fix"))
        .unwrap();
    m.add("", &item("release-5", "Release 0.9")).unwrap();
    let record = std::fs::read(home.join("items.json")).unwrap();
    write_exe(&bin, &VIPUNE.replace(VIPUNE_KEEPS, "exit 1"));
    // A changed item, then the mark left by it makes the next write remake.
    assert_eq!(
        m.add("", &item("ticket-12", "#12 Done")),
        Err(Fail::Refused)
    );
    assert_eq!(
        m.add("", &item("release-5", "Release 0.9")),
        Err(Fail::Refused)
    );
    assert_eq!(std::fs::read(home.join("items.json")).unwrap(), record);
    assert!(home.join("changing").exists());
}

/// Over the app, as `main.rs` composes it, across a restart and a change
/// (#272): a ticket read in one run and again in the next is held once,
/// its changed head takes the older one's place, and no person's line,
/// login or comment reaches the shared store or its record, before or
/// after (AGENTS rule 3).
#[tokio::test]
async fn the_shared_store_keeps_each_item_once_across_a_restart_and_no_persons_line() {
    let bins = TestDir::new();
    let bin = bins.path().join(VipuneMemory::PROGRAM);
    write_exe(&bin, VIPUNE);
    let home = bins.path().join("shared");
    let view = |says: &str| {
        let mut v = crate::common::view(431, "needs_person", says, json!([]));
        v["title"] = json!("Index ticket titles and bodies");
        v["logbook"] = json!([
            {"who": "beatracker", "kind": "opened", "text": "Filed for the index work."},
            {"who": "alice", "kind": "comment",
             "text": "A chat about this ticket, added by @alice: commentmarmot"},
        ]);
        v["pending"] =
            json!({"kind": "retry", "choice": null, "by": "carolpresser", "at": 0, "stale": false});
        v
    };
    let private = [
        "alice",
        "zanzibarquokka",
        "helperwombat",
        "commentmarmot",
        "carolpresser",
        "beatracker",
    ];
    let run = |says: &'static str| {
        let home = home.clone();
        let bin = bin.clone();
        async move {
            let shared =
                VipuneMemory::shared(home, bin, models(), obeya::secrets::scrubbed).unwrap();
            let w = World::with_shared_memory(Arc::new(shared));
            let c = w.sign_in("alice").await;
            w.industry.set(Ask::Ticket(431), view(says));
            let cid = said(&w, &c, "my own zanzibarquokka").await;
            w.model.says("helperwombat looked at it.");
            let r = w
                .call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
                .await;
            assert_eq!(r.status, 200, "{}", r.text);
            w.app.settled().await;
            // Her line is in her own memory alone.
            assert_eq!(
                w.memory
                    .search_words("alice", "zanzibarquokka", 10)
                    .unwrap()
                    .len(),
                1
            );
            cid
        }
    };
    let first = run("Stopped, needs a person").await;
    let once = shared_kept(&home);
    assert_eq!(holding(&once, "ticket-431 0 "), 1, "{once:?}");
    assert_eq!(holding(&once, "ticket-431 1 "), 1, "{once:?}");
    // The next run, the same ticket: nothing more.
    let second = run("Stopped, needs a person").await;
    assert_eq!(shared_kept(&home), once);
    // The run after, the ticket changed: its head takes the older one's
    // place, and its entry is still held once.
    let third = run("Done").await;
    let after = shared_kept(&home);
    assert_eq!(holding(&after, "ticket-431 0 "), 1, "{after:?}");
    assert_eq!(holding(&after, "Done"), 1, "{after:?}");
    assert_eq!(holding(&after, "Stopped"), 0, "{after:?}");
    assert_eq!(holding(&after, "ticket-431 1 "), 1, "{after:?}");
    let record = std::fs::read_to_string(home.join("items.json")).unwrap();
    let all = format!("{}\n{record}", after.join("\n"));
    for word in private
        .iter()
        .copied()
        .chain([first.as_str(), second.as_str(), third.as_str()])
    {
        assert!(!all.contains(word), "{word} in the shared store:\n{all}");
    }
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

/// Memory forgets again once the store has removed (the refill race of
/// #262's review): a line kept between memory's forgetting and the
/// store's commit is out of memory too. Each forgetting says whether the
/// chat was still in the store when memory heard it.
#[tokio::test]
async fn a_removal_and_a_clearing_forget_again_once_the_store_has_removed() {
    for clearing in [false, true] {
        let w = World::new();
        let alice = w.sign_in("alice").await;
        let cid = said(&w, &alice, "Is dark mode on track").await;
        let heard: Arc<std::sync::Mutex<Vec<bool>>> = Arc::default();
        let (store, seen, at) = (Arc::clone(&w.store), Arc::clone(&heard), cid.clone());
        *w.memory.at_forget.lock().unwrap() = Some(Arc::new(move || {
            let there = store
                .chats("alice", "acme")
                .unwrap()
                .iter()
                .any(|c| c.cid == at);
            seen.lock().unwrap().push(there);
        }));
        let r = if clearing {
            w.clear_history(&alice).await
        } else {
            w.remove_chat(&alice, &cid, false).await
        };
        assert_eq!(r.status, 200, "{}", r.body);
        assert_eq!(
            *heard.lock().unwrap(),
            vec![true, false],
            "clearing {clearing}: first before the store removes, then after"
        );
    }
}

/// A second forgetting that fails is said in the log; the chat is gone
/// all the same, as the store has removed it.
#[tokio::test]
async fn a_second_forgetting_that_fails_is_logged_and_the_removal_stands() {
    for clearing in [false, true] {
        let w = World::new();
        let alice = w.sign_in("alice").await;
        let cid = said(&w, &alice, "Is dark mode on track").await;
        let mut live = crate::web::stream(&w, &alice).await;
        let (memory, calls) = (Arc::clone(&w.memory), Arc::new(AtomicUsize::new(0)));
        let seen = Arc::clone(&calls);
        let memory = Arc::downgrade(&memory);
        *w.memory.at_forget.lock().unwrap() = Some(Arc::new(move || {
            if seen.fetch_add(1, Ordering::SeqCst) == 1
                && let Some(m) = memory.upgrade()
            {
                m.play(MemoryPlay::Refused);
            }
        }));
        let r = if clearing {
            w.clear_history(&alice).await
        } else {
            w.remove_chat(&alice, &cid, false).await
        };
        assert_eq!(r.status, 200, "clearing {clearing}: {}", r.body);
        assert!(heard_gone(&mut live, &cid).await, "clearing {clearing}");
        assert_eq!(calls.load(Ordering::SeqCst), 2, "clearing {clearing}");
        let logged = w.logged.lock().unwrap().join("\n");
        assert!(
            logged.contains("forgetting it again") && logged.contains("refused"),
            "clearing {clearing}: {logged}"
        );
    }
}

/// One key per removal intent (#463, the retired OB-82 gap): the logbook
/// entry is posted before memory and the store remove the chat, and a
/// retried removal sends the same key, so industry answers the first
/// press's url and posts the entry once.
#[tokio::test]
async fn a_logged_removal_retried_with_one_key_posts_the_entry_once() {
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
        _ => panic!("a comment call"),
    };
    assert!(
        key(0).is_some() && key(0) == key(1),
        "a retry reuses one key"
    );
    assert_eq!(w.industry.comment_posts(431), 1, "one logbook entry");
}

/// The 409 whose sentence says the key is on its way is never counted as
/// posted: the chat stays, nothing is removed, and a later retry with the
/// same key posts the entry once.
#[tokio::test]
async fn a_removal_whose_key_is_on_its_way_stays_pending_until_the_retry_posts() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&alice))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.model.says("It is on track for 0.9.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Is dark mode on track", "files": [], "version": v})),
        Some(&alice),
    )
    .await;
    w.app.settled().await;
    w.industry.comment_on_way(431);
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert!(!r.body.get("logged").is_some_and(|v| !v.is_null()));
    assert!(still_reads(&w, &alice, &cid).await, "the chat stays");
    w.industry
        .set(Ask::Comment(431), json!({"url": "https://t/431#c"}));
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["logged"], "https://t/431#c");
    assert_eq!(w.industry.calls(&Ask::Comment(431)).len(), 2);
    assert_eq!(w.industry.comment_posts(431), 1, "one logbook entry");
}

/// A server error is never treated as posted: the removal stops, the
/// person is told nothing was logged, and the retry presses again and
/// posts once.
#[tokio::test]
async fn a_removal_whose_logbook_post_hits_a_server_error_is_not_told_it_was_logged() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&alice))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.model.says("It is on track for 0.9.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Is dark mode on track", "files": [], "version": v})),
        Some(&alice),
    )
    .await;
    w.app.settled().await;
    w.industry.fail(Ask::Comment(431), Down::Unreachable);
    let r = w.remove_chat(&alice, &cid, true).await;
    assert_eq!(r.status, 502, "{}", r.body);
    assert!(!r.body.get("logged").is_some_and(|v| !v.is_null()));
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
    let m = VipuneMemory::new(s.clone(), bin, models(), obeya::secrets::scrubbed);
    m.add("alice", &doc("aaaaaaaa1", 1, "the program's own name"))
        .unwrap();
    // The store folder is the constant, not a second written word.
    let root = s
        .person("alice")
        .unwrap()
        .root()
        .join(VipuneMemory::PROGRAM);
    assert!(root.join("kept").exists());
}
