//! A ticket's debug output and its filing (D17): off unless the setting is
//! on, the events in order, the viewer's own chats only, and no secret.

use std::sync::Arc;
use std::time::Duration;

use http_body_util::BodyExt as _;
use hyper::Method;
use obeya::config::Factory;
use obeya::debug;
use obeya::fixture::{self, FixtureIndustry, FixtureModel, World as Sample};
use obeya::web::App;
use obeya_adapters::industry::link::Keeper;
use obeya_adapters::memory::LocalMemory;
use obeya_core::answers::{self, Flow};
use obeya_core::asks::AsCame;
use obeya_port::store::{
    Chat, ChatKind, Given, Line, Record, RecordData, RecordKind, Refused, Sent, Shared, Speaker,
};
use obeya_store::SqliteStore;
use serde_json::{Value, json};

use crate::common::{TestDir, own, site};

/// Industry's `debug.json` (tehas-industry bb988dbf,
/// crates/workshop/tests/samples/obeya/debug.json), its body, inlined: the
/// samples folder is not refreshed on this branch.
fn industry_sample() -> Value {
    json!({
      "api": 1, "issue": 431,
      "events": [
        {"at": "2026-11-20T10:00:00Z", "who": "jules", "kind": "label", "action": "added", "label": "tehas:ready"},
        {"at": "2026-11-20T10:01:00Z", "who": "jules", "kind": "state", "from": "Not ready", "to": "Queued",
         "says": "jules added tehas:ready", "read_from": "person"},
        {"at": "2026-11-20T10:02:00Z", "who": "acme-bot", "kind": "comment", "id": 101,
         "url": "https://github.example/acme/acme-web/issues/431#issuecomment-101",
         "body": "**The question**\n\n- Per account\n- Per address", "by_bot": true},
        {"at": "2026-11-20T10:02:30Z", "who": null, "kind": "factory", "from": "factory_sessions",
         "plan_line": {"id": "plan-431-1", "issue": 431, "kind": "plan", "turn": 1, "outcome": "finished",
                       "startedAt": "2026-11-20T10:02:30Z", "endedAt": "2026-11-20T10:04:00Z"},
         "turn": 1, "started": "2026-11-20T10:02:30Z", "ended": "2026-11-20T10:04:00Z", "input": null},
        {"at": "2026-11-20T10:03:00Z", "who": null, "kind": "state", "from": "Queued", "to": "Question",
         "says": "The factory asked a question", "read_from": "factory"},
        {"at": "2026-11-20T10:06:00Z", "who": "jules", "kind": "press", "press_kind": null, "choice": null,
         "words": "jules answered: Per address",
         "wrote": {"what": "comment", "url": "https://github.example/acme/acme-web/issues/431#issuecomment-103"},
         "refused": null},
        {"at": "2026-11-20T10:07:00Z", "who": null, "kind": "factory", "from": "factory_sessions",
         "plan_line": {"id": "plan-431-2", "issue": 431, "kind": "plan", "turn": 2,
                       "startedAt": "2026-11-20T10:07:00Z", "input": "Per address"},
         "turn": 2, "started": "2026-11-20T10:07:00Z", "ended": null, "input": "Per address"},
        {"at": "2026-11-20T10:10:00Z", "who": "acme-bot", "kind": "label", "action": "removed", "label": "tehas:question"},
        {"at": "2026-11-20T10:20:00Z", "who": "jules", "kind": "comment", "id": 102,
         "url": "https://github.example/acme/acme-web/issues/431#issuecomment-102",
         "body": "Pasted by mistake: GITHUB_TOKEN=[hidden]", "by_bot": false}
      ],
      "capped": false, "unread": []
    })
}

fn ms(at: &str) -> i64 {
    // 2026-11-20T10:MM:SSZ, as the sample's times are.
    let base = 1_795_168_800_000; // 2026-11-20T10:00:00Z
    let m: i64 = at[14..16].parse().unwrap();
    let s: i64 = at[17..19].parse().unwrap();
    base + (m * 60 + s) * 1000
}

