//! Obeya's talks with a real `vipune` 0.20.3 (`vipune mcp`), recorded by
//! `tests/vipune-samples/record.sh` with the build and model its
//! `MANIFEST` names, and played back here with no `vipune` and no model:
//! a stand-in prints what `vipune` answered, keeps what Obeya sent, and
//! the test holds Obeya's messages to the recorded ones, byte for byte,
//! and Obeya's reading of the answers to what they say (#272 part 4).
//!
//! Each sample is one start of `vipune`: `NN-name.args` its arguments,
//! `NN-name.in.jsonl` what Obeya sent, `NN-name.out.jsonl` what `vipune`
//! printed. `05-conflict` is not Obeya's: record.sh asks for a line close
//! to one the store holds without `force`, to keep the answer Obeya never
//! takes as kept.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use obeya_adapters::memory::VipuneMemory;
use obeya_port::memory::{Doc, Fail, Memory};

use crate::common::{TestDir, VIPUNE_SAMPLES, vipune_manifest, vipune_models};

fn sample(name: &str) -> String {
    std::fs::read_to_string(Path::new(VIPUNE_SAMPLES).join(name))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A shared item, as the recording wrote them.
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

const HEAD: &str = "#12 the release ships the console fix";
const CLOSE: &str = "#12 the release ships the console fix.";

/// A stand-in that plays `name` back: it prints what `vipune` printed,
/// then keeps what it is sent and its arguments in its home.
fn player(dir: &Path, name: &str) -> PathBuf {
    let bin = dir.join(format!("play-{name}"));
    let out = Path::new(VIPUNE_SAMPLES).join(format!("{name}.out.jsonl"));
    let tmp = bin.with_extension("tmp");
    std::fs::write(
        &tmp,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$HOME/args\"\ncat '{}'\ncat > \"$HOME/got\"\n",
            out.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::process::Command::new("mv")
        .arg(&tmp)
        .arg(&bin)
        .status()
        .unwrap();
    bin
}

/// What the stand-in at `home` was sent and started with, held to the
/// sample `name`.
fn sent_as_recorded(home: &Path, name: &str) {
    let root = home.join(VipuneMemory::PROGRAM);
    let got = std::fs::read_to_string(root.join("got")).unwrap();
    assert_eq!(got, sample(&format!("{name}.in.jsonl")), "{name}");
    let args = std::fs::read_to_string(root.join("args")).unwrap();
    assert_eq!(args, sample(&format!("{name}.args")), "{name}");
}

/// The samples are the ones the `MANIFEST` names, unchanged.
#[test]
fn the_vipune_samples_are_the_recorded_ones() {
    let manifest = sample("MANIFEST");
    let mut named = 0;
    for line in manifest.lines().filter(|l| !l.starts_with('#')) {
        let Some((sum, name)) = line.split_once("  ") else {
            continue;
        };
        let got = obeya_core::digest::hex(&obeya_core::digest::sha256(sample(name).as_bytes()));
        assert_eq!(got, sum, "{name}");
        named += 1;
    }
    assert_eq!(named, 15, "{manifest}");
    assert_eq!(vipune_manifest("vipune"), "0.20.3");
    assert_eq!(vipune_manifest("model"), "BAAI/bge-small-en-v1.5");
}

/// The shared memory's first search, in an empty store: `vipune` answers
/// with no memories, and Obeya with no hits, not a failure.
#[test]
fn the_first_search_is_answered_as_recorded() {
    let dir = TestDir::new();
    let home = dir.path().join("shared");
    let bin = player(dir.path(), "01-probe");
    let m = VipuneMemory::shared(
        home.clone(),
        bin,
        vipune_models(dir.path()),
        obeya::secrets::scrubbed,
    );
    assert!(m.is_ok(), "{:?}", m.err());
    sent_as_recorded(&home, "01-probe");
}

/// A shared item kept, and one close to it kept beside it: `vipune`
/// answers `added` to each, as Obeya asks with `force`.
#[test]
fn a_line_and_one_close_to_it_are_kept_as_recorded() {
    for (name, cid, text) in [
        ("02-store", "ticket-12", HEAD),
        ("03-store-close", "ticket-13", CLOSE),
    ] {
        let dir = TestDir::new();
        let home = dir.path().join("shared");
        let models = vipune_models(dir.path());
        // Made over a stand-in that answers the first search, then
        // played back for the write.
        let probe = player(dir.path(), "01-probe");
        let m = VipuneMemory::shared(
            home.clone(),
            probe.clone(),
            models,
            obeya::secrets::scrubbed,
        )
        .unwrap();
        let bin = player(dir.path(), name);
        std::fs::rename(&bin, &probe).unwrap();
        assert_eq!(m.add("", &item(cid, text)), Ok(()), "{name}");
        sent_as_recorded(&home, name);
        let record = std::fs::read_to_string(home.join("items.json")).unwrap();
        assert!(record.contains(cid), "{name}: {record}");
        assert!(!home.join("changing").exists(), "{name}");
    }
}

/// A search by meaning: Obeya reads the memories `vipune` found as the
/// items they came from.
#[test]
fn a_search_is_read_as_recorded() {
    let dir = TestDir::new();
    let home = dir.path().join("shared");
    let probe = player(dir.path(), "01-probe");
    let m = VipuneMemory::shared(
        home.clone(),
        probe.clone(),
        vipune_models(dir.path()),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    std::fs::rename(player(dir.path(), "04-search"), &probe).unwrap();
    let hits = m.search_meaning("alice", "console fix", 10).unwrap();
    sent_as_recorded(&home, "04-search");
    let mut cids: Vec<&str> = hits.iter().map(|h| h.cid.as_str()).collect();
    cids.sort_unstable();
    assert_eq!(cids, ["ticket-12", "ticket-13"], "{hits:?}");
    assert!(hits.iter().all(|h| h.related && h.factory == "acme"));
}

/// The answer `vipune` gives a line close to one it holds when it is not
/// told to keep it all the same: a conflict, which Obeya reads as a
/// refusal and never as kept. The record does not take the item, and the
/// mark stays, so the next write makes the store again.
#[test]
fn a_conflict_is_a_refusal_and_never_kept() {
    let dir = TestDir::new();
    let home = dir.path().join("shared");
    let probe = player(dir.path(), "01-probe");
    let m = VipuneMemory::shared(
        home.clone(),
        probe.clone(),
        vipune_models(dir.path()),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    std::fs::rename(player(dir.path(), "05-conflict"), &probe).unwrap();
    assert_eq!(m.add("", &item("ticket-13", CLOSE)), Err(Fail::Refused));
    let record = std::fs::read_to_string(home.join("items.json")).unwrap_or_default();
    assert!(!record.contains("ticket-13"), "{record}");
    assert!(home.join("changing").exists());
    // The conflict is what `vipune` said to the line without `force`.
    assert!(sample("05-conflict.in.jsonl").contains(r#""force":false"#));
    assert!(sample("05-conflict.out.jsonl").contains(r#""type":"conflict""#));
}

/// Records the samples with a real `vipune`: run by record.sh, never in
/// the gate. `OBEYA_VIPUNE_RECORD` names record.sh's folder: `vipune` in
/// it is the recording stand-in, `models` the model, `home` the shared
/// store's folder, and `next` the name the stand-in records the next
/// start under.
#[test]
#[ignore = "run by tests/vipune-samples/record.sh with a real vipune"]
fn record_the_vipune_samples() {
    let dir = PathBuf::from(std::env::var("OBEYA_VIPUNE_RECORD").unwrap());
    let next = |name: &str| std::fs::write(dir.join("next"), name).unwrap();
    next("01-probe");
    let m = VipuneMemory::shared(
        dir.join("home"),
        dir.join("vipune"),
        dir.join("models"),
        obeya::secrets::scrubbed,
    )
    .unwrap();
    next("02-store");
    m.add("", &item("ticket-12", HEAD)).unwrap();
    next("03-store-close");
    m.add("", &item("ticket-13", CLOSE)).unwrap();
    next("04-search");
    let hits = m.search_meaning("alice", "console fix", 10).unwrap();
    assert_eq!(hits.len(), 2, "{hits:?}");
}
