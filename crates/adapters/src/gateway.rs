//! Industry's model gateway, as Obeya asks it: one chat completion with
//! tools, not streaming, under the millwright's gateway key (spec section
//! 8). What comes back is data: read for its text, its tool calls and a
//! count, each kept small. A failure carries no words, so a server's text
//! has no way to a person or to the model.
//!
//! The request is written from Obeya's own types (`obeya_port::model`) by
//! private wire structs, whose field order is the wire's (serde_json keeps
//! it).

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
use serde_json::Value;

use obeya_port::model::{Answer, Args, Failure, Fields, Message, Model, Param, ToolCall, ToolSpec};
use obeya_port::{Fut, Secret};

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

type Https = hyper_rustls::HttpsConnector<HttpConnector>;

pub struct Gateway {
    client: Client<Https, Full<Bytes>>,
    url: String,
    key: Secret,
    model: String,
    /// The `max_tokens` every request asks for: what an unreadable answer
    /// with no usage is charged.
    max_tokens: u32,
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
            max_tokens: MAX_TOKENS,
        })
    }

    /// The request's bytes for `messages` with `tools` on offer: what is
    /// compared in the contract tests is what is sent.
    pub fn request(&self, messages: &[Message], tools: &[ToolSpec]) -> Vec<u8> {
        let body = Body {
            model: &self.model,
            stream: false,
            max_tokens: self.max_tokens,
            temperature: TEMPERATURE,
            messages: messages.iter().map(Wire::of).collect(),
            tools: tools.iter().map(WireTool::of).collect(),
        };
        serde_json::to_vec(&body).unwrap_or_default()
    }

    /// The answer's bytes, or the failure: a status other than 200 is
    /// `Busy` (429, 503) or `Other`, as is no answer within `TIMEOUT`; a 200
    /// whose body cannot be read whole (cut short, or over `ANSWER_MAX`) is
    /// `Unreadable`, charged `asked`, the request's `max_tokens`: with no
    /// usage to read, the most it could have cost in output.
    async fn post(&self, body: Vec<u8>, asked: u64) -> Result<Bytes, Failure> {
        let mut auth = HeaderValue::from_str(&format!("Bearer {}", self.key.text()))
            .map_err(|_| Failure::Other)?;
        auth.set_sensitive(true);
        let req = Request::builder()
            .method(Method::POST)
            .uri(&self.url)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, auth)
            .body(Full::new(Bytes::from(body)))
            .map_err(|_| Failure::Other)?;
        tokio::time::timeout(TIMEOUT, async {
            let res = self.client.request(req).await.map_err(|_| Failure::Other)?;
            match res.status().as_u16() {
                200 => {}
                429 | 503 => return Err(Failure::Busy),
                _ => return Err(Failure::Other),
            }
            Limited::new(res.into_body(), ANSWER_MAX)
                .collect()
                .await
                .map(|b| b.to_bytes())
                .map_err(|_| Failure::Unreadable { tokens: asked })
        })
        .await
        .map_err(|_| Failure::Other)?
    }
}

impl Model for Gateway {
    fn ask<'a>(
        &'a self,
        messages: &'a [Message],
        tools: &'a [ToolSpec],
    ) -> Fut<'a, Result<Answer, Failure>> {
        Box::pin(async move {
            let asked = u64::from(self.max_tokens);
            read(
                &self.post(self.request(messages, tools), asked).await?,
                asked,
            )
        })
    }
}

/// An answer to a request that asked for `asked` tokens at most (its
/// `max_tokens`), as far as it can be read. A 200 that is not JSON, or has
/// no first choice with a message, is `Failure::Unreadable`, never an empty
/// answer: it costs its usage, and an unreadable answer with no usage is
/// charged the request's max_tokens, the most it could have cost in output.
/// A readable answer with no usage costs `USAGE_MISSING`.
pub fn read(bytes: &[u8], asked: u64) -> Result<Answer, Failure> {
    let v: Value =
        serde_json::from_slice(bytes).map_err(|_| Failure::Unreadable { tokens: asked })?;
    let usage = v["usage"]["total_tokens"].as_u64().filter(|t| *t > 0);
    let choice = &v["choices"][0];
    let message = &choice["message"];
    if !message.is_object() {
        return Err(Failure::Unreadable {
            tokens: usage.unwrap_or(asked),
        });
    }
    let tokens = usage.unwrap_or(USAGE_MISSING);
    let calls: Vec<ToolCall> = message["tool_calls"]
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
    Ok(Answer {
        cut: !whole && (text.is_some() || !calls.is_empty()),
        text,
        calls,
        tokens,
    })
}

