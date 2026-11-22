//! Industry's model gateway, as Obeya asks it: one chat completion with
//! tools, not streaming, under the millwright's gateway key (spec section
//! 8). What comes back is data: read for its text, its tool calls and a
//! count, each kept small. A failure carries no words, so a server's text
//! has no way to a person or to the model.
//!
//! The request is also written from Obeya's own types (`crate::model`) by
//! private wire structs, whose field order is the wire's (serde_json keeps
//! it). The turn writes its messages in those types; until the trait
//! takes them, `v1` turns them into the JSON the old trait takes, through
//! the same structs, so both send the same bytes.

use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::header::{self, HeaderValue};
use hyper::{Method, Request};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use serde::Serialize;
use serde::ser::{SerializeMap as _, Serializer};
use serde_json::{Value, json};

use crate::model::{self, Fields, Message, Param, ToolSpec};
use crate::{Fut, Secret};

const TIMEOUT: Duration = Duration::from_secs(120);
const ANSWER_MAX: usize = 1 << 20;
const MAX_TOKENS: u32 = 3000;
const TEMPERATURE: f64 = 0.2;
/// An answer without a usage figure counts this much: a count that cannot
/// be read is never zero.
pub const USAGE_MISSING: u64 = 4000;
/// Of the calls in one answer, how many are looked at.
pub const CALLS_KEPT: usize = 16;
const ARGUMENT_BYTES: usize = 32 << 10;
const NAME_BYTES: usize = 64;
const ID_BYTES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub text: Option<String>,
    pub calls: Vec<Call>,
    pub tokens: u64,
    /// The model did not finish.
    pub cut: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Busy,
    Other,
}

/// A model to ask: the gateway, or a script in tests and the fixture.
pub trait Model: Send + Sync {
    fn ask<'a>(
        &'a self,
        messages: &'a [Value],
        tools: &'a [Value],
    ) -> Fut<'a, Result<Answer, Failure>>;
}

type Https = hyper_rustls::HttpsConnector<HttpConnector>;

pub struct Gateway {
    client: Client<Https, Full<Bytes>>,
    url: String,
    key: Secret,
    model: String,
}

impl Gateway {
    /// The gateway at `url`, pool `pool`, as the caller whose key is `key`.
    pub fn new(url: &str, pool: &str, key: Secret, model: &str) -> Result<Gateway, String> {
        let mut http = HttpConnector::new();
        http.enforce_http(false);
        http.set_connect_timeout(Some(Duration::from_secs(10)));
        let https = hyper_rustls::HttpsConnectorBuilder::new()
            .with_webpki_roots()
            .https_or_http()
            .enable_http1()
            .wrap_connector(http);
        Ok(Gateway {
            client: Client::builder(TokioExecutor::new()).build(https),
            url: format!("{}/{pool}/v1/chat/completions", url.trim_end_matches('/')),
            key,
            model: model.to_owned(),
        })
    }

    /// The request's bytes for `messages` with `tools` on offer: what is
    /// compared in the contract tests is what is sent.
    pub fn request(&self, messages: &[Message], tools: &[ToolSpec]) -> Vec<u8> {
        let body = Body {
            model: &self.model,
            stream: false,
            max_tokens: MAX_TOKENS,
            temperature: TEMPERATURE,
            messages: messages.iter().map(Wire::of).collect(),
            tools: tools.iter().map(WireTool::of).collect(),
        };
        serde_json::to_vec(&body).unwrap_or_default()
    }

    async fn post(&self, body: &Value) -> Result<Bytes, Option<u16>> {
        let mut auth =
            HeaderValue::from_str(&format!("Bearer {}", self.key.text())).map_err(|_| None)?;
        auth.set_sensitive(true);
        let req = Request::builder()
            .method(Method::POST)
            .uri(&self.url)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, auth)
            .body(Full::new(Bytes::from(body.to_string())))
            .map_err(|_| None)?;
        tokio::time::timeout(TIMEOUT, async {
            let res = self.client.request(req).await.map_err(|_| None)?;
            let status = res.status().as_u16();
            if status != 200 {
                return Err(Some(status));
            }
            Ok(Limited::new(res.into_body(), ANSWER_MAX)
                .collect()
                .await
                .map(|b| b.to_bytes())
                .unwrap_or_default())
        })
        .await
        .map_err(|_| None)?
    }
}

