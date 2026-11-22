//! The model port's types held on the gateway samples: every request
//! and tool set recorded from v0.6.3, read back as the port's messages
//! and tools, is written again byte for byte.
//!
//! These tests name the port's types, which v0.6.3 does not have, so they
//! live apart from `gateway_samples.rs`: `tests/gateway-samples/record.sh`
//! builds that file on the recorded commit, and this one stays out of it.

use obeya::Secret;
use obeya::gateway::{self, Gateway};
use obeya::model::{Args, Fields, Message, Param, Shown, ToolCall, ToolSpec};
use serde_json::{Value, json};

use crate::common::URL;
use crate::gateway_samples::{GATEWAY_KEY, MODEL, POOL, text};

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

/// Every request recorded from v0.6.3, read back as the port's messages
/// and tools, is written again byte for byte: by the adapter's `request`,
/// and through the converters the old trait takes.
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
            assert_eq!(
                json!(gateway::v1::messages(&messages)).to_string(),
                v["messages"].to_string(),
                "{name}, request {}",
                i + 1
            );
            if !tools.is_empty() {
                assert_eq!(
                    json!(gateway::v1::tools(&tools)).to_string(),
                    v["tools"].to_string(),
                    "{name}, request {}",
                    i + 1
                );
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 22, "every recorded request");
}

/// Each recorded tool set, read back as the port's tools, is written
/// again byte for byte through the converter.
#[test]
fn every_recorded_tool_set_is_written_again_from_the_ports_types() {
    for (i, line) in text("tools.jsonl").lines().enumerate() {
        let v: Value = serde_json::from_str(line).unwrap();
        let tools: Vec<ToolSpec> = v.as_array().unwrap().iter().map(spec_of).collect();
        let got = json!(gateway::v1::tools(&tools)).to_string();
        assert!(got == line, "tool set {}\n got: {got}\nwant: {line}", i + 1);
    }
}
