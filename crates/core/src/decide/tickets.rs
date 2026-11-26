//! Obeya's ticket row from industry's list, frozen work marked on it
//! (A13), and where a ready ticket can be tried (A22).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::releases::Places;
use super::state;
use crate::answers::{Preview, Row, RowState, Tickets};

/// A ticket as Obeya's pages see it: industry's N3 row in Obeya's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ticket {
    pub n: u64,
    pub title: String,
    url: String,
    pub(crate) author: String,
    /// None: the kind could not be read.
    pub stage: Option<state::Stage>,
    pub kind: String,
    pub says: String,
    pub urgent: bool,
    pub frozen: bool,
    pinned: bool,
    pub epic: Option<u64>,
    pub is_epic: bool,
    pub parts: Vec<u64>,
    pub release: Option<String>,
    hold: Option<Hold>,
    pub asked: bool,
    /// Where to try the change, while its pull request's preview is up.
    pub try_it: Option<TryIt>,
    /// The issue's labels, as the tracker has them, for its logbook.
    #[serde(default)]
    pub labels: Vec<String>,
    /// Its open pull requests, so a search by one's number finds it.
    #[serde(default)]
    pub pulls: Vec<u64>,
    /// Industry could not read the ticket: it shows as unreadable.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unread: bool,
    /// Industry read only some of its pull requests: `pulls` is not all.
    #[serde(default, skip_serializing_if = "is_false")]
    pub changes_unread: bool,
}

fn is_false(b: &bool) -> bool {
    !b
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Hold {
    reason: String,
}

/// Obeya's tickets from industry's N3 answer, and when industry read them,
/// with each one's release from `places` (R1). An answer that is not N3's
/// shape does not read as `Tickets`, so it is unreadable as a whole, never
/// read in part.
pub fn tickets_from(read: &Tickets, places: &Places) -> (Vec<Ticket>, Option<String>) {
    let mut out: Vec<Ticket> = read
        .tickets
        .iter()
        .filter(|r| r.issue > 0)
        .cloned()
        .map(last_known)
        .map(|r| Ticket {
            n: r.issue,
            stage: state::stage(&r.state.kind),
            says: crate::plain::says(&r.state.kind, &r.state.says),
            kind: state::kind_of(&r.state.kind, r.state.phase.as_deref()),
            urgent: r.urgent,
            frozen: false,
            pinned: r.pinned,
            epic: r.epic.map(|p| p.epic),
            is_epic: r.is_epic,
            parts: r.parts,
            release: places
                .of(r.issue, r.release.as_deref())
                .map(|s| s.word().to_owned()),
            hold: r.hold.map(|h| Hold { reason: h.reason }),
            asked: r.asked,
            try_it: try_it(r.preview.as_ref()),
            labels: r.labels,
            pulls: r.pulls,
            unread: r.unread,
            changes_unread: r.changes_unread,
            title: r.title,
            url: r.url.unwrap_or_default(),
            author: r.author.unwrap_or_default().to_lowercase(),
        })
        .collect();
    mark_frozen(&mut out);
    (out, read.generated_at.clone())
}

/// A row whose own read failed, as Obeya may show it: who it is (its
/// number, title, address, author, epic, parts and release) and nothing of
/// its state,
/// which is last known, not current (hard rule 4). Its kind is none, so it is
/// unreadable.
fn last_known(r: Row) -> Row {
    if !r.unread {
        return r;
    }
    Row {
        state: RowState {
            kind: String::new(),
            says: String::new(),
            phase: None,
        },
        hold: None,
        labels: Vec::new(),
        pulls: Vec::new(),
        urgent: false,
        pinned: false,
        asked: false,
        preview: None,
        changes_unread: false,
        ..r
    }
}

/// Frozen (A13): a ticket being planned or built, and every ticket of its
/// epic, and the epic itself.
fn mark_frozen(tickets: &mut [Ticket]) {
    let mut busy_epics = BTreeSet::new();
    for t in tickets.iter() {
        if state::own_frozen(&t.kind) {
            if let Some(e) = t.epic {
                busy_epics.insert(e);
            }
            if t.is_epic {
                busy_epics.insert(t.n);
            }
        }
    }
    for t in tickets.iter() {
        if t.is_epic
            && t.parts.iter().any(|p| {
                tickets
                    .iter()
                    .any(|x| x.n == *p && state::own_frozen(&x.kind))
            })
        {
            busy_epics.insert(t.n);
        }
    }
    for t in tickets.iter_mut() {
        t.frozen = state::own_frozen(&t.kind)
            || t.epic.is_some_and(|e| busy_epics.contains(&e))
            || (t.is_epic && busy_epics.contains(&t.n));
    }
}

/// The factory's word for a preview that is up and serving.
pub const PREVIEW_UP: &str = "serving";

/// How many tickets industry could not read, as Obeya says it where it
/// counts them (OB-66). The page says the same words before the numbers
/// (`obeya-store.js`, `leftOutOf`).
pub fn cannot_be_read(k: usize) -> String {
    format!(
        "{k} ticket{} cannot be read now",
        if k == 1 { "" } else { "s" }
    )
}

/// Where to try a ticket's change (A22): the address the factory reported
/// for its pull request's preview, and its host, which the line shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TryIt {
    pub url: String,
    pub host: String,
}

/// The link to try a change, from the preview the factory reports: only
/// while the preview is up, and only an absolute `http` or `https` address
/// with a plain host. Anything else is no link (rule 4); an address is never
/// made from a pattern.
pub fn try_it(preview: Option<&Preview>) -> Option<TryIt> {
    let p = preview?;
    if p.state != PREVIEW_UP {
        return None;
    }
    let url = p.url.as_deref()?;
    let host = web_host(url)?;
    Some(TryIt {
        url: url.to_owned(),
        host,
    })
}

/// The host (with its port, if any) of an absolute `http` or `https`
/// address, lowercased; None for any other address. No user part, no space,
/// quote, angle bracket, backslash or backtick anywhere, and a host of
/// letters, digits, dots and dashes, or an address in brackets.
fn web_host(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || "\"'<>\\`".contains(c))
    {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let (host, port) = if let Some(after) = authority.strip_prefix('[') {
        let close = after.find(']')?;
        let inner = &after[..close];
        if inner.is_empty()
            || !inner
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
        {
            return None;
        }
        (&authority[..close + 2], &after[close + 1..])
    } else {
        match authority.find(':') {
            Some(i) => (&authority[..i], &authority[i..]),
            None => (authority, ""),
        }
    };
    let plain = |h: &str| {
        !h.is_empty()
            && h.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
    };
    if !host.starts_with('[') && !plain(host) {
        return None;
    }
    if !port.is_empty() {
        let digits = port.strip_prefix(':')?;
        if digits.is_empty() || digits.len() > 5 || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
    }
    Some(authority.to_owned())
}
