//! A ticket's debug output (D17): industry's flow of the ticket merged with
//! Obeya's own record of the viewer's chats about it, oldest first, each
//! event with its UTC time to the second and who. Verbatim: no summary and
//! no model. Every string is masked again here, whatever industry did, and
//! a file is named with its size, never its body. Only the chats handed in
//! are read, and the route hands in the viewer's own (AGENTS rule 3). Pure.

use obeya_core::answers::{Fields, Flow, FlowEvent, FlowKind, FlowParts};
use obeya_core::bridge::rfc3339;
use obeya_port::store::{Line, Record, RecordKind, Speaker};

use crate::mask::{HIDDEN, mask_secrets, names_secret};

/// What an event is: industry's, by the kind its answer read (the answer
/// names industry's kind words, not this file), or Obeya's own, by the
/// word it wrote for its record.
#[derive(Clone, Debug, PartialEq)]
enum What {
    Flow(FlowKind),
    Own(String),
}

/// What a debug event holds, in the order it is written: industry's fields
/// as they came, or the ones Obeya kept. A kind Obeya does not know keeps
/// its fields whole, and the line says them as JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    what: What,
    f: Fields,
}

/// A file of a chat line, named with its size and never its body.
#[derive(serde::Serialize)]
struct NamedFile<'a> {
    name: &'a str,
    size: u64,
}

impl Event {
    /// Industry's event, marked as industry's: its time, who, kind, its
    /// own fields as they came, and the source last.
    fn of_flow(e: &FlowEvent) -> Event {
        let mut f = Fields::default();
        f.set("at", &e.at);
        f.set("who", &e.who);
        f.set("kind", &e.kind.word());
        f.extend(e.rest());
        f.set("source", &"industry");
        Event {
            what: What::Flow(e.kind.clone()),
            f,
        }
    }

    /// Obeya's own event: what it holds first, then its time, who, kind
    /// and the source, as the record has always been written.
    fn of_own(at_ms: i64, who: &str, kind: &str, mut f: Fields) -> Event {
        f.set("at", &rfc3339(at_ms));
        f.set("who", &who);
        f.set("kind", &kind);
        f.set("source", &"obeya");
        Event {
            what: What::Own(kind.to_owned()),
            f,
        }
    }

    /// The time, to the second in UTC, as the output sorts on it.
    pub fn at(&self) -> Option<&str> {
        self.f.text("at")
    }

    fn source(&self) -> Option<&str> {
        self.f.text("source")
    }

    /// The kind, as the output matches its lines on it.
    pub fn kind(&self) -> Option<&str> {
        self.f.text("kind")
    }

    /// Every string masked, and a field whose name names a secret hidden
    /// whole: the rules the output has always kept, whatever industry did.
    fn mask(&mut self) {
        self.f.mask(&names_secret, HIDDEN, &mask_secrets);
    }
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
    pub events: Vec<Event>,
}

/// One of the viewer's chats about the ticket: its name as a mention gives
/// it (`Mustikka#s6jm98q59`), its helper's name, its lines and its records.
pub struct Chat<'a> {
    pub name: String,
    pub helper: &'a str,
    pub lines: &'a [Line],
    pub records: &'a [Record],
}

/// The output's title, which the filing form starts from.
fn title(factory: &str, n: u64) -> String {
    format!("Debug output of {factory} #{n}")
}

