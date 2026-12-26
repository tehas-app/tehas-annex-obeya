//! What reaches a person's open pages as it happens: one channel per
//! person for their own chats, and one per factory for the factory's facts
//! (tickets, releases, a press on a ticket). A person's channel carries only
//! that person's chats and lines, so a page can never be sent another
//! person's words.

use std::collections::HashMap;
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll};

use bytes::Bytes;
use hyper::body::{Body, Frame};
use serde::Serialize;
use tokio::sync::{broadcast, mpsc};

use obeya_core::answers::LeftOut;
use obeya_core::decide::{needs::Need, tickets::Ticket};
use obeya_port::store::{Line, Owner, Summary};

/// What a page hears on its live stream. Each writes as the page reads it:
/// its kind first, then its fields in the order below.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind")]
pub enum News {
    /// The stream opened, at the server's time, so the page can set its
    /// clock.
    #[serde(rename = "hello")]
    Opened { at: i64 },
    /// One of the person's chats changed.
    #[serde(rename = "chat")]
    ChatChanged { chat: Summary },
    /// A new or changed line in one of the person's chats. Boxed, as a
    /// line's data is far larger than any other event.
    #[serde(rename = "line")]
    LineAdded { cid: String, line: Box<Line> },
    /// One of the person's chats was removed.
    #[serde(rename = "gone")]
    ChatRemoved { cid: String },
    /// What needs the person changed.
    #[serde(rename = "needs")]
    NeedsChanged { needs: Vec<Need> },
    /// Helper work in a chat ended; `decision` when it waits for the person.
    #[serde(rename = "done")]
    TurnEnded { cid: String, decision: bool },
    /// The factory's tickets changed.
    #[serde(rename = "tickets")]
    TicketsChanged {
        tickets: Vec<Ticket>,
        #[serde(rename = "generatedAt")]
        generated_at: Option<String>,
        /// The tickets industry could not read, absent when none (OB-66).
        #[serde(skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<LeftOut>,
        /// Whether the releases could not be read, absent when they were
        /// (OB-57).
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        places_unread: bool,
    },
    /// The releases changed.
    #[serde(rename = "releases")]
    ReleasesChanged,
    /// A press or a change on ticket `n`.
    #[serde(rename = "ticket")]
    TicketChanged { n: u64 },
    /// The session ended, with the sentence to show; the stream ends.
    #[serde(rename = "signed_out")]
    SessionEnded { error: &'static str },
    /// Whether industry's stream for the person's factory can be reached:
    /// the sentence to show while it cannot, and "" once it is back.
    #[serde(rename = "reach")]
    Reach { error: &'static str },
    /// The person may no longer read the factory, and nothing asks
    /// industry's stream for them any more: each of their streams on it
    /// ends. Never written; a page sees its stream end and is refused.
    #[serde(skip)]
    Refused,
    /// A factory event from industry's stream, under its name, its envelope
    /// the data as it came. The page hands it to the kit's `raise`. It is
    /// none of Obeya's own kinds, so `frame` writes it, not serde.
    #[serde(skip)]
    Factory {
        name: &'static str,
        envelope: String,
    },
}

impl News {
    /// The event's name, the kind it is written with.
    fn name(&self) -> &'static str {
        match self {
            News::Opened { .. } => "hello",
            News::ChatChanged { .. } => "chat",
            News::LineAdded { .. } => "line",
            News::ChatRemoved { .. } => "gone",
            News::NeedsChanged { .. } => "needs",
            News::TurnEnded { .. } => "done",
            News::TicketsChanged { .. } => "tickets",
            News::ReleasesChanged => "releases",
            News::TicketChanged { .. } => "ticket",
            News::SessionEnded { .. } => "signed_out",
            News::Reach { .. } => "reach",
            // Never written: the stream ends on it.
            News::Refused => "",
            News::Factory { name, .. } => name,
        }
    }

    /// The event as the live stream writes it: a server-sent event named
    /// by `name`, its data the JSON above on one line, as JSON escapes
    /// every newline. No `id`, as nothing is replayed, and no `retry`, as
    /// the page keeps its own waits.
    pub(crate) fn frame(&self) -> Bytes {
        if let News::Factory { name, envelope } = self {
            return Bytes::from(format!("event: {name}\ndata: {envelope}\n\n"));
        }
        // A News always writes: its keys are words and its values plain.
        let data = serde_json::to_string(self).unwrap_or_default();
        Bytes::from(format!("event: {}\ndata: {data}\n\n", self.name()))
    }
}

/// What keeps the live stream open while nothing happens: a comment, which
/// a reader of server-sent events skips.
pub(crate) const KEEP_OPEN: &[u8] = b": \n\n";

/// One event for a person's pages, with the factory it belongs to.
#[derive(Clone, Debug)]
pub(crate) struct Event {
    pub factory: String,
    pub news: News,
}

const ROOM: usize = 256;

#[derive(Default)]
pub struct Hub {
    people: Mutex<HashMap<Owner, broadcast::Sender<Event>>>,
    factories: Mutex<HashMap<String, broadcast::Sender<News>>>,
}

impl Hub {
    fn person(&self, owner: &Owner) -> broadcast::Sender<Event> {
        let mut map = self.people.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(owner.clone())
            .or_insert_with(|| broadcast::channel(ROOM).0)
            .clone()
    }

