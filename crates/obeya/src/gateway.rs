//! Industry's model gateway, as Obeya asks it: one chat completion with
//! tools, not streaming, under the millwright's gateway key (spec section
//! 8). What comes back is data: read for its text, its tool calls and a
//! count, each kept small. A failure carries no words, so a server's text
//! has no way to a person or to the model.

use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::header::{self, HeaderValue};
use hyper::{Method, Request};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use serde_json::{Value, json};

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
