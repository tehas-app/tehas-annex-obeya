//! The model port's types held on the gateway samples: every request
//! and tool set recorded on v0.6.3, with the one tool-set change the
//! `MANIFEST` names, read back as the port's messages and tools, is
//! written again byte for byte. And the adapter's own
//! contract, asked through the port: the route, the key, the busy
//! statuses, and the edges of reading an answer, written from the wire
//! table in `docs/architecture.md`.
//!
//! The gateway's answers are industry's, recorded by the gateway's own
//! test and copied into `tests/gateway-answers/` with a `MANIFEST` that
//! names industry's commit (`refresh.sh` there copies them again). Each
//! is a fake model server's answer as the real gateway sent it on, or the
//! gateway's own 503. Each is read here through `Gateway`, served by the
//! stand-in as recorded. Where a recorded answer holds a case, it is used
//! in place of one written by hand; the edges no recording has (other
//! statuses, odd fields, limits) stay written here.
//!
//! These tests name the port's types, which v0.6.3 does not have, so they
//! live apart from `gateway_samples.rs`: `tests/gateway-samples/record.sh`
//! builds that file on the recorded commit, and this one stays out of it.

use obeya_adapters::gateway::{self, Gateway};
use obeya_port::Secret;
use obeya_port::model::{
    Answer, Args, Failure, Fields, Message, Model, Param, Shown, ToolCall, ToolSpec,
};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use hyper::Method;
use obeya_port::store::Use;
use obeya_store::Store as _;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use crate::common::{ModelPlay, URL, World, site};
use crate::gateway_samples::{Ear, GATEWAY_KEY, MODEL, POOL, call, stand_in, text};

/// `s` for the life of the test, as a tool spec holds its words.
fn kept(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

fn kept_texts(v: &Value) -> &'static [&'static str] {
    let words: Vec<&'static str> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|w| kept(w.as_str().unwrap()))
        .collect();
    Box::leak(words.into_boxed_slice())
}

/// A recorded message read back as the port's.
fn message_of(m: &Value) -> Message {
    let content = || m["content"].as_str().map(str::to_owned);
    match m["role"].as_str().unwrap() {
        "system" => Message::System(content().unwrap()),
        "user" => Message::User(content().unwrap()),
        "assistant" => Message::Assistant {
            text: content(),
            calls: m["tool_calls"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| ToolCall {
                    id: c["id"].as_str().unwrap().to_owned(),
                    name: c["function"]["name"].as_str().unwrap().to_owned(),
                    args: Args::parse(c["function"]["arguments"].as_str().unwrap()),
                })
                .collect(),
        },
        "tool" => Message::Tool {
            call: m["tool_call_id"].as_str().unwrap().to_owned(),
            result: Shown::new(content().unwrap()),
        },
        other => panic!("a recorded role {other}"),
    }
}

/// A recorded tool read back as the port's.
fn spec_of(t: &Value) -> ToolSpec {
    let f = &t["function"];
    ToolSpec {
        name: kept(f["name"].as_str().unwrap()),
        about: kept(f["description"].as_str().unwrap()),
        takes: fields_of(&f["parameters"]),
    }
}

fn fields_of(o: &Value) -> Fields {
    Fields {
        fields: o["properties"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, p)| (kept(name), param_of(p)))
            .collect(),
        required: kept_texts(&o["required"]),
    }
}

fn param_of(p: &Value) -> Param {
    let about = p.get("description").map(|d| kept(d.as_str().unwrap()));
    let size = |key: &str| {
        p.get(key)
            .map(|n| usize::try_from(n.as_u64().unwrap()).unwrap())
    };
    match p["type"].as_str().unwrap() {
        "integer" => Param::Number,
        "string" => Param::Text {
            one_of: p.get("enum").map(kept_texts),
            about,
        },
        "array" if p["items"]["type"] == "string" => Param::Texts {
            min: size("minItems"),
            max: size("maxItems"),
        },
        "array" => {
            let keys: Vec<&String> = p.as_object().unwrap().keys().collect();
            let at = |k: &str| keys.iter().position(|x| *x == k);
            Param::Objects {
                fields: fields_of(&p["items"]),
                max: size("maxItems"),
                about,
                max_first: at("maxItems") < at("items"),
            }
        }
        other => panic!("a recorded type {other}"),
    }
}