    fn factory(&self, factory: &str) -> broadcast::Sender<News> {
        let mut map = self.factories.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(factory.to_owned())
            .or_insert_with(|| broadcast::channel(ROOM).0)
            .clone()
    }

    /// Sends to `owner`'s pages on `factory`. Nobody listening is fine.
    pub fn to_person(&self, owner: &Owner, factory: &str, news: News) {
        let _ = self.person(owner).send(Event {
            factory: factory.to_owned(),
            news,
        });
    }

    /// Sends to every page open on `factory`.
    pub fn to_factory(&self, factory: &str, news: News) {
        let _ = self.factory(factory).send(news);
    }

    pub(crate) fn listen_person(&self, owner: &Owner) -> broadcast::Receiver<Event> {
        self.person(owner).subscribe()
    }

    pub fn listen_factory(&self, factory: &str) -> broadcast::Receiver<News> {
        self.factory(factory).subscribe()
    }

    /// How many pages are open on `factory`.
    pub(crate) fn watching(&self, factory: &str) -> usize {
        self.factory(factory).receiver_count()
    }

    /// How many pages of `owner` are listening.
    pub(crate) fn listening(&self, owner: &Owner) -> usize {
        self.person(owner).receiver_count()
    }
}

/// A response body fed from a channel: each message one chunk, the end of
/// the channel the end of the body.
pub(crate) struct ChannelBody(pub mpsc::Receiver<Bytes>);

impl Body for ChannelBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.0.poll_recv(cx) {
            Poll::Ready(Some(b)) => Poll::Ready(Some(Ok(Frame::data(b)))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use obeya_port::store::{Chat, ChatKind, LineData, Speaker};

    fn written(n: &News) -> String {
        serde_json::to_string(n).unwrap()
    }

    /// Each event writes the bytes the sends wrote before `News`, and its
    /// name is the kind it is written with: the `json!` objects beside
    /// each are those sends, word for word.
    #[test]
    fn each_event_writes_the_bytes_the_page_has_read() {
        let chat = Chat {
            cid: "k7m2q9x4a".to_owned(),
            factory: "acme".to_owned(),
            helper: "millwright".to_owned(),
            title: None,
            kind: ChatKind::Wizard,
            ticket: None,
            draft: None,
            kept: false,
            filed: None,
            pinned_at: None,
            unread: None,
            at: 7,
            version: 1,
        }
        .summary(false, true);
        let line = Line {
            seq: 2,
            at: 9,
            who: Speaker::Helper,
            text: "It waits for a person.".to_owned(),
            data: LineData::default(),
        };
        let need = Need::Chat {
            kind: "choice",
            cid: "k7m2q9x4a".to_owned(),
            text: "A new chat".to_owned(),
            at: 7,
        };
        let ticket: Ticket = serde_json::from_value(json!({
            "n": 431, "title": "Fix the login", "url": "https://tracker.example/431",
            "author": "alice", "stage": null, "kind": "ready", "says": "Ready",
            "urgent": false, "frozen": false, "pinned": false, "epic": null,
            "isEpic": false, "parts": [], "release": null, "hold": null,
            "asked": false, "tryIt": null, "labels": [], "pulls": [],
        }))
        .unwrap();
        let generated = Some("2026-11-23T10:00:00Z".to_owned());
        let (cid, n, decision, at) = ("k7m2q9x4a", 431_u64, true, 1_700_000_000_000_i64);
        let sign_in = obeya_core::plain::SIGN_IN;
        let away = "Live updates cannot be reached; trying again.";
        let today = [
            (
                News::Opened { at },
                json!({"kind": "hello", "at": at}),
                r#"{"kind":"hello","at":1700000000000}"#,
            ),
            (
                News::ChatChanged { chat: chat.clone() },
                json!({"kind": "chat", "chat": chat}),
                concat!(
                    r#"{"kind":"chat","chat":{"cid":"k7m2q9x4a","helper":"millwright","title":null,"#,
                    r#""kind":"wizard","ticket":null,"draft":"none","filed":null,"joined":false,"#,
                    r#""pinned":false,"unread":null,"busy":false,"waiting":true,"at":7,"version":1}}"#
                ),
            ),
            (
                News::LineAdded {
                    cid: cid.to_owned(),
                    line: Box::new(line.clone()),
                },
                json!({"kind": "line", "cid": cid, "line": line}),
                concat!(
                    r#"{"kind":"line","cid":"k7m2q9x4a","line":{"seq":2,"at":9,"who":"helper","#,
                    r#""text":"It waits for a person."}}"#
                ),
            ),
            (
                News::ChatRemoved {
                    cid: cid.to_owned(),
                },
                json!({"kind": "gone", "cid": cid}),
                r#"{"kind":"gone","cid":"k7m2q9x4a"}"#,
            ),
            (
                News::NeedsChanged {
                    needs: vec![need.clone()],
                },
                json!({"kind": "needs", "needs": vec![need]}),
                concat!(
                    r#"{"kind":"needs","needs":[{"kind":"choice","cid":"k7m2q9x4a","#,
                    r#""text":"A new chat","at":7}]}"#
                ),
            ),
            (
                News::TurnEnded {
                    cid: cid.to_owned(),
                    decision,
                },
                json!({"kind": "done", "cid": cid, "decision": decision}),
                r#"{"kind":"done","cid":"k7m2q9x4a","decision":true}"#,
            ),
            (
                News::TicketsChanged {
                    tickets: vec![ticket.clone()],
                    generated_at: generated.clone(),
                    left_out: Vec::new(),
                    places_unread: false,
                },
                json!({"kind": "tickets", "tickets": vec![ticket], "generatedAt": generated}),
                concat!(
                    r#"{"kind":"tickets","tickets":[{"n":431,"title":"Fix the login","#,
                    r#""url":"https://tracker.example/431","author":"alice","stage":null,"#,
                    r#""kind":"ready","says":"Ready","urgent":false,"frozen":false,"pinned":false,"#,
                    r#""epic":null,"isEpic":false,"parts":[],"release":null,"hold":null,"#,
                    r#""asked":false,"tryIt":null,"labels":[],"pulls":[]}],"#,
                    r#""generatedAt":"2026-11-23T10:00:00Z"}"#
                ),
            ),
            (
                News::ReleasesChanged,
                json!({"kind": "releases"}),
                r#"{"kind":"releases"}"#,
            ),
            (
                News::TicketChanged { n },
                json!({"kind": "ticket", "n": n}),
                r#"{"kind":"ticket","n":431}"#,
            ),
            (
                News::SessionEnded { error: sign_in },
                json!({"kind": "signed_out", "error": sign_in}),
                r#"{"kind":"signed_out","error":"Sign in to carry on. Your chats are kept."}"#,
            ),
            (
                News::Reach { error: away },
                json!({"kind": "reach", "error": away}),
                r#"{"kind":"reach","error":"Live updates cannot be reached; trying again."}"#,
            ),
            (
                News::Reach { error: "" },
                json!({"kind": "reach", "error": ""}),
                r#"{"kind":"reach","error":""}"#,
            ),
        ];
        for (news, was, bytes) in &today {
            assert_eq!(written(news), was.to_string(), "{}", news.name());
            assert_eq!(written(news), *bytes, "{}", news.name());
            assert_eq!(was["kind"], news.name());
            let frame = format!("event: {}\ndata: {bytes}\n\n", news.name());
            assert_eq!(news.frame(), frame.as_bytes(), "{}", news.name());
        }
        assert_eq!(today.len(), 12, "one row per kind of News, two for reach");
    }

    /// A factory event is written under its own name, its data the
    /// envelope as it came, byte for byte.
    #[test]
    fn a_factory_event_writes_its_envelope_as_it_came() {
        let envelope = r#"{"api":1,"source":"acme-web","when":"after","key":"431@2026-11-18T11:20:00Z","at":"2026-11-18T11:20:00Z","event":"cycle.started","data":{"blueprint":431}}"#;
        let news = News::Factory {
            name: "cycle.started",
            envelope: envelope.to_owned(),
        };
        assert_eq!(news.name(), "cycle.started");
        let frame = format!("event: cycle.started\ndata: {envelope}\n\n");
        assert_eq!(news.frame(), frame.as_bytes());
    }
}