impl Model for Gateway {
    fn ask<'a>(
        &'a self,
        messages: &'a [Value],
        tools: &'a [Value],
    ) -> Fut<'a, Result<Answer, Failure>> {
        Box::pin(async move {
            let mut body = json!({
                "model": self.model,
                "stream": false,
                "max_tokens": MAX_TOKENS,
                "temperature": TEMPERATURE,
                "messages": messages,
            });
            if !tools.is_empty() {
                body["tools"] = json!(tools);
            }
            match self.post(&body).await {
                Ok(bytes) => Ok(read(&bytes)),
                Err(Some(429 | 503)) => Err(Failure::Busy),
                Err(_) => Err(Failure::Other),
            }
        })
    }
}

/// An answer as far as it can be read. A 200 that cannot be read is an
/// answer with nothing in it, and it still costs what a missing count costs.
pub fn read(bytes: &[u8]) -> Answer {
    let v: Value = serde_json::from_slice(bytes).unwrap_or(Value::Null);
    let choice = &v["choices"][0];
    let message = &choice["message"];
    let calls: Vec<Call> = message["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .take(CALLS_KEPT)
        .enumerate()
        .map(|(i, c)| call(i, c))
        .collect();
    let text = message["content"].as_str().map(str::to_owned);
    let whole = matches!(
        choice["finish_reason"].as_str(),
        Some("stop" | "tool_calls")
    );
    Answer {
        cut: !whole && (text.is_some() || !calls.is_empty()),
        text,
        calls,
        tokens: v["usage"]["total_tokens"]
            .as_u64()
            .filter(|t| *t > 0)
            .unwrap_or(USAGE_MISSING),
    }
}

fn call(i: usize, c: &Value) -> Call {
    let f = &c["function"];
    let name = f["name"].as_str().filter(|n| n.len() <= NAME_BYTES);
    let id = c["id"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= ID_BYTES);
    let raw = &f["arguments"];
    let parsed = match raw {
        Value::String(s) if s.len() <= ARGUMENT_BYTES => {
            serde_json::from_str(s).unwrap_or(Value::Null)
        }
        Value::Object(_) if raw.to_string().len() <= ARGUMENT_BYTES => raw.clone(),
        _ => Value::Null,
    };
    Call {
        id: id.map_or_else(|| format!("call-{i}"), str::to_owned),
        name: name.unwrap_or_default().to_owned(),
        args: if parsed.is_object() {
            parsed
        } else {
            json!({})
        },
    }
}

// ------------------------------------------------------------ the wire

/// A request, keys in the wire's order.
#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    stream: bool,
    max_tokens: u32,
    temperature: f64,
    messages: Vec<Wire<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<WireTool<'a>>,
}

/// A message, its role first.
#[derive(Serialize)]
#[serde(tag = "role", rename_all = "lowercase")]
enum Wire<'a> {
    System {
        content: &'a str,
    },
    User {
        content: &'a str,
    },
    /// `content` is null when the model gave no words, so it is never
    /// skipped; the calls are left out when there are none.
    Assistant {
        content: Option<&'a str>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        tool_calls: Vec<WireCall<'a>>,
    },
    Tool {
        tool_call_id: &'a str,
        content: &'a str,
    },
}

impl<'a> Wire<'a> {
    fn of(m: &'a Message) -> Wire<'a> {
        match m {
            Message::System(text) => Wire::System { content: text },
            Message::User(text) => Wire::User { content: text },
            Message::Assistant { text, calls } => Wire::Assistant {
                content: text.as_deref(),
                tool_calls: calls.iter().map(WireCall::of).collect(),
            },
            Message::Tool { call, result } => Wire::Tool {
                tool_call_id: call,
                content: result.as_str(),
            },
        }
    }
}

#[derive(Serialize)]
struct WireCall<'a> {
    id: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
    function: WireCalled<'a>,
}