/// A record of what a turn gave the helper of #431, its brief `state`.
fn given(at: i64, state: &str) -> Record {
    Record {
        at,
        kind: RecordKind::Given,
        data: Some(RecordData::Given(Given::new(431, None, Some(state)))),
    }
}

/// A line as the store reads it, its data as stored.
fn line(seq: u64, at: &str, who: Speaker, text: &str, data: Value) -> Line {
    Line {
        seq,
        at: ms(at),
        who,
        text: text.to_owned(),
        data: serde_json::from_value(data).unwrap(),
    }
}

#[test]
fn industrys_sample_reads_and_the_report_answers_too() {
    let flow: Flow = answers::read(&industry_sample()).unwrap();
    assert_eq!(
        (flow.issue, flow.events.len(), flow.capped),
        (431, 9, false)
    );
    assert_eq!(flow.events[3].who, None);
    let can = answers::read::<answers::ReportCan>(
        &json!({"can": true, "repo": "tehas-app/tehas-annex-obeya", "private": true}),
    )
    .unwrap();
    assert!(can.can && can.private);
    let filed = answers::read::<answers::Reported>(
        &json!({"url": "https://github.com/tehas-app/tehas-annex-obeya/issues/40",
        "number": 40, "repo": "tehas-app/tehas-annex-obeya", "private": true}),
    )
    .unwrap();
    assert_eq!(filed.number, 40);
}

