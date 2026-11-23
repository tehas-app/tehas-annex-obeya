//! Finding by words and by meaning: a better chat for what is said, and
//! the tickets and pieces of text a search finds.

use std::collections::BTreeSet;

use super::refs::exact_only;
use super::tickets::Ticket;
use crate::related;

const STOP: [&str; 20] = [
    "the", "and", "for", "with", "that", "this", "what", "when", "will", "from", "have", "about",
    "into", "there", "should", "could", "would", "does", "chat", "ticket",
];

/// The words of a text that say what it is about: four letters or more,
/// stop words left out, related words added.
fn keywords(text: &str) -> BTreeSet<String> {
    let lower = text.to_lowercase();
    let mut out = BTreeSet::new();
    for word in lower.split(|c: char| !(c.is_ascii_lowercase() || c == 'ä' || c == 'ö')) {
        if word.chars().count() < 4 || STOP.contains(&word) {
            continue;
        }
        out.insert(word.to_owned());
        out.extend(related::expand(word));
    }
    out
}

fn prefix(word: &str, chars: usize) -> &str {
    word.char_indices()
        .nth(chars)
        .map_or(word, |(at, _)| &word[..at])
}

fn fit(words: &BTreeSet<String>, subject: &BTreeSet<String>) -> usize {
    words
        .iter()
        .filter(|w| subject.iter().any(|s| s.starts_with(prefix(w, 5))))
        .count()
}

/// One of the person's chats, as `better_chat` weighs it.
pub struct Subject<'a> {
    pub cid: &'a str,
    /// The ticket's or epic's title (and an epic's parts), or the chat's.
    pub text: String,
}

/// A chat whose subject fits `text` better than the chat `here`: a score
/// of at least 2 and more than here's.
pub fn better_chat<'a>(here: &str, text: &str, chats: &[Subject<'a>]) -> Option<&'a str> {
    let words = keywords(text);
    if words.is_empty() {
        return None;
    }
    let mine = chats
        .iter()
        .find(|c| c.cid == here)
        .map_or(0, |c| fit(&words, &keywords(&c.text)));
    let mut best = None;
    let mut score = 0;
    for c in chats.iter().filter(|c| c.cid != here) {
        let n = fit(&words, &keywords(&c.text));
        if n > score {
            best = Some(c.cid);
            score = n;
        }
    }
    best.filter(|_| score >= 2 && score > mine)
}

/// A ticket found by a search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub n: u64,
    pub related: bool,
    /// The pull request whose number was asked, when the ticket was found
    /// by it.
    pub pull: Option<u64>,
}

fn starts_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric())
    })
}

/// The tickets a search finds: those whose title holds the words, whose
/// number starts with the one asked, or whose pull request is the one
/// asked, then those whose title holds a related word at a word's start,
/// marked related.
pub fn search_tickets(words: &str, tickets: &[Ticket]) -> Vec<Found> {
    let q = words.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let number = q.trim_start_matches('#');
    let asked: Option<u64> = number
        .parse()
        .ok()
        .filter(|_| number.bytes().all(|b| b.is_ascii_digit()));
    let near: Vec<String> = if exact_only(&q) {
        Vec::new()
    } else {
        q.split_whitespace().flat_map(related::expand).collect()
    };
    let mut exact = Vec::new();
    let mut close = Vec::new();
    for t in tickets {
        let title = t.title.to_lowercase();
        let pull = asked.filter(|a| t.pulls.contains(a));
        let hit = title.contains(&q)
            || (asked.is_some() && t.n.to_string().starts_with(number))
            || pull.is_some();
        if hit {
            exact.push(Found {
                n: t.n,
                related: false,
                pull,
            });
        } else if near.iter().any(|w| starts_word(&title, w)) {
            close.push(Found {
                n: t.n,
                related: true,
                pull: None,
            });
        }
    }
    exact.extend(close);
    exact
}

/// A short piece of `text` around `word`: 40 characters before, 70 after.
pub fn snippet(text: &str, word: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = one.chars().collect();
    let lower: Vec<char> = one.to_lowercase().chars().collect();
    let w: Vec<char> = word.to_lowercase().chars().collect();
    let at = if w.is_empty() || lower.len() != chars.len() {
        None
    } else {
        (0..chars.len().saturating_sub(w.len() - 1)).find(|i| lower[*i..].starts_with(&w))
    };
    let Some(at) = at else {
        let cut: String = chars.iter().take(110).collect();
        return if chars.len() > 110 {
            format!("{cut}...")
        } else {
            cut
        };
    };
    let from = at.saturating_sub(40);
    let to = (at + w.len() + 70).min(chars.len());
    let mut out = String::new();
    if from > 0 {
        out.push_str("...");
    }
    out.extend(&chars[from..to]);
    if to < chars.len() {
        out.push_str("...");
    }
    out
}