impl<'a> WireCall<'a> {
    fn of(c: &'a model::ToolCall) -> WireCall<'a> {
        WireCall {
            id: &c.id,
            kind: "function",
            function: WireCalled {
                name: &c.name,
                arguments: c.args.to_json(),
            },
        }
    }
}

#[derive(Serialize)]
struct WireCalled<'a> {
    name: &'a str,
    arguments: String,
}

#[derive(Serialize)]
struct WireTool<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    function: WireFunction<'a>,
}

impl<'a> WireTool<'a> {
    fn of(t: &'a ToolSpec) -> WireTool<'a> {
        WireTool {
            kind: "function",
            function: WireFunction {
                name: t.name,
                description: t.about,
                parameters: Object(&t.takes),
            },
        }
    }
}

#[derive(Serialize)]
struct WireFunction<'a> {
    name: &'a str,
    description: &'a str,
    parameters: Object<'a>,
}

/// An object's schema: its type, its fields in order, those required, and
/// no others.
struct Object<'a>(&'a Fields);

impl Serialize for Object<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(None)?;
        m.serialize_entry("type", "object")?;
        m.serialize_entry("properties", &Properties(&self.0.fields))?;
        m.serialize_entry("required", self.0.required)?;
        m.serialize_entry("additionalProperties", &false)?;
        m.end()
    }
}

struct Properties<'a>(&'a [(&'static str, Param)]);

impl Serialize for Properties<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(self.0.len()))?;
        for (name, param) in self.0 {
            m.serialize_entry(name, &Schema(param))?;
        }
        m.end()
    }
}

/// One field's schema, its keys in the order v0.6.3 wrote them.
struct Schema<'a>(&'a Param);

impl Serialize for Schema<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(None)?;
        match self.0 {
            Param::Number => m.serialize_entry("type", "integer")?,
            Param::Text { one_of, about } => {
                m.serialize_entry("type", "string")?;
                if let Some(words) = one_of {
                    m.serialize_entry("enum", words)?;
                }
                if let Some(about) = about {
                    m.serialize_entry("description", about)?;
                }
            }
            Param::Texts { min, max } => {
                m.serialize_entry("type", "array")?;
                m.serialize_entry("items", &Schema(&Param::text()))?;
                if let Some(min) = min {
                    m.serialize_entry("minItems", min)?;
                }
                if let Some(max) = max {
                    m.serialize_entry("maxItems", max)?;
                }
            }
            Param::Objects {
                fields,
                max,
                about,
                max_first,
            } => {
                m.serialize_entry("type", "array")?;
                if *max_first && let Some(max) = max {
                    m.serialize_entry("maxItems", max)?;
                }
                if let Some(about) = about {
                    m.serialize_entry("description", about)?;
                }
                m.serialize_entry("items", &Object(fields))?;
                if !*max_first && let Some(max) = max {
                    m.serialize_entry("maxItems", max)?;
                }
            }
        }
        m.end()
    }
}

/// The new types as the old trait takes and gives them, written through
/// the wire structs above so the old trait sends the same bytes. For the
/// steps that move the turn (O5.3 to O5.5) alone: they go when the trait
/// takes the new types (O5.6) and the last caller is gone (O5.9).
pub mod v1 {
    use serde_json::{Value, json};

    use super::{Answer, Wire, WireTool};
    use crate::model::{self, Args, Message, ToolCall, ToolSpec};

    /// `messages` as the old `Model::ask` takes them.
    pub fn messages(messages: &[Message]) -> Vec<Value> {
        messages.iter().map(|m| json!(Wire::of(m))).collect()
    }

    /// `tools` as the old `Model::ask` takes them.
    pub fn tools(tools: &[ToolSpec]) -> Vec<Value> {
        tools.iter().map(|t| json!(WireTool::of(t))).collect()
    }

