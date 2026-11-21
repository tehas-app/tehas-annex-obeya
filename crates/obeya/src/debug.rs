//! A ticket's debug output (D17): industry's flow of the ticket merged with
//! Obeya's own record of the viewer's chats about it, oldest first, each
//! event with its UTC time to the second and who. Verbatim: no summary and
//! no model. Every string is masked again here, whatever industry did, and
//! a file is named with its size, never its body. Only the chats handed in
//! are read, and the route hands in the viewer's own (AGENTS rule 3). Pure.

use serde_json::{Map, Value, json};

use crate::answers::Flow;
use crate::bridge::rfc3339;
use crate::mask::{mask_secrets, mask_value};
use crate::store::{Line, Record};

/// One of the viewer's chats about the ticket: its name as a mention gives
/// it (`Mustikka#s6jm98q59`), its helper's name, its lines and its records.
pub struct Chat<'a> {
    pub name: String,
    pub helper: &'a str,
    pub lines: &'a [Line],
    pub records: &'a [Record],
}

/// The output in its forms: the plain text with the chat log and without
/// it, the Markdown and the JSON Lines (with it), and its events.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub title: String,
    pub text: String,
    pub flow: String,
    pub markdown: String,
    pub jsonl: String,
    pub events: Vec<Value>,
}

/// The output's title, which the filing form starts from.
pub fn title(factory: &str, n: u64) -> String {
    format!("Debug output of {factory} #{n}")
}

/// Obeya's own events of `chats`, the viewer `login`'s: each line, and each
/// record kept while the setting was on. Oldest first within each chat.
pub fn own_events(login: &str, chats: &[Chat]) -> Vec<Value> {
    let mut out = Vec::new();
    for c in chats {
        let mut events: Vec<(i64, Value)> = Vec::new();
        for l in c.lines {
            let mut e = Map::new();
            e.insert("chat".into(), json!(c.name));
            let (who, kind) = match l.who.as_str() {
                "person" => (login.to_owned(), "message"),
                "helper" => (c.helper.to_owned(), "reply"),
                "status" => ("Obeya".to_owned(), "status"),
                _ => ("Obeya".to_owned(), "note"),
            };
            e.insert("text".into(), json!(l.text));
            if let Some(files) = l.data["files"].as_array() {
                // A file by its name and size only, never its body.
                let named: Vec<Value> = files
                    .iter()
                    .map(|f| json!({"name": f["name"], "size": f["size"]}))
                    .collect();
                e.insert("files".into(), json!(named));
            }
            if let Some(items) = l.data["choices"]["items"].as_array() {
                let labels: Vec<&str> = items.iter().filter_map(|i| i["label"].as_str()).collect();
                e.insert("offered".into(), json!(labels));
                let chosen = l.data["choices"]["chosen"].as_str().and_then(|id| {
                    items
                        .iter()
                        .find(|i| i["id"] == json!(id))
                        .and_then(|i| i["label"].as_str())
                });
                e.insert("chosen".into(), json!(chosen));
            }
            if let Some(s) = l.data["status"].as_object() {
                e.insert("status".into(), Value::Object(s.clone()));
            }
            events.push((l.at, event(l.at, &who, kind, e)));
        }
        for (at, kind, data) in c.records {
            let mut e = Map::new();
            e.insert("chat".into(), json!(c.name));
            let who = match kind.as_str() {
                "sent" => login,
                _ => "Obeya",
            };
            if let Value::Object(fields) = data {
                e.extend(fields.clone());
            }
            events.push((*at, event(*at, who, kind, e)));
        }
        // Stable: a record and a line of the same moment keep their order.
        events.sort_by_key(|(at, _)| *at);
        out.extend(events.into_iter().map(|(_, e)| e));
    }
    out
}

fn event(at_ms: i64, who: &str, kind: &str, mut rest: Map<String, Value>) -> Value {
    rest.insert("at".into(), json!(rfc3339(at_ms)));
    rest.insert("who".into(), json!(who));
    rest.insert("kind".into(), json!(kind));
    rest.insert("source".into(), json!("obeya"));
    Value::Object(rest)
}