/// Obeya's own events of `chats`, the viewer `login`'s: each line, and each
/// record kept while the setting was on. Oldest first within each chat.
pub fn own_events(login: &str, chats: &[Chat]) -> Vec<Event> {
    let mut out = Vec::new();
    for c in chats {
        let mut events: Vec<(i64, Event)> = Vec::new();
        for l in c.lines {
            let mut f = Fields::default();
            f.set("chat", &c.name);
            let (who, kind) = match l.who {
                Speaker::Person => (login.to_owned(), "message"),
                Speaker::Helper => (c.helper.to_owned(), "reply"),
                Speaker::Status => ("Obeya".to_owned(), "status"),
                Speaker::Note | Speaker::Other(_) => ("Obeya".to_owned(), "note"),
            };
            f.set("text", &l.text);
            let data = &l.data;
            if let Some(files) = &data.files {
                // A file by its name and size only, never its body.
                let named: Vec<NamedFile> = files
                    .iter()
                    .map(|f| NamedFile {
                        name: &f.name,
                        size: f.size,
                    })
                    .collect();
                f.set("files", &named);
            }
            if let Some(c) = &data.choices {
                let labels: Vec<&str> = c.items.iter().map(|i| i.label.as_str()).collect();
                f.set("offered", &labels);
                let chosen = c.chosen.as_ref().and_then(|id| {
                    c.items
                        .iter()
                        .find(|i| &i.id == id)
                        .map(|i| i.label.as_str())
                });
                f.set("chosen", &chosen);
            }
            if let Some(s) = &data.status {
                f.set("status", &s);
            }
            events.push((l.at, Event::of_own(l.at, &who, kind, f)));
        }
        for r in c.records {
            let mut f = Fields::default();
            f.set("chat", &c.name);
            let who = match r.kind {
                RecordKind::Sent => login,
                _ => "Obeya",
            };
            match &r.data {
                // The record's own fields, as the store kept them.
                Some(data) => {
                    if let Ok(written) = serde_json::to_string(data) {
                        f.extend(&Fields::parse(&written));
                    }
                }
                // Kept, but not readable as its kind's: the output says so.
                None => {
                    f.set("unread", &true);
                }
            }
            events.push((r.at, Event::of_own(r.at, who, r.kind.word(), f)));
        }
        // Stable: a record and a line of the same moment keep their order.
        events.sort_by_key(|(at, _)| *at);
        out.extend(events.into_iter().map(|(_, e)| e));
    }
    out
}