    /// The old answer as the new one: each call's arguments, already an
    /// object, read again as `Args`.
    pub fn answer(old: Answer) -> model::Answer {
        model::Answer {
            text: old.text,
            calls: old
                .calls
                .into_iter()
                .map(|c| ToolCall {
                    args: Args::parse(&c.args.to_string()),
                    id: c.id,
                    name: c.name,
                })
                .collect(),
            tokens: old.tokens,
            cut: old.cut,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Args, Shown, ToolCall};

    /// `m` as the new types write it, against the bytes turn.rs wrote
    /// with `json!` for the same message before O5.5, as the samples in
    /// `tests/gateway-samples/` also hold them.
    fn same(m: Message, today: &str) {
        let got = json!(v1::messages(std::slice::from_ref(&m))[0]).to_string();
        assert_eq!(got, today, "{m:?}");
    }

    /// An old call, its arguments given as JSON text.
    fn old_call(id: &str, name: &str, args: &str) -> Call {
        Call {
            id: id.to_owned(),
            name: name.to_owned(),
            args: serde_json::from_str(args).unwrap(),
        }
    }

    #[test]
    fn a_system_and_a_user_message_are_written_as_today() {
        let prompt = "You are a helper.\n\n## The order\n\n\"Quoted\" \u{2026}";
        same(
            Message::System(prompt.to_owned()),
            &json!({"role": "system", "content": prompt}).to_string(),
        );
        same(
            Message::User("Make it fast.".to_owned()),
            &json!({"role": "user", "content": "Make it fast."}).to_string(),
        );
    }

    #[test]
    fn an_assistants_line_and_the_nudge_are_written_as_today() {
        let text = "Here it is.\n(A list: Yes / No)";
        same(
            Message::Assistant {
                text: Some(text.to_owned()),
                calls: vec![],
            },
            &json!({"role": "assistant", "content": text}).to_string(),
        );
        let reply: Option<String> = None;
        same(
            Message::Assistant {
                text: None,
                calls: vec![],
            },
            &json!({"role": "assistant", "content": reply}).to_string(),
        );
    }

    #[test]
    fn a_round_that_called_tools_is_written_as_today() {
        let calls = vec![
            old_call("c1", "a_tool", r#"{"number":457}"#),
            old_call("call-1", "no_such_tool", "{}"),
            old_call(
                "c3",
                "another_tool",
                r#"{"title":"T","half":1.0,"subs":[{"title":"A","body":"B"}]}"#,
            ),
        ];
        for text in [None, Some("Reading it.".to_owned())] {
            let old = Answer {
                text,
                calls: calls.clone(),
                tokens: 10,
                cut: false,
            };
            // turn.rs's echo of a round, as it wrote it before O5.5.
            let echoed: Vec<Value> = old
                .calls
                .iter()
                .map(|c| {
                    json!({"id": c.id, "type": "function",
                           "function": {"name": c.name, "arguments": c.args.to_string()}})
                })
                .collect();
            let today =
                json!({"role": "assistant", "content": old.text, "tool_calls": echoed}).to_string();
            let new = v1::answer(old);
            same(
                Message::Assistant {
                    text: new.text,
                    calls: new.calls,
                },
                &today,
            );
        }
    }

    #[test]
    fn a_tools_result_is_written_as_today() {
        let content = json!({"error": "three tools a round are enough"});
        same(
            Message::Tool {
                call: "c4".to_owned(),
                result: Shown::new(content.to_string()),
            },
            &json!({"role": "tool", "tool_call_id": "c4", "content": content.to_string()})
                .to_string(),
        );
    }

    #[test]
    fn the_old_answer_reads_as_the_new_one() {
        let old = read(
            json!({
                "choices": [{"message": {"content": "Hi", "tool_calls": [
                    {"id": "c1", "type": "function", "function": {"name": "a_tool", "arguments": "{\"number\":457}"}},
                    {"type": "function", "function": {"name": "x", "arguments": "[1]"}},
                ]}, "finish_reason": "length"}],
                "usage": {"total_tokens": 12},
            })
            .to_string()
            .as_bytes(),
        );
        let new = v1::answer(old);
        assert_eq!(
            new,
            model::Answer {
                text: Some("Hi".to_owned()),
                calls: vec![
                    ToolCall {
                        id: "c1".to_owned(),
                        name: "a_tool".to_owned(),
                        args: Args::parse("{\"number\":457}"),
                    },
                    ToolCall {
                        id: "call-1".to_owned(),
                        name: "x".to_owned(),
                        args: Args::default(),
                    },
                ],
                tokens: 12,
                cut: true,
            }
        );
        assert_eq!(new.calls[0].args.number("number"), Some(457));
    }

    #[test]
    fn each_kind_of_field_is_written_in_its_order() {
        let schema = |p: Param| json!(Schema(&p)).to_string();
        assert_eq!(schema(Param::Number), r#"{"type":"integer"}"#);
        assert_eq!(schema(Param::text()), r#"{"type":"string"}"#);
        assert_eq!(
            schema(Param::about("d")),
            r#"{"type":"string","description":"d"}"#
        );
        assert_eq!(
            schema(Param::Text {
                one_of: Some(&["a", "b"]),
                about: Some("d"),
            }),
            r#"{"type":"string","enum":["a","b"],"description":"d"}"#
        );
        assert_eq!(
            schema(Param::Texts {
                min: Some(1),
                max: Some(3),
            }),
            r#"{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":3}"#
        );
        assert_eq!(
            schema(Param::Texts {
                min: None,
                max: None,
            }),
            r#"{"type":"array","items":{"type":"string"}}"#
        );
        let list = |max_first| {
            schema(Param::Objects {
                fields: Fields {
                    fields: vec![("n", Param::Number)],
                    required: &["n"],
                },
                max: Some(2),
                about: Some("a"),
                max_first,
            })
        };
        let items = r#"{"type":"object","properties":{"n":{"type":"integer"}},"required":["n"],"additionalProperties":false}"#;
        assert_eq!(
            list(false),
            format!(r#"{{"type":"array","description":"a","items":{items},"maxItems":2}}"#)
        );
        assert_eq!(
            list(true),
            format!(r#"{{"type":"array","maxItems":2,"description":"a","items":{items}}}"#)
        );
    }

    /// The body the old `ask` writes for `messages` and `tools` through
    /// the converters, as it writes it today.
    fn today(model: &str, messages: &[Message], tools: &[ToolSpec]) -> String {
        let (messages, tools) = (v1::messages(messages), v1::tools(tools));
        let mut body = json!({
            "model": model,
            "stream": false,
            "max_tokens": MAX_TOKENS,
            "temperature": TEMPERATURE,
            "messages": messages,
        });
        if !tools.is_empty() {
            body["tools"] = json!(tools);
        }
        body.to_string()
    }

    #[test]
    fn the_request_is_the_body_the_old_trait_sends() {
        let g = Gateway::new("http://127.0.0.1:1/", "main", Secret::new("k"), "a-model").unwrap();
        let messages = vec![
            Message::System("Rules.".to_owned()),
            Message::User("Hi".to_owned()),
            Message::Assistant {
                text: None,
                calls: vec![ToolCall {
                    id: "c1".to_owned(),
                    name: "a_tool".to_owned(),
                    args: Args::parse(r#"{"number":457}"#),
                }],
            },
            Message::Tool {
                call: "c1".to_owned(),
                result: Shown::new(r#"{"number":457}"#.to_owned()),
            },
        ];
        let tools = [
            ToolSpec {
                name: "a_tool",
                about: "Reads one.",
                takes: Fields {
                    fields: vec![("number", Param::Number)],
                    required: &["number"],
                },
            },
            ToolSpec {
                name: "another_tool",
                about: "Takes nothing.",
                takes: Fields::default(),
            },
        ];
        for offered in [&tools[..], &[]] {
            let got = String::from_utf8(g.request(&messages, offered)).unwrap();
            assert_eq!(got, today("a-model", &messages, offered));
        }
        let bare = String::from_utf8(g.request(&messages, &[])).unwrap();
        assert!(!bare.contains("\"tools\""), "{bare}");
    }
}
