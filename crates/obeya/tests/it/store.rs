use std::os::unix::fs::PermissionsExt as _;

use obeya::store::{self, Chat, Choices, Draft, LineData, Speaker, Stale, Stores};

use crate::common::TestDir;

fn chat(cid: &str, factory: &str) -> Chat {
    Chat {
        cid: cid.to_owned(),
        factory: factory.to_owned(),
        helper: "Puolukka".to_owned(),
        title: None,
        kind: obeya::store::ChatKind::Wizard,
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
fn a_login_is_never_in_a_file_name() {
    assert_eq!(store::key_of("Alice"), store::key_of("alice"));
    assert_eq!(store::key_of("alice").len(), 32);
    let dir = TestDir::new();
    let s = Stores::open(&dir.path().join("state")).unwrap();
    s.person("alice").unwrap();
    let names: Vec<String> = std::fs::read_dir(dir.path().join("state/people"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.iter().all(|n| !n.contains("alice")), "{names:?}");
    assert!(names.contains(&format!("{}.db", store::key_of("alice"))));
}

#[test]
fn files_are_the_owners_alone() {
    let dir = TestDir::new();
    let root = dir.path().join("state");
    let s = Stores::open(&root).unwrap();
    s.person("alice").unwrap();
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&root), 0o700);
    assert_eq!(mode(&root.join("people")), 0o700);
    assert_eq!(mode(&root.join("obeya.db")), 0o600);
    assert_eq!(
        mode(&root.join(format!("people/{}.db", store::key_of("alice")))),
        0o600
    );
    let p = s.person("alice").unwrap();
    let on: i64 = p
        .with(|db| db.query_row("PRAGMA secure_delete", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(on, 1);
    let fk: i64 = p
        .with(|db| db.query_row("PRAGMA foreign_keys", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(fk, 1);
}

#[test]
fn lines_versions_and_stale_writes() {
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    let (l, v) = p
        .append(
            "k7m2q9x4a",
            5,
            Speaker::Person,
            "hello",
            LineData::default(),
        )
        .unwrap();
    assert_eq!((l.seq, v), (1, 2));
    let (l, _) = p
        .append(
            "k7m2q9x4a",
            6,
            Speaker::Helper,
            "hi",
            LineData {
                choices: Some(Choices {
                    offer: false,
                    items: vec![],
                    chosen: None,
                }),
                ..LineData::default()
            },
        )
        .unwrap();
    assert_eq!(l.seq, 2);
    assert!(l.open_question());
    assert_eq!(p.bump("k7m2q9x4a", 1).unwrap(), Err(Stale::Changed(3)));
    assert_eq!(p.bump("k7m2q9x4a", 3).unwrap(), Ok(4));
    assert_eq!(p.bump("aaaaaaaa2", 1).unwrap(), Err(Stale::Gone));
    let c = p.chat("acme", "k7m2q9x4a").unwrap().unwrap();
    assert_eq!(c.at, 6);
    assert!(p.chat("beta", "k7m2q9x4a").unwrap().is_none());
    assert_eq!(p.lines("k7m2q9x4a").unwrap().len(), 2);
}

#[test]
fn removing_a_chat_takes_everything_of_it() {
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.append(
        "k7m2q9x4a",
        5,
        Speaker::Person,
        "hello",
        LineData::default(),
    )
    .unwrap();
    p.add_file("k7m2q9x4a", "f1", "a.txt", "text/plain", b"abc", 5)
        .unwrap();
    p.with(|db| db.execute("INSERT INTO memory (text, factory, cid, seq, at, who) VALUES ('hello', 'acme', 'k7m2q9x4a', 1, 5, 'person')", []))
        .unwrap();
    s.watch("alice", "acme", 431, "k7m2q9x4a").unwrap();
    assert!(!s.remove_chat("alice", "beta", "k7m2q9x4a").unwrap());
    assert!(s.remove_chat("alice", "acme", "k7m2q9x4a").unwrap());
    assert!(p.lines("k7m2q9x4a").unwrap().is_empty());
    let left: i64 = p
        .with(|db| db.query_row("SELECT COUNT(*) FROM memory", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(left, 0);
    assert!(s.watchers("acme", 431).is_empty());
    assert!(p.files("k7m2q9x4a", &["f1".to_owned()]).unwrap().is_empty());
}

#[test]
fn clearing_keeps_anchors_commands_and_the_tour() {
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    let mut c = chat("k7m2q9x4a", "acme");
    c.pinned_at = Some(1);
    c.draft = Some(Draft {
        kind: "idea".into(),
        title: "x".into(),
        body: String::new(),
        epic: None,
        split: false,
        subs: vec![],
        filed: None,
        shaped: None,
    });
    p.add_chat(&c).unwrap();
    p.add_chat(&chat("k7m2q9x4b", "beta")).unwrap();
    p.opened("acme", 431, 1).unwrap();
    p.set_anchors("acme", true, false).unwrap();
    p.set_toured(Some(1)).unwrap();
    let cmd = store::Command {
        name: "weekly".into(),
        text: "t".into(),
        by: Some("alice".into()),
        cid: None,
        shared: false,
        builtin: false,
    };
    p.save_command("acme", &cmd, 1).unwrap();
    let out = s.clear("alice").unwrap();
    assert_eq!((out.chats, out.drafts, out.pins, out.recent), (2, 1, 1, 1));
    assert!(p.chats("acme").unwrap().is_empty() && p.chats("beta").unwrap().is_empty());
    assert_eq!(p.anchors("acme").unwrap(), (true, false));
    assert_eq!(p.commands("acme").unwrap().len(), 1);
    // The tour is not offered again after clearing one's history.
    assert!(p.toured().unwrap());
}

#[test]
fn the_tour_is_offered_once_per_person() {
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    assert!(!p.toured().unwrap());
    p.set_toured(Some(5)).unwrap();
    p.set_toured(Some(6)).unwrap();
    assert!(p.toured().unwrap());
    assert!(!s.person("bob").unwrap().toured().unwrap());
    p.set_toured(None).unwrap();
    assert!(!p.toured().unwrap());
}

#[test]
fn recent_tickets_keep_fifty() {
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    for n in 1..=60 {
        p.opened("acme", n, i64::try_from(n).unwrap()).unwrap();
    }
    let r = p.recent("acme").unwrap();
    assert_eq!(r.len(), 50);
    assert_eq!(r[0].0, 60);
}

/// Whether any file of the person's store still holds `word`.
fn on_disk(dir: &std::path::Path, word: &[u8]) -> Vec<String> {
    std::fs::read_dir(dir.join("people"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .filter(|p| {
            std::fs::read(p)
                .unwrap()
                .windows(word.len())
                .any(|w| w == word)
        })
        .map(|p| p.display().to_string())
        .collect()
}

#[test]
fn removed_words_are_not_left_in_any_file() {
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    for (cid, word) in [
        ("k7m2q9x4a", "quixoticzebrafish"),
        ("k7m2q9x4b", "wobblyaardvark"),
    ] {
        p.add_chat(&chat(cid, "acme")).unwrap();
        p.append(cid, 5, Speaker::Person, word, LineData::default())
            .unwrap();
        p.with(|db| {
            db.execute(
                "INSERT INTO memory (text, factory, cid, seq, at, who) VALUES (?1, 'acme', ?2, 1, 5, 'person')",
                [word, cid],
            )
        })
        .unwrap();
    }
    assert!(!on_disk(dir.path(), b"quixoticzebrafish").is_empty());
    assert!(s.remove_chat("alice", "acme", "k7m2q9x4a").unwrap());
    assert_eq!(
        on_disk(dir.path(), b"quixoticzebrafish"),
        Vec::<String>::new()
    );
    assert!(!on_disk(dir.path(), b"wobblyaardvark").is_empty());
    s.clear("alice").unwrap();
    assert_eq!(on_disk(dir.path(), b"wobblyaardvark"), Vec::<String>::new());
}