/// One call as far as it can be read: its arguments given as JSON text,
/// or as an object, each within the limit; anything else is none. The
/// adapter's own lenient reading of an untrusted answer, so `Value` stays
/// in its signature.
fn call(i: usize, c: &Value) -> ToolCall {
    let f = &c["function"];
    let name = f["name"].as_str().filter(|n| n.len() <= NAME_BYTES);
    let id = c["id"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= ID_BYTES);
    let raw = &f["arguments"];
    let args = match raw {
        Value::String(s) if s.len() <= ARGUMENT_BYTES => Args::parse(s),
        Value::Object(_) => {
            let text = raw.to_string();
            if text.len() <= ARGUMENT_BYTES {
                Args::parse(&text)
            } else {
                Args::default()
            }
        }
        _ => Args::default(),
    };
    ToolCall {
        id: id.map_or_else(|| format!("call-{i}"), str::to_owned),
        name: name.unwrap_or_default().to_owned(),
        args,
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
    fn of(c: &'a ToolCall) -> WireCall<'a> {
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use obeya_port::model::Shown;

    /// `m` as the wire writes it, against the bytes turn.rs wrote with
    /// `json!` for the same message before O5.5, as the samples in
    /// `tests/gateway-samples/` also hold them.
    fn same(m: Message, today: &str) {
        let got = json!(Wire::of(&m)).to_string();
        assert_eq!(got, today, "{m:?}");
    }

    /// A call, its arguments given as JSON text.
    fn a_call(id: &str, name: &str, args: &str) -> ToolCall {
        ToolCall {
            id: id.to_owned(),
            name: name.to_owned(),
            args: Args::parse(args),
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
        let calls = [
            ("c1", "a_tool", r#"{"number":457}"#),
            ("call-1", "no_such_tool", "{}"),
            (
                "c3",
                "another_tool",
                r#"{"title":"T","half":1.0,"subs":[{"title":"A","body":"B"}]}"#,
            ),
        ];
        for text in [None, Some("Reading it.".to_owned())] {
            // turn.rs's echo of a round, as it wrote it before O5.5: each
            // call's arguments as read, written again.
            let echoed: Vec<Value> = calls
                .iter()
                .map(|(id, name, args)| {
                    let args: Value = serde_json::from_str(args).unwrap();
                    json!({"id": id, "type": "function",
                           "function": {"name": name, "arguments": args.to_string()}})
                })
                .collect();
            let today =
                json!({"role": "assistant", "content": text, "tool_calls": echoed}).to_string();
            same(
                Message::Assistant {
                    text,
                    calls: calls
                        .iter()
                        .map(|(id, name, args)| a_call(id, name, args))
                        .collect(),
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
    fn an_answer_reads_as_the_ports() {
        let got = read(
            json!({
                "choices": [{"message": {"content": "Hi", "tool_calls": [
                    {"id": "c1", "type": "function", "function": {"name": "a_tool", "arguments": "{\"number\":457}"}},
                    {"type": "function", "function": {"name": "x", "arguments": "[1]"}},
                ]}, "finish_reason": "length"}],
                "usage": {"total_tokens": 12},
            })
            .to_string()
            .as_bytes(),
            3000,
        )
        .unwrap();
        assert_eq!(
            got,
            Answer {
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
        assert_eq!(got.calls[0].args.number("number"), Some(457));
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

    /// The body the old `ask` wrote for `messages` and `tools`, each
    /// written alone by the wire structs, before the trait took the port's
    /// types: `json!` around the parts, as the old trait built it.
    fn today(model: &str, messages: &[Message], tools: &[ToolSpec]) -> String {
        let messages: Vec<Value> = messages.iter().map(|m| json!(Wire::of(m))).collect();
        let tools: Vec<Value> = tools.iter().map(|t| json!(WireTool::of(t))).collect();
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