/// Industry's events, each marked as industry's, then `own`, merged oldest
/// first. Times are RFC 3339 to the second in UTC, so they sort as text;
/// events of the same second keep industry's before Obeya's, each in its
/// own order. Every string masked.
fn merge(flow: &Flow, own: Vec<Event>) -> Vec<Event> {
    let mut all: Vec<Event> = flow.events.iter().map(Event::of_flow).chain(own).collect();
    all.sort_by(|a, b| a.at().unwrap_or("").cmp(b.at().unwrap_or("")));
    for e in &mut all {
        e.mask();
    }
    all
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
fn line(e: &Event) -> String {
    let at = e.at().unwrap_or("");
    let who = e.f.text("who").unwrap_or("factory");
    let kind = e.kind().unwrap_or("");
    let chat =
        e.f.text("chat")
            .map(|c| format!(" in {c}"))
            .unwrap_or_default();
    let mut head = format!("{at} {who} ");
    let mut more: Vec<String> = Vec::new();
    // Industry's fields come as the parts of their kind, read here from
    // the masked event and never kept, so they are masked too. Obeya's own
    // events and a flow kind it does not know have none, and fall to the
    // words the output has always matched on its own records.
    let parts = match &e.what {
        What::Flow(kind) => kind.parts(&e.f),
        What::Own(_) => None,
    };
    match parts {
        Some(FlowParts::Label { action, label }) => {
            head.push_str(&format!("label {action} {label}"));
        }
        Some(FlowParts::State {
            from,
            to,
            read_from,
            says,
        }) => {
            head.push_str(&format!("state from {from} to {to}, read from {read_from}"));
            more.extend(says);
        }
        Some(FlowParts::StateNow { state }) => head.push_str(&format!("state now {state}")),
        Some(FlowParts::Comment {
            id,
            by_bot,
            url,
            body,
        }) => {
            let bot = if by_bot { " (bot)" } else { "" };
            head.push_str(&format!("comment {id}{bot} {url}"));
            more.push(body);
        }
        Some(FlowParts::Press {
            press_kind,
            choice,
            words,
            wrote,
            refused,
        }) => {
            head.push_str("press");
            for p in [press_kind, choice].into_iter().flatten() {
                head.push_str(&format!(" {} {}", p.name, p.says));
            }
            more.push(words);
            more.extend(wrote.map(|w| format!("wrote {} {}", w.what, w.url)));
            more.extend(refused.map(|r| format!("refused: {r}")));
        }
        Some(FlowParts::Factory {
            turn,
            from,
            started,
            ended,
            input,
            plan_line,
        }) => {
            head.push_str(&format!(
                "factory turn {turn} ({from}), started {started}, ended {ended}"
            ));
            more.extend(input.map(|i| format!("input: {i}")));
            more.push(format!("plan line: {plan_line}"));
        }
        None => match kind {
            "message" => {
                head.push_str(&format!("message{chat}"));
                more.push(e.f.plain("text"));
                if let Some(files) = e.f.array("files") {
                    for f in files {
                        more.push(format!(
                            "file {} ({} bytes)",
                            f.plain("name"),
                            f.plain("size")
                        ));
                    }
                }
            }
            "reply" => {
                head.push_str(&format!("reply{chat}"));
                more.push(e.f.plain("text"));
                if let Some(o) = e.f.array("offered") {
                    more.push(format!(
                        "offered: {}",
                        o.iter()
                            .map(Fields::plain_it)
                            .collect::<Vec<_>>()
                            .join(" / ")
                    ));
                    more.push(format!("chosen: {}", e.f.plain("chosen")));
                }
            }
            "note" | "status" => {
                head.push_str(&format!("{kind}{chat}"));
                more.push(e.f.plain("text"));
                if e.f.is_object("status") {
                    more.push(format!("status: {}", e.f.json_of("status")));
                }
            }
            RecordKind::GIVEN => {
                head.push_str(&format!(
                    "given to the helper{chat}, about #{}",
                    e.f.plain("n")
                ));
                more.push(e.f.json_of("state"));
                if e.f.present("row") {
                    more.push(format!("row: {}", e.f.json_of("row")));
                }
            }
            RecordKind::SENT => {
                head.push_str(&format!("press sent{chat}, on #{}", e.f.plain("n")));
                more.push(e.f.json_of("press"));
                more.push(format!("answer: {}", e.f.plain("answer")));
                if e.f.present("refused") {
                    more.push(format!("refused: {}", e.f.plain("refused")));
                }
            }
            _ => {
                let mut rest = e.f.clone();
                rest.drop_keys(&["at", "who", "kind", "source", "chat"]);
                head.push_str(&format!("{kind}{chat}"));
                more.push(rest.json());
            }
        },
    }
    // A record Obeya kept but cannot read now says so, never guessed at.
    if e.f.truthy("unread") {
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
fn preface(n: u64, flow: &Flow, own: &[&Event], chat: bool, read_at: i64) -> String {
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
                e.at().unwrap_or("")
            ),
            None => format!("Obeya keeps no chat of yours about #{n}."),
        }
    });
    out.join("\n")
}

/// The text of `events`, with or without the viewer's chat log.
fn text_of(n: u64, title: &str, flow: &Flow, events: &[Event], chat: bool, read_at: i64) -> String {
    let own: Vec<&Event> = events
        .iter()
        .filter(|e| e.source() == Some("obeya"))
        .collect();
    let shown: Vec<String> = events
        .iter()
        .filter(|e| chat || e.source() != Some("obeya"))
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
pub fn output(factory: &str, n: u64, flow: &Flow, own: Vec<Event>, read_at: i64) -> Output {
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
    let jsonl: String = events.iter().map(|e| format!("{}\n", e.f.json())).collect();
    Output {
        title,
        text,
        flow: without,
        markdown,
        jsonl,
        events,
    }
}