#[test]
fn the_events_are_merged_oldest_first_with_their_time_and_who() {
    assert_eq!(
        obeya_core::bridge::rfc3339(ms("2026-11-20T10:00:00Z")),
        "2026-11-20T10:00:00Z"
    );
    let flow: Flow = answers::read(&industry_sample()).unwrap();
    let ghp = format!("ghp_{}", "c".repeat(36));
    let lines = vec![
        line(
            1,
            "2026-11-20T10:04:30Z",
            Speaker::Person,
            &format!("Is it answered? My token is {ghp}"),
            json!({"files": [{"id": "f1", "name": "shot.png", "kind": "image", "size": 1234, "data": "AAAA"}]}),
        ),
        line(
            2,
            "2026-11-20T10:05:30Z",
            Speaker::Helper,
            "Answer it here.",
            json!({"choices": {"offer": false, "chosen": "c2", "items": [
                 {"id": "c1", "label": "Per account", "enabled": true, "why": null, "action": {"kind": "reply"}},
                 {"id": "c2", "label": "Per address", "enabled": true, "why": null, "action": {"kind": "reply"}}]}}),
        ),
        line(
            3,
            "2026-11-20T10:06:00Z",
            Speaker::Note,
            "@jules answered Per address on #431",
            json!({"pressed": {"n": 431, "kind": "answer", "choice": "Per address", "at": 1}}),
        ),
    ];
    let records = vec![
        given(ms("2026-11-20T10:04:31Z"), r#"{"says": "Waits on you"}"#),
        Record {
            at: ms("2026-11-20T10:06:00Z"),
            kind: RecordKind::Sent,
            data: Some(RecordData::Sent(Sent {
                n: 431,
                press: AsCame::of(json!({"kind": "answer", "choice": "Per address"})),
                answer: "accepted".to_owned(),
                refused: None,
            })),
        },
    ];
    let chats = [debug::Chat {
        name: "Mustikka#s6jm98q59".into(),
        helper: "Mustikka",
        lines: &lines,
        records: &records,
    }];
    let own = debug::own_events("jules", &chats);
    let out = debug::output("acme-web", 431, &flow, own, ms("2026-11-20T10:30:00Z"));
    let ats: Vec<&str> = out.events.iter().map(|e| e.at().unwrap()).collect();
    let mut sorted = ats.clone();
    sorted.sort();
    assert_eq!(ats, sorted, "oldest first");
    // The person's message comes between the factory's first turn and the
    // press, as the clock had it.
    let at = |kind: &str| {
        out.events
            .iter()
            .position(|e| e.kind() == Some(kind))
            .unwrap()
    };
    assert!(
        at("factory") < at("message") && at("message") < at("given") && at("given") < at("press")
    );
    // Industry's press, then Obeya's note and its record, all in one second.
    assert!(at("press") < at("note") && at("note") < at("sent"));
    let body: Vec<&str> = out.text.lines().collect();
    assert_eq!(body[0], "Debug output of acme-web #431");
    assert!(
        out.text
            .contains("Read at 2026-11-20T10:30:00Z. Times are UTC.")
    );
    assert!(out.text.contains(
        "Your chat log is Obeya's record of your own chats about #431, from 2026-11-20T10:04:30Z."
    ));
    for l in out
        .text
        .lines()
        .skip(1)
        .filter(|l| !l.starts_with("    ") && !l.is_empty())
    {
        let timed = l.len() > 21 && l.as_bytes()[19] == b'Z' && l.as_bytes()[20] == b' ';
        assert!(
            timed
                || l.starts_with("Read at")
                || l.starts_with("The ticket's")
                || l.starts_with("Your chat"),
            "{l}"
        );
    }
    assert!(
        out.text
            .contains("2026-11-20T10:00:00Z jules label added tehas:ready")
    );
    assert!(
        out.text.contains(
            "2026-11-20T10:04:30Z jules message in Mustikka#s6jm98q59\n    Is it answered?"
        )
    );
    assert!(out.text.contains("2026-11-20T10:05:30Z Mustikka reply in Mustikka#s6jm98q59\n    Answer it here.\n    offered: Per account / Per address\n    chosen: Per address"));
    assert!(out.text.contains(
        "given to the helper in Mustikka#s6jm98q59, about #431\n    {\"says\":\"Waits on you\"}"
    ));
    assert!(
        out.text
            .contains("2026-11-20T10:02:30Z factory factory turn 1")
    );
    // A file by its name and size, never its body; and no secret anywhere.
    assert!(out.text.contains("file shot.png (1234 bytes)"));
    for form in [&out.text, &out.flow, &out.markdown, &out.jsonl] {
        assert!(!form.contains(&ghp), "{form}");
        assert!(!form.contains("AAAA"), "{form}");
    }
    assert!(out.text.contains("My token is [hidden]"));
    // Without the chat log: the flow only, and it says so.
    assert!(out.flow.contains("Your chat log is left out."));
    assert!(!out.flow.contains("Mustikka") && !out.flow.contains("Is it answered"));
    assert!(out.flow.contains("jules answered: Per address"));
    // JSON Lines: one event a line, each marked with where it came from.
    let jl: Vec<Value> = out
        .jsonl
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(jl.len(), out.events.len());
    assert!(
        jl.iter()
            .all(|e| e["source"] == "industry" || e["source"] == "obeya")
    );
    assert!(
        out.markdown
            .starts_with("# Debug output of acme-web #431\n\n")
    );
    assert!(
        out.markdown
            .contains("\n```text\n2026-11-20T10:00:00Z jules label added")
    );
}

#[test]
fn a_field_named_as_a_secret_is_hidden_whatever_its_value_looks_like() {
    let mut v = industry_sample();
    v["events"][0]["token"] = json!("abc123def");
    v["events"][0]["meta"] = json!({"apiKey": 4242, "plain": "kept"});
    let flow: Flow = answers::read(&v).unwrap();
    let records = vec![given(
        ms("2026-11-20T10:04:31Z"),
        r#"{"says": "Waits on you", "password": "hunter2xyz"}"#,
    )];
    let chats = [debug::Chat {
        name: "Mustikka#s6jm98q59".into(),
        helper: "Mustikka",
        lines: &[],
        records: &records,
    }];
    let own = debug::own_events("jules", &chats);
    let out = debug::output("acme-web", 431, &flow, own, ms("2026-11-20T10:30:00Z"));
    for form in [&out.text, &out.flow, &out.markdown, &out.jsonl] {
        for secret in ["abc123def", "4242", "hunter2xyz"] {
            assert!(!form.contains(secret), "{secret} in {form}");
        }
    }
    assert!(out.jsonl.contains("\"token\":\"[hidden]\""));
    assert!(out.jsonl.contains("\"plain\":\"kept\""));
}

/// Made-up secrets put into texts, each of a shape the masking knows, and
/// what the output must say in place of each text.
#[derive(Default)]
struct Planted(Vec<(String, String)>);

impl Planted {
    /// A text for the field `tag` with a secret in it, each shape in turn.
    fn text(&mut self, tag: &str) -> String {
        let secret = format!("ghp_{tag}_0123456789abcdef");
        let (before, after) = match self.0.len() % 5 {
            0 => ("", ""),
            1 => ("GITHUB_TOKEN=", ""),
            2 => ("Bearer ", ""),
            3 => ("https://bot:", "@t.example/431"),
            _ => ("--password ", ""),
        };
        // Only the bare shape is a known token: the others are hidden for
        // where they stand.
        let secret = match before {
            "" => secret,
            _ => secret.replacen("ghp_", "made-up-", 1),
        };
        let text = format!("({tag}) {before}{secret}{after}");
        let shown = format!("({tag}) {before}[hidden]{after}");
        self.0.push((secret, shown));
        text
    }

    /// Asserts that `form` holds none of the secrets, and says every text
    /// with its secret hidden.
    #[track_caller]
    fn hidden_in(&self, name: &str, form: &str) {
        for (secret, shown) in &self.0 {
            assert!(!form.contains(secret), "{secret} in {name}:\n{form}");
            assert!(form.contains(shown), "no {shown} in {name}:\n{form}");
        }
    }
}

/// The line is made of the masked event alone (D17): a secret in any text
/// it says, however deep, is hidden in all four forms.
#[test]
fn a_secret_in_any_text_a_line_says_is_hidden_in_every_form() {
    let mut p = Planted::default();
    let mut events = json!([
        {"kind": "label", "action": p.text("label-action"), "label": p.text("label-label")},
        {"kind": "state", "from": p.text("state-from"), "to": p.text("state-to"),
         "read_from": p.text("state-read-from"), "says": p.text("state-says")},
        {"kind": "state_now", "state": p.text("state-now-state")},
        {"kind": "comment", "id": p.text("comment-id"), "by_bot": true,
         "url": p.text("comment-url"), "body": format!("Pasted:\n{}", p.text("comment-body"))},
        {"kind": "press", "press_kind": p.text("press-kind"), "choice": p.text("press-choice"),
         "words": p.text("press-words"),
         "wrote": {"what": p.text("wrote-what"), "url": p.text("wrote-url")},
         "refused": p.text("press-refused")},
        // A part that should be a text and holds one deeper.
        {"kind": "press", "press_kind": [p.text("odd-kind")], "choice": {"k": p.text("odd-choice")},
         "words": [[p.text("odd-words")]], "wrote": {"what": [p.text("odd-what")],
         "url": {"k": p.text("odd-url")}}, "refused": {"k": [p.text("odd-refused")]}},
        {"kind": "factory", "turn": p.text("factory-turn"), "from": p.text("factory-from"),
         "started": p.text("factory-started"), "ended": p.text("factory-ended"),
         "input": p.text("factory-input"),
         "plan_line": {"outcome": p.text("plan-outcome"), "deep": [{"k": p.text("plan-deep")}],
                       "apiKey": "made-up-by-its-name"}},
        {"kind": p.text("odd"), "chat": p.text("odd-chat"), "note": p.text("odd-note")},
    ]);
    // Hidden whole for its name, its value being of no known shape.
    p.0.push((
        "made-up-by-its-name".to_owned(),
        r#""apiKey":"[hidden]""#.to_owned(),
    ));
    for (i, e) in events.as_array_mut().unwrap().iter_mut().enumerate() {
        e["at"] = json!(format!(
            "2026-11-20T10:00:0{i}Z {}",
            p.text(&format!("at-{i}"))
        ));
        e["who"] = json!(p.text(&format!("who-{i}")));
    }
    let flow: Flow = answers::read(&json!({
        "api": 1, "issue": 431, "events": events, "capped": false, "unread": []
    }))
    .unwrap();

    // Obeya's own events, which the flow alone leaves out.
    let mut mine = Planted::default();
    let at = "2026-11-20T10:05:00Z";
    let lines = vec![
        line(
            1,
            at,
            Speaker::Person,
            &mine.text("message-text"),
            json!({"files": [{"id": "f1", "name": mine.text("file-name"), "kind": "image", "size": 1}]}),
        ),
        line(
            2,
            at,
            Speaker::Helper,
            &mine.text("reply-text"),
            json!({"choices": {"offer": false, "chosen": "c1", "items": [
                 {"id": "c1", "label": mine.text("reply-label"), "enabled": true, "why": null,
                  "action": {"kind": "reply"}}]}}),
        ),
        line(
            3,
            at,
            Speaker::Status,
            &mine.text("status-text"),
            json!({"status": {"n": 431, "from": null, "to": null, "by": mine.text("status-by"),
                   "fromName": "Queued", "toName": "Running", "says": mine.text("status-says")}}),
        ),
    ];
    let records = vec![
        given(
            ms(at),
            &json!({"says": mine.text("given-says")}).to_string(),
        ),
        Record {
            at: ms(at),
            kind: RecordKind::Sent,
            data: Some(RecordData::Sent(Sent {
                n: 431,
                press: AsCame::of(json!({"choice": mine.text("sent-choice")})),
                answer: mine.text("sent-answer"),
                refused: Some(Refused::of_sentence(&mine.text("sent-refused"))),
            })),
        },
    ];
    let (name, helper) = (mine.text("chat-name"), mine.text("helper"));
    let chats = [debug::Chat {
        name,
        helper: &helper,
        lines: &lines,
        records: &records,
    }];
    let own = debug::own_events(&mine.text("login"), &chats);

    // What goes in holds every secret, so none is hidden by not being there.
    let (theirs_in, mine_in) = (format!("{flow:?}"), format!("{own:?}"));
    for (secret, _) in &p.0 {
        assert!(theirs_in.contains(secret), "{secret} is not in the flow");
    }
    for (secret, _) in &mine.0 {
        assert!(mine_in.contains(secret), "{secret} is not in the record");
    }

    let out = debug::output("acme-web", 431, &flow, own, 0);
    for (name, form) in [
        ("the text", &out.text),
        ("the flow", &out.flow),
        ("the Markdown", &out.markdown),
        ("the JSON Lines", &out.jsonl),
    ] {
        p.hidden_in(name, form);
        if name != "the flow" {
            mine.hidden_in(name, form);
        }
    }
    for (secret, _) in &mine.0 {
        assert!(!out.flow.contains(secret), "{secret} in the flow");
    }
}

#[test]
fn a_record_that_cannot_be_read_says_so() {
    let flow: Flow = answers::read(&industry_sample()).unwrap();
    // The store keeps a row that does not parse as unread.
    let records = vec![Record {
        at: ms("2026-11-20T10:04:31Z"),
        kind: RecordKind::Given,
        data: None,
    }];
    let chats = [debug::Chat {
        name: "Mustikka#s6jm98q59".into(),
        helper: "Mustikka",
        lines: &[],
        records: &records,
    }];
    let own = debug::own_events("jules", &chats);
    let out = debug::output("acme-web", 431, &flow, own, ms("2026-11-20T10:30:00Z"));
    assert!(out.text.contains(
        "given to the helper in Mustikka#s6jm98q59, about #none\n    null\n    This record could not be read."
    ), "{}", out.text);
}

#[test]
fn a_short_record_says_where_it_begins_and_what_was_not_read() {
    let mut v = industry_sample();
    v["events"] = json!([]);
    v["capped"] = json!(true);
    v["unread"] = json!(["edits", "factory_status"]);
    let flow: Flow = answers::read(&v).unwrap();
    let out = debug::output("acme-web", 431, &flow, Vec::new(), 0);
    assert!(out.text.contains("It holds no event."));
    assert!(
        out.text
            .contains("The oldest events of the flow are left out")
    );
    assert!(out.text.contains("Not read: edits, factory_status."));
    assert!(
        out.text
            .contains("Obeya keeps no chat of yours about #431.")
    );
}

struct Fx {
    app: Arc<App>,
    /// The store itself, which these tests ask directly for what the
    /// debug output read (a contract of the adapter, not of the world).
    stores: Arc<SqliteStore>,
    world: Arc<Sample>,
    _dir: TestDir,
}

impl Fx {
    fn new() -> Fx {
        let dir = TestDir::new();
        let stores = Arc::new(SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap());
        let world = Arc::new(Sample::new());
        let mut s = site();
        s.factories = [(fixture::FACTORY.to_owned(), Factory { dashboard: None })]
            .into_iter()
            .collect();
        let app = Arc::new(
            App::new(
                s,
                Arc::new(FixtureIndustry(Arc::clone(&world))),
                |i| Arc::new(Keeper::new(i)),
                Arc::new(FixtureModel(Arc::clone(&world))),
                Arc::new(LocalMemory::new(stores.clone())),
                stores.clone(),
                None,
            )
            .with_fixture(Arc::clone(&world), Duration::from_millis(10)),
        );
        fixture::seed(&world, &*app.stores, &*app.memory, false, app.now()).unwrap();
        Fx {
            app,
            stores,
            world,
            _dir: dir,
        }
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (u16, Value) {
        let req = hyper::Request::builder()
            .method(method)
            .uri(path)
            .header("host", "127.0.0.1:8766")
            .header("origin", "http://127.0.0.1:8766")
            .body(http_body_util::Full::new(bytes::Bytes::from(
                body.map(|b| b.to_string()).unwrap_or_default(),
            )))
            .unwrap();
        let r = Arc::clone(&self.app).handle(req).await;
        let status = r.status().as_u16();
        let b = r.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    /// Opens #431's chat and says `text` in it, then waits for the turn.
    async fn talk(&self, text: &str) -> String {
        let (_, c) = self.call(Method::GET, &format!("{F}/t/431"), None).await;
        self.app.settled().await;
        let cid = c["chat"]["cid"].as_str().unwrap().to_owned();
        let (_, got) = self
            .call(Method::GET, &format!("{F}/chats/{cid}"), None)
            .await;
        self.call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": text, "files": [], "version": got["chat"]["version"]})),
        )
        .await;
        self.app.settled().await;
        cid
    }
}

const F: &str = "/api/f/acme-web";

#[tokio::test]
async fn with_the_setting_off_nothing_shows_and_nothing_more_is_kept() {
    let fx = Fx::new();
    let (_, s) = fx.call(Method::GET, &format!("{F}/state"), None).await;
    assert_eq!(s["experimental"], json!(false));
    assert_eq!(
        fx.call(Method::GET, &format!("{F}/t/431/debug"), None)
            .await
            .0,
        404
    );
    let ask = json!({"title": "T", "expected": "E", "body": "B"});
    assert_eq!(
        fx.call(Method::POST, &format!("{F}/t/431/report"), Some(ask))
            .await
            .0,
        404
    );
    let cid = fx.talk("How is it going?").await;
    let p = fx.stores.person(&own("alice")).unwrap();
    assert_eq!(p.records(&cid).unwrap(), Vec::new());
    assert!(fx.world.filed().is_empty());
}

#[tokio::test]
async fn the_output_holds_the_viewers_own_chat_and_never_anothers_or_a_secret() {
    let fx = Fx::new();
    fx.world.set_debug(true, true);
    let (_, s) = fx.call(Method::GET, &format!("{F}/state"), None).await;
    assert_eq!(s["experimental"], json!(true));
    let ghp = format!("ghp_{}", "d".repeat(36));
    let cid = fx
        .talk(&format!("How is it going? GITHUB_TOKEN={ghp}"))
        .await;
    let p = fx.stores.person(&own("alice")).unwrap();
    let kept = p.records(&cid).unwrap();
    assert!(
        kept.iter()
            .any(|r| matches!(&r.data, Some(RecordData::Given(g)) if g.n == 431)),
        "{kept:?}"
    );
    let (status, out) = fx
        .call(Method::GET, &format!("{F}/t/431/debug"), None)
        .await;
    assert_eq!(status, 200, "{out}");
    let text = out["text"].as_str().unwrap();
    assert!(
        text.starts_with("Debug output of acme-web #431\n"),
        "{text}"
    );
    assert!(text.contains("alice message in "), "{text}");
    assert!(
        text.contains("How is it going? GITHUB_TOKEN=[hidden]"),
        "{text}"
    );
    assert!(text.contains("given to the helper in "), "{text}");
    assert!(text.contains(" reply in "), "{text}");
    assert!(text.contains("tehas comment "), "{text}");
    assert_eq!(out["capped"], json!(false));
    let mut flow = String::new();
    for form in ["text", "flow", "markdown", "jsonl"] {
        // One form an answer, asked by its name.
        let (status, one) = fx
            .call(Method::GET, &format!("{F}/t/431/debug?form={form}"), None)
            .await;
        assert_eq!((status, &one["report"]), (200, &out["report"]), "{one}");
        let f = one[form].as_str().unwrap();
        if form == "flow" {
            flow = f.to_owned();
        }
        assert!(!f.contains(&ghp), "{form}");
        // Rule 3: another person's chat about the same ticket is never read.
        assert!(
            !f.contains(fixture::OTHER_SAID) && !f.contains(fixture::OTHER_CHAT),
            "{form}"
        );
    }
    assert!(!flow.is_empty() && !flow.contains("How is it going"));
    assert_eq!(
        out["report"],
        json!({"can": true, "repo": "tehas-app/tehas-annex-obeya", "private": true})
    );
    // Removing the chat removes its records with it.
    assert!(
        fx.app
            .stores
            .remove_chat(&own("alice"), fixture::FACTORY, &cid)
            .unwrap()
            .done
    );
    assert_eq!(p.records(&cid).unwrap(), Vec::new());
}

#[tokio::test]
async fn a_press_is_kept_with_its_answer_or_its_refusal() {
    let fx = Fx::new();
    fx.world.set_debug(true, true);
    let cid = fx.talk("How is it going?").await;
    // #431 is stopped: Try again goes, Approve does not fit.
    let (s1, _) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
        )
        .await;
    let (s2, _) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "start"})),
        )
        .await;
    assert_eq!((s1, s2), (200, 409));
    let p = fx.stores.person(&own("alice")).unwrap();
    let sent: Vec<Sent> = p
        .records(&cid)
        .unwrap()
        .into_iter()
        .filter_map(|r| match r.data {
            Some(RecordData::Sent(s)) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0].answer, "accepted");
    assert_eq!(sent[0].refused, None);
    assert_eq!(sent[1].answer, "refused (409)");
    assert!(
        sent[1]
            .refused
            .as_ref()
            .is_some_and(|r| r.sentence().is_some_and(|s| !s.is_empty()))
    );
    let (_, out) = fx
        .call(Method::GET, &format!("{F}/t/431/debug"), None)
        .await;
    let text = out["text"].as_str().unwrap();
    assert!(
        text.contains("alice press sent in ") && text.contains("answer: refused (409)"),
        "{text}"
    );
    assert!(
        text.contains("alice press\n    alice pressed retry"),
        "{text}"
    );
}