/// Every request recorded on v0.6.3, with the one tool-set change the
/// `MANIFEST` names, read back as the port's messages and tools, is
/// written again byte for byte by the adapter's `request`.
#[test]
fn every_recorded_request_is_written_again_from_the_ports_types() {
    let g = Gateway::new(URL, POOL, Secret::new(GATEWAY_KEY), MODEL).unwrap();
    let mut seen = 0;
    for name in [
        "wizard.jsonl",
        "ticket.jsonl",
        "round.jsonl",
        "sent-back.jsonl",
        "intro.jsonl",
        "catch-up.jsonl",
        "shaped.jsonl",
    ] {
        for (i, line) in text(name).lines().enumerate() {
            let v: Value = serde_json::from_str(line).unwrap();
            let messages: Vec<Message> = v["messages"]
                .as_array()
                .unwrap()
                .iter()
                .map(message_of)
                .collect();
            let tools: Vec<ToolSpec> = v["tools"]
                .as_array()
                .into_iter()
                .flatten()
                .map(spec_of)
                .collect();
            let got = String::from_utf8(g.request(&messages, &tools)).unwrap();
            assert!(
                got == line,
                "{name}, request {}\n got: {got}\nwant: {line}",
                i + 1
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 22, "every recorded request");
}

/// Each recorded tool set, read back as the port's tools, is written
/// again byte for byte by the adapter's `request`: the bytes of its
/// `tools`, in a request with no messages, past those of the same request
/// with none on offer.
#[test]
fn every_recorded_tool_set_is_written_again_from_the_ports_types() {
    let g = Gateway::new(URL, POOL, Secret::new(GATEWAY_KEY), MODEL).unwrap();
    let bare = String::from_utf8(g.request(&[], &[])).unwrap();
    let head = format!("{},\"tools\":", bare.strip_suffix('}').unwrap());
    for (i, line) in text("tools.jsonl").lines().enumerate() {
        let v: Value = serde_json::from_str(line).unwrap();
        let tools: Vec<ToolSpec> = v.as_array().unwrap().iter().map(spec_of).collect();
        let body = String::from_utf8(g.request(&[], &tools)).unwrap();
        let got = body
            .strip_prefix(&head)
            .and_then(|rest| rest.strip_suffix('}'))
            .unwrap_or_else(|| panic!("tool set {}: a request {body}", i + 1));
        assert!(got == line, "tool set {}\n got: {got}\nwant: {line}", i + 1);
    }
}

// ------------------------------------------- the gateway's own contract

async fn gateway(ear: &Ear) -> Gateway {
    let base = stand_in(ear.clone()).await;
    Gateway::new(&format!("{base}/"), POOL, Secret::new(GATEWAY_KEY), MODEL).unwrap()
}

/// The adapter on a stand-in that hears what it is sent, as the model
/// port: the privacy checks (`privacy.rs`) read the bytes that leave Obeya
/// from the stand-in, as the tests here do.
pub(crate) async fn on_stand_in(ear: &Ear) -> Arc<dyn Model> {
    Arc::new(gateway(ear).await)
}

#[tokio::test]
async fn the_gateway_is_called_as_the_contract_says() {
    let ear = Ear::default();
    let g = gateway(&ear).await;
    ear.answer(recorded("gateway.stop.json"));
    let messages = [Message::User("Hello".to_owned())];
    let a = g.ask(&messages, &[]).await.unwrap();
    assert_eq!(a.text.as_deref(), Some("Ticket 431 waits for an answer."));
    assert_eq!(a.tokens, 128);
    let keep = ToolSpec {
        name: "keep_for_later",
        about: "Keep it.",
        takes: Fields::default(),
    };
    let tool = json!({"type": "function", "function": {"name": "keep_for_later", "description": "Keep it.",
                      "parameters": {"type": "object", "properties": {}, "required": [], "additionalProperties": false}}});
    ear.answer(recorded("gateway.stop.json"));
    g.ask(&messages, std::slice::from_ref(&keep)).await.unwrap();
    let heard = ear.heard();
    assert_eq!(heard.len(), 2);
    for h in &heard {
        assert_eq!(h.method, "POST");
        assert_eq!(h.path, "/main/v1/chat/completions");
        assert_eq!(h.auth.as_deref(), Some(&*format!("Bearer {GATEWAY_KEY}")));
        assert_eq!(h.kind.as_deref(), Some("application/json"));
    }
    // No tools on offer leaves the field out.
    assert_eq!(
        String::from_utf8(heard[0].body.clone()).unwrap(),
        r#"{"model":"a-model-for-the-samples","stream":false,"max_tokens":3000,"temperature":0.2,"messages":[{"role":"user","content":"Hello"}]}"#
    );
    assert_eq!(
        String::from_utf8(heard[1].body.clone()).unwrap(),
        format!(
            r#"{{"model":"a-model-for-the-samples","stream":false,"max_tokens":3000,"temperature":0.2,"messages":[{{"role":"user","content":"Hello"}}],"tools":[{tool}]}}"#
        )
    );
}

#[tokio::test]
async fn busy_is_429_and_503_and_any_other_failure_is_other() {
    let ear = Ear::default();
    let g = gateway(&ear).await;
    let messages = [Message::User("Hello".to_owned())];
    // The busy answers as the gateway gives them: a model server's 429 and
    // 503 passed on, and its own 503.
    for name in [
        "gateway.429.json",
        "gateway.503.relayed.json",
        "gateway.503.json",
    ] {
        let (status, body) = recorded(name);
        let words: Value = serde_json::from_str(&body).unwrap();
        let words = words["error"]["message"].as_str().unwrap().to_owned();
        ear.answer((status, body));
        let before = ear.heard().len();
        let got = g.ask(&messages, &[]).await;
        assert_eq!(got, Err(Failure::Busy), "{name}");
        // Asked once: the adapter does not retry (R6).
        assert_eq!(ear.heard().len(), before + 1, "{name}");
        // The server's words go nowhere.
        assert!(!format!("{got:?}").contains(&words), "{name}");
    }
    // Statuses no recording has.
    for (status, want) in [
        (500, Failure::Other),
        (404, Failure::Other),
        (401, Failure::Other),
    ] {
        // The server's words, the key among them, go nowhere.
        ear.answer((status, json!({"error": GATEWAY_KEY}).to_string()));
        let before = ear.heard().len();
        let got = g.ask(&messages, &[]).await;
        assert_eq!(got, Err(want), "{status}");
        // Asked once: the adapter does not retry (R6).
        assert_eq!(ear.heard().len(), before + 1, "{status}");
        assert!(!format!("{got:?}").contains(GATEWAY_KEY));
    }
    // A gateway that cannot be reached.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let away = Gateway::new(
        &format!("http://{addr}"),
        POOL,
        Secret::new(GATEWAY_KEY),
        MODEL,
    )
    .unwrap();
    assert_eq!(away.ask(&messages, &[]).await, Err(Failure::Other));
}

/// No answer within two minutes is `Other`, asked once.
#[tokio::test(start_paused = true)]
async fn a_gateway_that_never_answers_fails_in_two_minutes() {
    let limit = Duration::from_secs(120);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut conn, _)) = listener.accept().await {
            count.fetch_add(1, Ordering::SeqCst);
            // Reads the ask and holds the connection, never answering.
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                while matches!(conn.read(&mut buf).await, Ok(n) if n > 0) {}
            });
        }
    });
    let g = Gateway::new(
        &format!("http://{addr}"),
        POOL,
        Secret::new(GATEWAY_KEY),
        MODEL,
    )
    .unwrap();
    let from = tokio::time::Instant::now();
    let got = tokio::time::timeout(
        limit + Duration::from_secs(1),
        g.ask(&[Message::User("Hello".to_owned())], &[]),
    )
    .await;
    assert_eq!(got, Ok(Err(Failure::Other)));
    assert!(from.elapsed() >= limit, "{:?}", from.elapsed());
    // Asked once: the adapter does not retry (R6).
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

