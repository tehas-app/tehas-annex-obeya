//! What a chat is told about its tickets, each thing once: a stage that
//! changed, a preview that came up (A22), and the millwright's actions
//! (A16).

use std::collections::{BTreeMap, BTreeSet};

use super::state;
use super::tickets::{Ticket, TryIt};

/// Tickets whose stage changed between two reads: (number, kind before,
/// kind now). The first read changes nothing, and nor does a read that
/// failed (`unread`) on either side: its stage is not known.
pub fn changes(before: &[Ticket], now: &[Ticket]) -> Vec<(u64, String, String)> {
    let was: BTreeMap<u64, &str> = before
        .iter()
        .filter(|t| !t.unread)
        .map(|t| (t.n, t.kind.as_str()))
        .collect();
    now.iter()
        .filter(|t| !t.unread)
        .filter_map(|t| {
            let old = *was.get(&t.n)?;
            (old != t.kind && state::stage_name(old) != state::stage_name(&t.kind))
                .then(|| (t.n, old.to_owned(), t.kind.clone()))
        })
        .collect()
}

/// Tickets whose view, as the list shows it, changed between two reads:
/// its title, kind, words or freeze. Wider than [`changes`], which is only
/// of stage names. The first read changes nothing.
pub fn moved(before: &[Ticket], now: &[Ticket]) -> Vec<u64> {
    let was: BTreeMap<u64, &Ticket> = before.iter().map(|t| (t.n, t)).collect();
    now.iter()
        .filter(|t| {
            was.get(&t.n).is_some_and(|o| {
                (&o.title, &o.kind, &o.says, o.frozen) != (&t.title, &t.kind, &t.says, t.frozen)
            })
        })
        .map(|t| t.n)
        .collect()
}

/// What a chat is told when ticket `n` is ready to merge: the stage line,
/// and where to try it when its preview is up.
pub fn ready_said(n: u64, try_it: Option<&TryIt>) -> String {
    match try_it {
        Some(t) => format!("#{n} is ready to merge. Try it: {}", t.host),
        None => format!("#{n} is ready to merge."),
    }
}

/// Tickets that stayed ready between two reads and now have a place to try
/// them they did not have before: a preview that came up, or a new address.
/// The first read tells nothing; a ticket that has just reached the ready
/// stage is told by its stage line ([`changes`]).
pub fn previews_up(before: &[Ticket], now: &[Ticket]) -> Vec<(u64, TryIt)> {
    let was: BTreeMap<u64, &Ticket> = before.iter().map(|t| (t.n, t)).collect();
    now.iter()
        .filter_map(|t| {
            let old = was.get(&t.n)?;
            let link = t.try_it.as_ref()?;
            let fresh = state::is_ready(&old.kind)
                && state::is_ready(&t.kind)
                && old.try_it.as_ref().is_none_or(|o| o.url != link.url);
            fresh.then(|| (t.n, link.clone()))
        })
        .collect()
}

/// What a chat's status line told: the ticket it is about, the address to
/// try it at, if any, and whether it told only that a preview came up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told<'a> {
    pub n: u64,
    pub url: Option<&'a str>,
    pub preview_up: bool,
}

/// The addresses a chat was told to try ticket `n` at since the ticket last
/// reached the ready stage, from the chat's status lines in order, newest
/// first. The search goes back over the lines told for a preview that came
/// up and ends at the last stage line about `n`: once a ticket leaves the
/// ready stage and comes back, it is told again.
pub fn told_since_ready(lines: &[Told], n: u64) -> Vec<String> {
    let mut told = Vec::new();
    for s in lines.iter().rev() {
        if s.n != n {
            continue;
        }
        if let Some(url) = s.url {
            told.push(url.to_owned());
        }
        if !s.preview_up {
            break;
        }
    }
    told
}

/// Whether a chat about a ready ticket is told to try it at `link`: once
/// per address, so a preview refreshed at the same address is not told
/// again, and a new pull request at a new address is.
pub fn tell_try(link: &TryIt, told: &[String]) -> bool {
    !told.contains(&link.url)
}

/// One of the millwright's actions in a ticket view (A16), in Obeya's
/// words: what industry says it did, and when, if it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Acted<'a> {
    pub what: &'a str,
    pub at: Option<i64>,
}

/// The millwright's actions in a ticket view (A16) that a chat has not told
/// yet, oldest first, as (key, line). `told` holds the keys of the lines
/// already there. Industry words each action ("The millwright put a hold on
/// this.") and tells it by marker, never by login; Obeya only passes it on,
/// and never hides one.
pub fn millwright_news(acts: &[Acted], told: &BTreeSet<String>) -> Vec<(String, String)> {
    let mut seen = BTreeSet::new();
    acts.iter()
        .filter_map(|a| {
            let what = a.what.trim();
            if what.is_empty() {
                return None;
            }
            let at = a.at.map(|n| n.to_string()).unwrap_or_default();
            let key = format!("{at} {what}");
            (!told.contains(&key) && seen.insert(key.clone())).then(|| (key, what.to_owned()))
        })
        .collect()
}