#[tokio::test]
async fn filing_shows_only_to_who_may_and_sends_the_output_masked() {
    let fx = Fx::new();
    fx.world.set_debug(true, false);
    let (_, out) = fx
        .call(Method::GET, &format!("{F}/t/431/debug"), None)
        .await;
    assert_eq!(out["report"], json!({"can": false}));
    let ghp = format!("ghp_{}", "e".repeat(36));
    let ask = json!({"title": "Debug output of acme-web #431", "expected": "It goes on",
                     "instead": "", "body": format!("line\nTOKEN={ghp}")});
    let (status, said) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/report"),
            Some(ask.clone()),
        )
        .await;
    assert_eq!(
        (status, said["error"].as_str()),
        (
            403,
            Some("Your account cannot open issues in tehas-app/tehas-annex-obeya.")
        )
    );
    fx.world.set_debug(true, true);
    for bad in [
        json!({"title": "", "expected": "E", "body": "B"}),
        json!({"title": "T", "expected": " ", "body": "B"}),
        json!({"title": "T", "expected": "E"}),
        json!({"title": "a\nb", "expected": "E", "body": "B"}),
    ] {
        assert_eq!(
            fx.call(Method::POST, &format!("{F}/t/431/report"), Some(bad))
                .await
                .0,
            400
        );
    }
    let (status, filed) = fx
        .call(Method::POST, &format!("{F}/t/431/report"), Some(ask))
        .await;
    assert_eq!(status, 200, "{filed}");
    assert_eq!(
        (filed["number"].as_u64(), filed["private"].as_bool()),
        (Some(901), Some(true))
    );
    let sent = fx.world.filed();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].body, "line\nTOKEN=[hidden]");
    assert_eq!(sent[0].expected, "It goes on");
}

