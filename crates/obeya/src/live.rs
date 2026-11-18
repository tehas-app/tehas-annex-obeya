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
use serde_json::Value;
use tokio::sync::{broadcast, mpsc};

/// One event for a person's pages, with the factory it belongs to.
#[derive(Clone, Debug)]
pub struct Event {
    pub factory: String,
    pub value: Value,
}

const ROOM: usize = 256;

#[derive(Default)]
pub struct Hub {
    people: Mutex<HashMap<String, broadcast::Sender<Event>>>,
    factories: Mutex<HashMap<String, broadcast::Sender<Value>>>,
}

impl Hub {
    fn person(&self, login: &str) -> broadcast::Sender<Event> {
        let mut map = self.people.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(login.to_owned())
            .or_insert_with(|| broadcast::channel(ROOM).0)
            .clone()
    }

    fn factory(&self, factory: &str) -> broadcast::Sender<Value> {
        let mut map = self.factories.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(factory.to_owned())
            .or_insert_with(|| broadcast::channel(ROOM).0)
            .clone()
    }

    /// Sends to `login`'s pages on `factory`. Nobody listening is fine.
    pub fn to_person(&self, login: &str, factory: &str, value: Value) {
        let _ = self.person(login).send(Event {
            factory: factory.to_owned(),
            value,
        });
    }

    /// Sends to every page open on `factory`.
    pub fn to_factory(&self, factory: &str, value: Value) {
        let _ = self.factory(factory).send(value);
    }

    pub fn listen_person(&self, login: &str) -> broadcast::Receiver<Event> {
        self.person(login).subscribe()
    }

    pub fn listen_factory(&self, factory: &str) -> broadcast::Receiver<Value> {
        self.factory(factory).subscribe()
    }

    /// How many pages are open on `factory`.
    pub fn watching(&self, factory: &str) -> usize {
        self.factory(factory).receiver_count()
    }

    /// How many pages of `login` are listening.
    pub fn listening(&self, login: &str) -> usize {
        self.person(login).receiver_count()
    }
}

/// A response body fed from a channel: each message one chunk, the end of
/// the channel the end of the body.
pub struct ChannelBody(pub mpsc::Receiver<Bytes>);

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
