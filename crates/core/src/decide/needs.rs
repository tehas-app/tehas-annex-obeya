//! What needs the person: the rows under "Needs you". The row kinds
//! `ask`, `stop` and `approve` are the page's words, and stay here.

use std::collections::BTreeSet;

use serde::Serialize;

use super::state::{self, Wait};
use super::tickets::Ticket;

/// What the `/needs` says when no row does, as the person reads it.
pub const NOTHING: &str = "Nothing needs you right now.";

/// One row under "Needs you".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Need {
    Ticket {
        kind: &'static str,
        n: u64,
        text: String,
    },
    Chat {
        kind: &'static str,
        cid: String,
        text: String,
        at: i64,
    },
}

/// A chat as the needs see it.
pub struct ChatFacts<'a> {
    pub cid: &'a str,
    pub title: &'a str,
    /// A question of the helper's is open in it.
    pub open_choice: bool,
    /// The helper answered while the person was elsewhere.
    pub unread: bool,
    pub at: i64,
}

/// What needs the person: a ticket they filed or have a chat about that
/// waits on an answer or a person, a ticket of theirs ready for its
/// go-ahead, and a reminder for each of their chats left with a choice
/// open or a decision waiting.
pub fn needs(
    login: &str,
    tickets: &[Ticket],
    watched: &BTreeSet<u64>,
    chats: &[ChatFacts],
) -> Vec<Need> {
    let mut out = Vec::new();
    for t in tickets.iter().filter(|t| !t.is_epic) {
        let theirs = t.author == login;
        let near = theirs || watched.contains(&t.n);
        let Some(wait) = state::waits_on(&t.kind) else {
            continue;
        };
        let kind = match wait {
            Wait::Answer if near => "ask",
            Wait::Person if near => "stop",
            Wait::GoAhead if theirs => "approve",
            _ => continue,
        };
        out.push(Need::Ticket {
            kind,
            n: t.n,
            text: wait.text().to_owned(),
        });
    }
    for c in chats.iter().filter(|c| c.open_choice) {
        let (kind, text) = if c.unread {
            ("decision", "A decision is waiting for you")
        } else {
            ("left", "You left a choice open")
        };
        out.push(Need::Chat {
            kind,
            cid: c.cid.to_owned(),
            text: format!("{text}: {}", c.title),
            at: c.at,
        });
    }
    out
}