/// The report's route takes a body past the common cap, so an output that
/// is too long is answered by its own sentence, not as a body too large.
#[tokio::test]
async fn the_report_route_reads_a_body_past_the_common_cap() {
    let fx = Fx::new();
    fx.world.set_debug(true, true);
    let ask = json!({"title": "T", "expected": "E", "instead": "",
                     "body": "x".repeat(3 << 20)});
    let (status, said) = fx
        .call(Method::POST, &format!("{F}/t/431/report"), Some(ask))
        .await;
    assert_eq!(
        (status, said["error"].as_str()),
        (400, Some("The debug output is longer than 960 KiB.")),
        "{said}"
    );
}

#[test]
fn clearing_ones_history_clears_the_records() {
    let dir = TestDir::new();
    let stores = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = stores.person(&own("alice")).unwrap();
    let c = Chat {
        cid: "s6jm98q59".into(),
        factory: "acme".into(),
        helper: "Mustikka".into(),
        title: None,
        kind: ChatKind::Ticket,
        ticket: Some(431),
        draft: None,
        kept: false,
        filed: None,
        pinned_at: None,
        unread: None,
        at: 1,
        version: 1,
    };
    p.add_chat(&c).unwrap();
    p.record(
        "s6jm98q59",
        5,
        &RecordData::Given(Given::new(431, None, Some("{}"))),
    )
    .unwrap();
    assert_eq!(p.records("s6jm98q59").unwrap().len(), 1);
    stores.clear(&own("alice"), None).unwrap();
    assert_eq!(p.records("s6jm98q59").unwrap(), Vec::new());
}