/// The `max_tokens` of the request `g` sends for `messages`.
fn max_tokens_of(g: &Gateway, messages: &[Message]) -> u64 {
    let sent: Value = serde_json::from_slice(&g.request(messages, &[])).unwrap();
    sent["max_tokens"].as_u64().unwrap()
}

/// A 200 whose body cannot be read whole is unreadable, never an empty
/// answer, and with no usage to read is charged the request's max_tokens:
/// over a mebibyte, or cut short.
#[tokio::test]
async fn an_answer_too_long_or_cut_short_is_unreadable() {
    let messages = [Message::User("Hello".to_owned())];
    let ear = Ear::default();
    let g = gateway(&ear).await;
    let unreadable = Err(Failure::Unreadable {
        tokens: max_tokens_of(&g, &messages),
    });
    let (_, small) = recorded("gateway.stop.json");
    let said = "\"Ticket 431 waits for an answer.\"";
    assert!(small.contains(said));
    let big = small.replace(said, &format!("\"{}\"", "x".repeat(1 << 20)));
    ear.answer((200, big));
    assert_eq!(g.ask(&messages, &[]).await, unreadable);
    assert_eq!(ear.heard().len(), 1);

    // A server that promises more than it sends, then closes.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut conn, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 4096];
        let _ = conn.read(&mut buf).await;
        let head =
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 1000\r\n\r\n";
        conn.write_all(head.as_bytes()).await.unwrap();
        conn.write_all(br#"{"choices": [{"mess"#).await.unwrap();
        conn.shutdown().await.unwrap();
    });
    let cut = Gateway::new(
        &format!("http://{addr}"),
        POOL,
        Secret::new(GATEWAY_KEY),
        MODEL,
    )
    .unwrap();
    assert_eq!(cut.ask(&messages, &[]).await, unreadable);
}