/// Industry's events, each marked as industry's, then `own`, merged oldest
/// first. Times are RFC 3339 to the second in UTC, so they sort as text;
/// events of the same second keep industry's before Obeya's, each in its
/// own order. Every string masked.
pub fn merge(flow: &Flow, own: Vec<Value>) -> Vec<Value> {
    let mut all: Vec<Value> = flow
        .events
        .iter()
        .map(|e| {
            let mut v = Map::new();
            v.insert("at".into(), json!(e.at));
            v.insert("who".into(), json!(e.who));
            v.insert("kind".into(), json!(e.kind));
            v.extend(e.rest.clone());
            v.insert("source".into(), json!("industry"));
            Value::Object(v)
        })
        .chain(own)
        .collect();
    all.sort_by(|a, b| {
        a["at"]
            .as_str()
            .unwrap_or("")
            .cmp(b["at"].as_str().unwrap_or(""))
    });
    for e in &mut all {
        mask_value(e);
    }
    all
}

/// The text of `v`: a string as it is, anything else as JSON.
fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "none".to_owned(),
        other => other.to_string(),
    }
}

/// `text` under its line, each of its lines indented by four spaces.
fn below(text: &str) -> String {
    text.lines()
        .map(|l| {
            if l.is_empty() {
                String::new()
            } else {
                format!("    {l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// One event as lines of text: its time, who, what, and what it holds
/// below it, verbatim.
pub fn line(e: &Value) -> String {
    let at = e["at"].as_str().unwrap_or("");
    let who = e["who"].as_str().unwrap_or("factory");
    let kind = e["kind"].as_str().unwrap_or("");
    let chat = e["chat"]
        .as_str()
        .map(|c| format!(" in {c}"))
        .unwrap_or_default();
    let mut head = format!("{at} {who} ");
    let mut more: Vec<String> = Vec::new();
    match kind {
        "label" => head.push_str(&format!(
            "label {} {}",
            plain(&e["action"]),
            plain(&e["label"])
        )),
        "state" => {
            head.push_str(&format!(
                "state from {} to {}, read from {}",
                plain(&e["from"]),
                plain(&e["to"]),
                plain(&e["read_from"])
            ));
            if let Some(s) = e["says"].as_str() {
                more.push(s.to_owned());
            }
        }
        "state_now" => head.push_str(&format!("state now {}", plain(&e["state"]))),
        "comment" => {
            head.push_str(&format!(
                "comment {}{} {}",
                plain(&e["id"]),
                if e["by_bot"] == json!(true) {
                    " (bot)"
                } else {
                    ""
                },
                plain(&e["url"])
            ));
            more.push(plain(&e["body"]));
        }
        "edit" => head.push_str(&format!(
            "edit of comment {} by {} ({}), ticked: {}",
            plain(&e["comment_id"]),
            plain(&e["editor"]),
            plain(&e["from"]),
            e["ticked"]
                .as_array()
                .map(|t| t.iter().map(plain).collect::<Vec<_>>().join(", "))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "none".to_owned())
        )),
        "press" => {
            head.push_str("press");
            for k in ["press_kind", "choice"] {
                if !e[k].is_null() {
                    head.push_str(&format!(" {k} {}", plain(&e[k])));
                }
            }
            more.push(plain(&e["words"]));
            if e["wrote"].is_object() {
                more.push(format!(
                    "wrote {} {}",
                    plain(&e["wrote"]["what"]),
                    plain(&e["wrote"]["url"])
                ));
            }
            if !e["refused"].is_null() {
                more.push(format!("refused: {}", plain(&e["refused"])));
            }
        }
        "factory" => {
            head.push_str(&format!(
                "factory turn {} ({}), started {}, ended {}",
                plain(&e["turn"]),
                plain(&e["from"]),
                plain(&e["started"]),
                plain(&e["ended"])
            ));
            if !e["input"].is_null() {
                more.push(format!("input: {}", plain(&e["input"])));
            }
            more.push(format!("plan line: {}", e["plan_line"]));
        }
        "message" => {
            head.push_str(&format!("message{chat}"));
            more.push(plain(&e["text"]));
            if let Some(files) = e["files"].as_array() {
                for f in files {
                    more.push(format!(
                        "file {} ({} bytes)",
                        plain(&f["name"]),
                        plain(&f["size"])
                    ));
                }
            }
        }
        "reply" => {
            head.push_str(&format!("reply{chat}"));
            more.push(plain(&e["text"]));
            if let Some(o) = e["offered"].as_array() {
                more.push(format!(
                    "offered: {}",
                    o.iter().map(plain).collect::<Vec<_>>().join(" / ")
                ));
                more.push(format!("chosen: {}", plain(&e["chosen"])));
            }
        }
        "note" | "status" => {
            head.push_str(&format!("{kind}{chat}"));
            more.push(plain(&e["text"]));
            if e["status"].is_object() {
                more.push(format!("status: {}", e["status"]));
            }
        }
        "given" => {
            head.push_str(&format!(
                "given to the helper{chat}, about #{}",
                plain(&e["n"])
            ));
            more.push(e["state"].to_string());
            if !e["row"].is_null() {
                more.push(format!("row: {}", e["row"]));
            }
        }
        "sent" => {
            head.push_str(&format!("press sent{chat}, on #{}", plain(&e["n"])));
            more.push(e["press"].to_string());
            more.push(format!("answer: {}", plain(&e["answer"])));
            if !e["refused"].is_null() {
                more.push(format!("refused: {}", plain(&e["refused"])));
            }
        }
        _ => {
            let mut rest = e.clone();
            if let Some(o) = rest.as_object_mut() {
                for k in ["at", "who", "kind", "source", "chat"] {
                    o.remove(k);
                }
            }
            head.push_str(&format!("{kind}{chat}"));
            more.push(rest.to_string());
        }
    }
    // A record Obeya kept but cannot read now says so, never guessed at.
    if e["unread"] == json!(true) {
        more.push("This record could not be read.".to_owned());
    }
    let body: Vec<String> = more
        .iter()
        .filter(|m| !m.is_empty())
        .map(|m| below(m))
        .collect();
    if body.is_empty() {
        head
    } else {
        format!("{head}\n{}", body.join("\n"))
    }
}

/// Where the record begins and what it holds, as the output's first lines.
fn preface(n: u64, flow: &Flow, own: &[&Value], chat: bool, read_at: i64) -> String {
    let mut out = vec![format!("Read at {}. Times are UTC.", rfc3339(read_at))];
    out.push(match flow.events.first() {
        Some(e) => format!(
            "The ticket's flow is industry's record of #{n}, from {}.",
            e.at
        ),
        None => format!("The ticket's flow is industry's record of #{n}. It holds no event."),
    });
    if flow.capped {
        out.push(
            "The oldest events of the flow are left out: it is longer than industry hands over."
                .to_owned(),
        );
    }
    if !flow.unread.is_empty() {
        out.push(format!("Not read: {}.", flow.unread.join(", ")));
    }
    out.push(if !chat {
        "Your chat log is left out.".to_owned()
    } else {
        match own.first() {
            Some(e) => format!(
                "Your chat log is Obeya's record of your own chats about #{n}, from {}.",
                e["at"].as_str().unwrap_or("")
            ),
            None => format!("Obeya keeps no chat of yours about #{n}."),
        }
    });
    out.join("\n")
}

/// The text of `events`, with or without the viewer's chat log.
fn text_of(n: u64, title: &str, flow: &Flow, events: &[Value], chat: bool, read_at: i64) -> String {
    let own: Vec<&Value> = events.iter().filter(|e| e["source"] == "obeya").collect();
    let shown: Vec<String> = events
        .iter()
        .filter(|e| chat || e["source"] != "obeya")
        .map(line)
        .collect();
    let pre = mask_secrets(&preface(n, flow, &own, chat, read_at));
    format!("{title}\n{pre}\n\n{}\n", shown.join("\n"))
}

/// A fence of backticks longer than any run of them in `text`, at least three.
fn fence(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat((longest + 1).max(3))
}

/// The whole output of ticket `n` of `factory`, read at `read_at` ms, from
/// industry's `flow` and the viewer's own events `own`.
pub fn output(factory: &str, n: u64, flow: &Flow, own: Vec<Value>, read_at: i64) -> Output {
    let title = mask_secrets(&title(factory, n));
    let events = merge(flow, own);
    let text = text_of(n, &title, flow, &events, true, read_at);
    let without = text_of(n, &title, flow, &events, false, read_at);
    let body = text.split_once("\n\n").map_or("", |(_, b)| b).trim_end();
    let head = text.split_once("\n\n").map_or("", |(h, _)| h);
    let head = head.split_once('\n').map_or("", |(_, h)| h);
    let f = fence(body);
    let markdown = format!(
        "# {title}\n\n{}\n\n{f}text\n{body}\n{f}\n",
        head.replace('\n', "\n\n")
    );
    let jsonl: String = events.iter().map(|e| format!("{e}\n")).collect();
    Output {
        title,
        text,
        flow: without,
        markdown,
        jsonl,
        events,
    }
}
