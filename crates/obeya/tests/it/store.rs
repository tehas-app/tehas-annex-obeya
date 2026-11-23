use std::os::unix::fs::PermissionsExt as _;

use obeya::store::{
    self, Action, Chat, Choices, Draft, Line, LineData, Queued, Rest, Speaker, Stale, Stores,
};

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

/// A line stored with `data` as its JSON column, as an older or this Obeya
/// wrote it: the line read, and the column after the store writes the line
/// back.
fn stored_again(data: Option<&str>) -> (Line, Option<String>) {
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.with(|db| {
        db.execute(
            "INSERT INTO lines (cid, seq, at, who, text, data) VALUES ('k7m2q9x4a', 1, 5, 'helper', 'hi', ?1)",
            [data],
        )
    })
    .unwrap();
    let l = p.line("k7m2q9x4a", 1).unwrap().unwrap();
    p.set_line_data("k7m2q9x4a", 1, &l.data).unwrap();
    let back = p
        .with(|db| {
            db.query_row(
                "SELECT data FROM lines WHERE cid = 'k7m2q9x4a' AND seq = 1",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    (l, back)
}

/// The shapes the writers store, each read as its type with nothing left
/// over, and written back as it was.
#[test]
fn stored_lines_read_as_their_types_and_write_back_the_same() {
    let stored = [
        // A helper's answer: a question, a press, a point and a change,
        // shaped (turn.rs).
        r#"{"choices":{"offer":false,"items":[{"id":"c1","label":"Yes","enabled":true,"why":null,"action":{"kind":"reply"}},{"id":"c2","label":"Hold it","enabled":false,"why":"It is frozen.","action":{"kind":"press","n":431,"act":{"kind":"hold","reason":"Waits on the design"}}}],"chosen":null},"press":{"action":{"kind":"hold","reason":"Waits on the design"},"label":"Hold it","n":431},"adds":{"n":431,"point":"Say when.","shaped":["Spec interview"]},"edit":{"n":431,"titleWas":"Old","title":"New","was":"Was.","body":"Is.","base":"b1","state":"open","shaped":["Spec interview"]},"shaped":["Spec interview"]}"#,
        // Every action a choice has had.
        r#"{"choices":{"offer":true,"items":[{"id":"c1","label":"a","enabled":true,"why":null,"action":{"kind":"again"}},{"id":"c2","label":"b","enabled":true,"why":null,"action":{"kind":"keep"}},{"id":"c3","label":"c","enabled":true,"why":null,"action":{"kind":"plan"}},{"id":"c4","label":"d","enabled":true,"why":null,"action":{"kind":"change","n":5}},{"id":"c5","label":"e","enabled":true,"why":null,"action":{"kind":"text","n":5,"point":"P."}},{"id":"c6","label":"f","enabled":true,"why":null,"action":{"kind":"move","pin":{"epic":421},"to":"next","n":422}},{"id":"c7","label":"g","enabled":true,"why":null,"action":{"kind":"move","pin":{"issue":7},"to":"backlog","n":7}},{"id":"c8","label":"h","enabled":true,"why":null,"action":{"kind":"open","n":9}},{"id":"c9","label":"i","enabled":true,"why":null,"action":{"kind":"continue","cid":"k7m2q9x4a"}},{"id":"c10","label":"j","enabled":true,"why":null,"action":{"kind":"continue","cid":"k7m2q9x4a","seq":3}},{"id":"c11","label":"k","enabled":true,"why":null,"action":{"kind":"sendto","cid":"k7m2q9x4a","seq":3}},{"id":"c12","label":"l","enabled":true,"why":null,"action":{"kind":"share","name":"standup"}},{"id":"c13","label":"m","enabled":true,"why":null,"action":{"kind":"press","n":3,"act":{"kind":"answer","choice":"Yes"}}},{"id":"c14","label":"n","enabled":true,"why":null,"action":{"kind":"press","n":3,"act":{"kind":"reply","text":"Fine."}}}],"chosen":"c2"}}"#,
        // The draft card (turn.rs, web/api.rs), filed.
        r#"{"draft":{"kind":"idea","title":"T","body":"B","epic":null,"split":true,"subs":[{"title":"a","body":"b","on":false}],"filed":{"number":436,"subs":[437]},"shaped":{"skills":["p@c:i"],"labels":["Spec"]}}}"#,
        r#"{"draft":{"kind":"problem","title":"T","body":"B","epic":421,"split":false,"subs":[],"filed":null}}"#,
        // The person's line with files, kept for later (web/api.rs, tools.rs).
        r#"{"files":[{"id":"f1","name":"a.png","kind":"image/png","size":12}],"queued":"waiting"}"#,
        r#"{"shaped":["Spec"],"queued":"answered"}"#,
        // Notes (web/chat.rs).
        r#"{"pressed":{"n":431,"kind":"answer","choice":"Yes","at":5}}"#,
        r#"{"pressed":{"n":431,"kind":"top","choice":null,"at":5}}"#,
        r#"{"internal":{"millwright":"m-1"}}"#,
        // Status lines (web/chat.rs).
        r#"{"status":{"n":440,"from":"build","to":"review","by":"person","fromName":"Being built","toName":"Ready to merge","says":"Waits on a review","try":{"url":"https://p.test/440","host":"p.test"}}}"#,
        r#"{"status":{"n":440,"from":"review","to":"review","by":"factory","fromName":"Ready to merge","toName":"Ready to merge","try":{"url":"https://p.test/440","host":"p.test"},"previewUp":true}}"#,
        r#"{"status":{"n":440,"from":null,"to":"queue","by":"factory","fromName":"Somewhere","toName":"In the queue"}}"#,
    ];
    for s in stored {
        let (l, back) = stored_again(Some(s));
        assert_eq!(l.data.rest, Rest::default(), "all of it read: {s}");
        assert_eq!(back.as_deref(), Some(s));
    }
}

/// A failed turn's line was written with `chosen` before `items`: it reads
/// the same, and is written back in the order of the others.
#[test]
fn a_failed_line_reads_and_writes_its_choices_in_one_order() {
    let (l, back) = stored_again(Some(
        r#"{"failed":true,"choices":{"offer":true,"chosen":null,"items":[{"id":"c1","label":"Try again","enabled":true,"why":null,"action":{"kind":"again"}}]}}"#,
    ));
    assert!(l.data.failed);
    assert_eq!(
        l.data.choices.map(|c| c.items[0].action.clone()),
        Some(Action::Again)
    );
    assert_eq!(
        back.as_deref(),
        Some(
            r#"{"failed":true,"choices":{"offer":true,"items":[{"id":"c1","label":"Try again","enabled":true,"why":null,"action":{"kind":"again"}}],"chosen":null}}"#
        )
    );
}

/// A key this Obeya does not know is kept; data that does not read is kept
/// whole and none of it is read; data that is no JSON object is none, as
/// unreadable data has always been.
#[test]
fn what_does_not_read_is_kept_as_it_was() {
    let (l, back) = stored_again(Some(r#"{"queued":"waiting","later":{"x":1}}"#));
    assert_eq!(l.data.queued, Some(Queued::Waiting));
    assert!(!l.data.unread());
    assert_eq!(
        back.as_deref(),
        Some(r#"{"queued":"waiting","later":{"x":1}}"#)
    );
    for odd in [
        r#"{"choices":{"offer":"no"},"queued":"waiting"}"#,
        r#"{"choices":{"offer":true,"items":[{"id":"c1","label":"a","enabled":true,"why":null,"action":{"kind":"dance"}}],"chosen":null}}"#,
        r#"{"failed":"yes"}"#,
    ] {
        let (l, back) = stored_again(Some(odd));
        assert_eq!(l.data.queued, None);
        assert!(l.data.choices.is_none() && !l.data.failed);
        assert_eq!(back.as_deref(), Some(odd));
    }
    // A field set on data that did not read is what is stored.
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    p.with(|db| {
        db.execute(
            "INSERT INTO lines (cid, seq, at, who, text, data) VALUES ('k7m2q9x4a', 1, 5, 'person', 'hi', ?1)",
            [r#"{"files":[{"id":"f1"}],"queued":"answered"}"#],
        )
    })
    .unwrap();
    let mut l = p.line("k7m2q9x4a", 1).unwrap().unwrap();
    assert_eq!(l.data.queued, None);
    assert!(l.data.unread());
    l.data.queued = Some(Queued::Waiting);
    p.set_line_data("k7m2q9x4a", 1, &l.data).unwrap();
    let back: String = p
        .with(|db| {
            db.query_row(
                "SELECT data FROM lines WHERE cid = 'k7m2q9x4a' AND seq = 1",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    assert_eq!(back, r#"{"queued":"waiting","files":[{"id":"f1"}]}"#);
    assert_eq!(
        p.line("k7m2q9x4a", 1).unwrap().unwrap().data.queued,
        None,
        "the line still does not read, so its fields read as absent"
    );
    for unread in [None, Some("{"), Some("[1]"), Some("null")] {
        let (l, _) = stored_again(unread);
        assert_eq!(l.data, LineData::default());
    }
}

/// The page is sent a line's data beside its own fields, as stored, without
/// a choice's action or Obeya's own marks; data kept unread is sent as it
/// was.
#[test]
fn a_line_is_sent_to_the_page_as_it_was_stored() {
    let (l, _) = stored_again(Some(
        r#"{"choices":{"offer":false,"items":[{"id":"c1","label":"Yes","enabled":true,"why":null,"action":{"kind":"reply"}}],"chosen":null},"shaped":["Spec"],"internal":{"millwright":"m-1"},"later":1}"#,
    ));
    assert_eq!(
        serde_json::to_string(&l).unwrap(),
        r#"{"seq":1,"at":5,"who":"helper","text":"hi","choices":{"offer":false,"items":[{"id":"c1","label":"Yes","enabled":true,"why":null}],"chosen":null},"shaped":["Spec"],"later":1}"#
    );
    let (l, _) = stored_again(Some(
        r#"{"choices":{"offer":"no","items":[{"id":"c1","action":{}}]},"internal":1}"#,
    ));
    assert_eq!(
        serde_json::to_string(&l).unwrap(),
        r#"{"seq":1,"at":5,"who":"helper","text":"hi","choices":{"offer":"no","items":[{"id":"c1"}]}}"#
    );
    let (l, _) = stored_again(None);
    assert_eq!(
        serde_json::to_string(&l).unwrap(),
        r#"{"seq":1,"at":5,"who":"helper","text":"hi"}"#
    );
}

/// A chat with a kind its column never holds does not read. A line of a
/// kind this Obeya does not know, with fields it does not know, `blocks`
/// among them, reads, is written back and is sent to the page as it was
/// stored (D31).
#[test]
fn a_chat_of_an_unknown_kind_does_not_read_and_a_line_of_one_does() {
    let dir = TestDir::new();
    let s = Stores::open(dir.path()).unwrap();
    let p = s.person("alice").unwrap();
    p.add_chat(&chat("k7m2q9x4a", "acme")).unwrap();
    let data = r#"{"blocks":[{"type":"chart","series":[1,2]}],"later":{"x":1}}"#;
    p.with(|db| {
        db.execute(
            "INSERT INTO lines (cid, seq, at, who, text, data) VALUES ('k7m2q9x4a', 1, 5, 'card', 'Two builds this week.', ?1)",
            [data],
        )?;
        db.execute_batch(
            "INSERT INTO chats (cid, factory, helper, kind, at) VALUES ('k7m2q9x4b', 'acme', 'P', 'room', 1);",
        )
    })
    .unwrap();
    assert!(p.chat("acme", "k7m2q9x4b").is_err());
    let lines = p.lines("k7m2q9x4a").unwrap();
    assert_eq!(lines.len(), 1);
    let l = &lines[0];
    assert_eq!(l.who, Speaker::Other("card".to_owned()));
    assert!(
        !l.data.unread(),
        "the keys it does not know are kept beside"
    );
    p.set_line_data("k7m2q9x4a", 1, &l.data).unwrap();
    let back: String = p
        .with(|db| {
            db.query_row(
                "SELECT who || ' ' || data FROM lines WHERE cid = 'k7m2q9x4a' AND seq = 1",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    assert_eq!(back, format!("card {data}"));
    assert_eq!(
        serde_json::to_string(&p.line("k7m2q9x4a", 1).unwrap().unwrap()).unwrap(),
        r#"{"seq":1,"at":5,"who":"card","text":"Two builds this week.","blocks":[{"type":"chart","series":[1,2]}],"later":{"x":1}}"#
    );
    // A line of a known kind carries `blocks` the same way.
    let (l, back) = stored_again(Some(r#"{"queued":"waiting","blocks":[{"type":"table"}]}"#));
    assert_eq!(l.data.queued, Some(Queued::Waiting));
    assert_eq!(
        back.as_deref(),
        Some(r#"{"queued":"waiting","blocks":[{"type":"table"}]}"#)
    );
}