/// An unreadable 200 with no usage charges exactly the request's
/// max_tokens against the person's day: the gateway answers that charge,
/// and a turn that meets it counts it, so a day whose limit is that many
/// tokens is then spent.
#[tokio::test]
async fn an_unreadable_answer_with_no_usage_charges_the_requests_max_tokens() {
    let messages = [Message::User("Hello".to_owned())];
    let ear = Ear::default();
    let g = gateway(&ear).await;
    ear.answer((200, "<html>not json</html>".to_owned()));
    let got = g.ask(&messages, &[]).await;
    let heard = ear.heard();
    assert_eq!(heard.len(), 1, "asked once");
    let sent: Value = serde_json::from_slice(&heard[0].body).unwrap();
    let max = sent["max_tokens"].as_u64().unwrap();
    assert_eq!(got, Err(Failure::Unreadable { tokens: max }));

    // Through the app, the day's limit set to exactly that charge.
    let mut config = site();
    config.obeya.limits.tokens_per_person_per_day = max;
    let w = World::with_site(config);
    let c = w.sign_in("alice").await;
    w.model.fails(ModelPlay::Unreadable { tokens: max });
    w.model.says("Never said.");
    let say = |text: &'static str| {
        let (w, c) = (&w, &c);
        async move {
            let r = w
                .call(Method::POST, "/api/f/acme/chats", Some(json!({})), Some(c))
                .await;
            let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
            let v = r.body["chat"]["version"].clone();
            w.call(
                Method::POST,
                &format!("/api/f/acme/chats/{cid}/say"),
                Some(json!({"text": text, "files": [], "version": v})),
                Some(c),
            )
            .await;
            w.app.settled().await;
            w.call(
                Method::GET,
                &format!("/api/f/acme/chats/{cid}"),
                None,
                Some(c),
            )
            .await
            .body["lines"]
                .clone()
        }
    };
    let lines = say("First words").await;
    assert_eq!(lines[1]["text"], obeya::turn::FAILED);
    let p = w.store.person("alice").unwrap();
    assert_eq!(p.uses_since(Use::Tokens, 0), Ok(max));
    let lines = say("Second words").await;
    assert_eq!(
        lines[1]["text"],
        "The helper has done all it can for you today. It is back tomorrow."
    );
    assert_eq!(w.model.asked.lock().unwrap().len(), 1);
}

// ------------------------------------------- industry's recorded answers

const ANSWERS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gateway-answers");

/// Every recorded answer, by name, as industry's gateway test writes them.
const RECORDED: [&str; 8] = [
    "gateway.429.json",
    "gateway.503.json",
    "gateway.503.relayed.json",
    "gateway.length.json",
    "gateway.no-usage.json",
    "gateway.stop.json",
    "gateway.tools.object.json",
    "gateway.tools.string.json",
];

fn answer_text(name: &str) -> String {
    std::fs::read_to_string(Path::new(ANSWERS).join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A recorded answer as the stand-in serves it: its status, and its body
/// as the gateway sent it (the sample keeps the body as JSON, in the
/// order it came).
fn recorded(name: &str) -> (u16, String) {
    let v: Value =
        serde_json::from_str(&answer_text(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let status = u16::try_from(v["status"].as_u64().expect("a status")).unwrap();
    assert!(v["body"].is_object(), "{name}: a body");
    (status, v["body"].to_string())
}

#[test]
fn the_answers_manifest_names_industrys_commit_and_every_answer_whole() {
    let manifest = answer_text("MANIFEST");
    let mut lines = manifest.lines().filter(|l| !l.starts_with('#'));
    let commit = lines
        .next()
        .and_then(|l| l.strip_prefix("industry "))
        .expect("the industry commit");
    assert_eq!(commit.len(), 40, "a whole commit: {commit}");
    let mut named = BTreeSet::new();
    for l in lines {
        let (sum, name) = l.split_once("  ").expect("sum  name");
        let got =
            obeya_core::digest::hex(&obeya_core::digest::sha256(answer_text(name).as_bytes()));
        assert_eq!(got, sum, "{name} was changed after it was copied");
        named.insert(name.to_owned());
    }
    let there: BTreeSet<String> = std::fs::read_dir(ANSWERS)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    assert_eq!(there, named, "every answer is in the manifest, and no more");
    let all: BTreeSet<String> = RECORDED.iter().map(|n| (*n).to_owned()).collect();
    assert_eq!(named, all, "each recorded answer is read below");
}

/// Each answer industry recorded, served as recorded and read through
/// `Gateway` with the port's outcome: words, tool calls with their
/// arguments as text and as an object alike, an answer cut at its
/// `max_tokens`, one with no usage charged `USAGE_MISSING`, and the busy
/// statuses.
#[tokio::test]
async fn each_recorded_answer_reads_through_the_gateway_as_the_port_says() {
    let ear = Ear::default();
    let g = gateway(&ear).await;
    let messages = [Message::User("Hello".to_owned())];
    let said = |text: &str, tokens, cut| {
        Ok(Answer {
            text: Some(text.to_owned()),
            calls: vec![],
            tokens,
            cut,
        })
    };
    let read_ticket = Ok(Answer {
        text: None,
        calls: vec![ToolCall {
            id: "call-1".to_owned(),
            name: "read_ticket".to_owned(),
            args: Args::parse(r#"{"issue":431}"#),
        }],
        tokens: 128,
        cut: false,
    });
    let cases = [
        (
            "gateway.stop.json",
            said("Ticket 431 waits for an answer.", 128, false),
        ),
        ("gateway.tools.string.json", read_ticket.clone()),
        ("gateway.tools.object.json", read_ticket),
        (
            "gateway.length.json",
            said("Ticket 431 waits for", 128, true),
        ),
        (
            "gateway.no-usage.json",
            said(
                "Ticket 431 waits for an answer.",
                gateway::USAGE_MISSING,
                false,
            ),
        ),
        ("gateway.429.json", Err(Failure::Busy)),
        ("gateway.503.relayed.json", Err(Failure::Busy)),
        ("gateway.503.json", Err(Failure::Busy)),
    ];
    let read: BTreeSet<&str> = cases.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        read,
        RECORDED.into_iter().collect(),
        "every recorded answer"
    );
    for (name, want) in cases {
        ear.answer(recorded(name));
        let before = ear.heard().len();
        let got = g.ask(&messages, &[]).await;
        assert_eq!(got, want, "{name}");
        assert_eq!(ear.heard().len(), before + 1, "{name}: asked once");
        if let Ok(a) = &got {
            for c in &a.calls {
                assert_eq!(c.args.number("issue"), Some(431), "{name}");
            }
        }
    }
}

// ------------------------------------------- an answer's edges, read

fn answer_of(message: Value, finish: &str, usage: Value) -> Vec<u8> {
    json!({"choices": [{"message": message, "finish_reason": finish}], "usage": usage})
        .to_string()
        .into_bytes()
}

fn calls_of(calls: Value) -> Vec<ToolCall> {
    gateway::read(
        &answer_of(
            json!({"role": "assistant", "content": null, "tool_calls": calls}),
            "tool_calls",
            json!({"total_tokens": 7}),
        ),
        ASKED,
    )
    .unwrap()
    .calls
}

/// What a test's request asked for at most; any number the adapter could
/// send.
const ASKED: u64 = 1234;

#[test]
fn an_unreadable_answer_is_a_failure_charged_its_usage_or_the_requests_max_tokens() {
    assert_eq!(gateway::USAGE_MISSING, 4000);
    let unreadable = |tokens| Err(Failure::Unreadable { tokens });
    for bytes in [
        &b"not json"[..],
        b"",
        b"{}",
        b"[]",
        br#"{"choices": []}"#,
        br#"{"choices": [{"message": "Hi", "finish_reason": "stop"}]}"#,
        br#"{"choices": [], "usage": {"total_tokens": 0}}"#,
    ] {
        assert_eq!(gateway::read(bytes, ASKED), unreadable(ASKED), "{bytes:?}");
    }
    // A usage that can be read is what it costs.
    assert_eq!(
        gateway::read(br#"{"choices": [], "usage": {"total_tokens": 9}}"#, ASKED),
        unreadable(9)
    );
    // A message with nothing in it is read: an answer that says nothing,
    // with no usage, costs what a missing count costs.
    assert_eq!(
        gateway::read(&answer_of(json!({}), "stop", json!({})), ASKED),
        Ok(Answer {
            text: None,
            calls: vec![],
            tokens: 4000,
            cut: false,
        })
    );
}

#[test]
fn a_count_of_zero_or_none_counts_as_missing() {
    let message = json!({"role": "assistant", "content": "Hi"});
    for usage in [
        json!({"total_tokens": 0}),
        json!({}),
        json!({"total_tokens": "12"}),
        json!({"total_tokens": -3}),
    ] {
        let a = gateway::read(&answer_of(message.clone(), "stop", usage.clone()), ASKED).unwrap();
        assert_eq!(a.tokens, 4000, "{usage}");
        assert_eq!(a.text.as_deref(), Some("Hi"));
    }
    // No usage at all, and a count that reads, are the recorded answers'
    // (`each_recorded_answer_reads_through_the_gateway_as_the_port_says`).
}

#[test]
fn an_answer_that_did_not_finish_is_cut() {
    let words = json!({"role": "assistant", "content": "Half a"});
    let usage = json!({"total_tokens": 7});
    // `stop`, `tool_calls` and `length` are the recorded answers'
    // (`each_recorded_answer_reads_through_the_gateway_as_the_port_says`).
    for (finish, cut) in [("content_filter", true), ("an_unknown_reason", true)] {
        let a = gateway::read(&answer_of(words.clone(), finish, usage.clone()), ASKED).unwrap();
        assert_eq!(a.cut, cut, "{finish}");
    }
    // Nothing said is not cut: there is nothing to keep.
    let nothing = json!({"role": "assistant", "content": null});
    assert!(
        !gateway::read(&answer_of(nothing, "length", usage), ASKED)
            .unwrap()
            .cut
    );
}

#[test]
fn seventeen_calls_keep_sixteen() {
    assert_eq!(gateway::CALLS_KEPT, 16);
    let many: Vec<Value> = (0..17)
        .map(|i| call(&format!("c{i}"), "list_tickets", &json!({})))
        .collect();
    let got = calls_of(json!(many));
    assert_eq!(got.len(), 16);
    assert_eq!(got[15].id, "c15");
}

#[test]
fn an_id_missing_empty_or_too_long_is_the_calls_place() {
    let long = "i".repeat(65);
    let ok = "i".repeat(64);
    let got = calls_of(json!([
        {"type": "function", "function": {"name": "a", "arguments": "{}"}},
        {"id": "", "type": "function", "function": {"name": "b", "arguments": "{}"}},
        {"id": long, "type": "function", "function": {"name": "c", "arguments": "{}"}},
        {"id": 7, "type": "function", "function": {"name": "d", "arguments": "{}"}},
        {"id": ok, "type": "function", "function": {"name": "e", "arguments": "{}"}},
    ]));
    let ids: Vec<&str> = got.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["call-0", "call-1", "call-2", "call-3", ok.as_str()]);
}

#[test]
fn a_name_too_long_or_not_text_is_empty() {
    let long = "n".repeat(65);
    let ok = "n".repeat(64);
    let got = calls_of(json!([
        {"id": "a", "type": "function", "function": {"name": long, "arguments": "{}"}},
        {"id": "b", "type": "function", "function": {"name": 3, "arguments": "{}"}},
        {"id": "c", "type": "function", "function": {"arguments": "{}"}},
        {"id": "d", "type": "function", "function": {"name": ok, "arguments": "{}"}},
    ]));
    let names: Vec<&str> = got.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["", "", "", ok.as_str()]);
}

#[test]
fn arguments_too_long_not_json_or_not_an_object_are_none() {
    let limit = 32 << 10;
    // `n` bytes of JSON: {"w":"…"} is 8 bytes more than its text.
    let text_of = |n: usize| json!({"w": "x".repeat(n - 8)}).to_string();
    let object_of = |n: usize| json!({"w": "x".repeat(n - 8)});
    let got = calls_of(json!([
        {"id": "a", "type": "function", "function": {"name": "f", "arguments": text_of(limit)}},
        {"id": "b", "type": "function", "function": {"name": "f", "arguments": text_of(limit + 1)}},
        {"id": "c", "type": "function", "function": {"name": "f", "arguments": object_of(limit)}},
        {"id": "d", "type": "function", "function": {"name": "f", "arguments": object_of(limit + 1)}},
        {"id": "e", "type": "function", "function": {"name": "f", "arguments": "not json"}},
        {"id": "f", "type": "function", "function": {"name": "f", "arguments": "[1, 2]"}},
        {"id": "g", "type": "function", "function": {"name": "f", "arguments": "\"words\""}},
        {"id": "h", "type": "function", "function": {"name": "f", "arguments": [1, 2]}},
        {"id": "i", "type": "function", "function": {"name": "f", "arguments": 12}},
        {"id": "j", "type": "function", "function": {"name": "f"}},
        {"id": "k", "type": "function", "function": {"name": "f", "arguments": "{\"number\": 1.0}"}},
        {"id": "l", "type": "function", "function": {"name": "f", "arguments": "{\"number\": 1.00}"}},
        {"id": "m", "type": "function", "function": {"name": "f", "arguments": "{\"number\": 1e2}"}},
        {"id": "n", "type": "function", "function": {"name": "f", "arguments": "{\"number\": 1}"}},
    ]));
    let read: Vec<(bool, String)> = got
        .iter()
        .map(|c| (c.args.text("w").is_some(), c.args.to_json()))
        .collect();
    assert!(read[0].0, "at the limit, read");
    assert!(read[2].0, "at the limit, read");
    for i in [1, 3, 4, 5, 6, 7, 8, 9] {
        assert_eq!(read[i].1, "{}", "call {i}");
    }
    // A number is read as a number, not kept as the model wrote it: one
    // with a fraction or an exponent stays a float and is written again
    // the shortest way (1.00 as 1.0, 1e2 as 100.0), never narrowed to a
    // whole number; one without stays whole.
    assert_eq!(read[10].1, r#"{"number":1.0}"#);
    assert_eq!(read[11].1, r#"{"number":1.0}"#);
    assert_eq!(read[12].1, r#"{"number":100.0}"#);
    assert_eq!(read[13].1, r#"{"number":1}"#);
}
