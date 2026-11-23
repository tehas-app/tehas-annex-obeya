//! Industry's sentences in Obeya's words. Industry writes for its own pages,
//! where the tracker is GitHub and a wait may be timed; Obeya is
//! tracker-agnostic and names no timings (spec section 7: "Industry's
//! sentences stay industry's"). An industry sentence that reaches the page
//! passes through here first, keeping its meaning. Pure: no network, clock
//! or files.

use serde_json::Value;

use crate::decide::state::is_held;

/// Sentences industry is known to write, each with Obeya's. Matched whole.
const KNOWN: [(&str, &str); 5] = [
    (
        "This factory's tickets are kept on GitHub alone. Change it there.",
        "This factory's tickets are kept in the tracker alone. Change it there.",
    ),
    (
        "Wait a few minutes, then press File again.",
        "The last press may still be filing this ticket. Look for it before pressing File again.",
    ),
    (
        "GitHub does not accept your sign-in. Sign in again.",
        "Sign in to carry on. Your chats are kept.",
    ),
    (
        "The queue has not been read from GitHub yet. Try again in a minute.",
        "The work order has not been read yet. Try again later.",
    ),
    (
        "GitHub did not give a token for the wizard",
        "The tracker cannot be reached just now. Try again later.",
    ),
];

/// Words that name a tracker or its parts, and Obeya's for them. Longer
/// first, so "GitHub's" is taken before "GitHub".
const TRACKER: [(&str, &str); 7] = [
    ("on GitHub", "in the tracker"),
    ("GitHub's", "the tracker's"),
    ("GitHub", "the tracker"),
    ("pull requests", "changes"),
    ("pull request", "change"),
    ("the milestone of", "the release of"),
    ("a milestone", "a release"),
];

const UNITS: [&str; 8] = [
    "second", "minute", "hour", "day", "week", "month", "sec", "min",
];
const BEFORE_TIME: [&str; 6] = ["in", "for", "after", "within", "every", "about"];

/// A word and the punctuation after it.
fn split_word(w: &str) -> (&str, &str) {
    let end = w.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
    w.split_at(end)
}

/// A word that counts: a number, or "a", "an", "a few", "few", "several".
fn is_count(w: &str) -> bool {
    (!w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()))
        || matches!(w, "a" | "an" | "few" | "several" | "some")
}

fn is_unit(w: &str) -> bool {
    let w = w.strip_suffix('s').unwrap_or(w);
    UNITS.contains(&w) || w.is_empty()
}

/// A number with its unit in one word: "15s", "10min".
fn is_short_time(w: &str) -> bool {
    let digits = w.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && matches!(&w[digits..], "s" | "sec" | "min" | "h" | "ms")
}

/// `s` with its timings taken out: "in a minute", "a few minutes", "for 5
/// seconds", "every 15 s". The punctuation after a timing stays, on the word
/// before it.
fn untimed(s: &str) -> String {
    let words: Vec<&str> = s.split_whitespace().collect();
    let low: Vec<String> = words
        .iter()
        .map(|w| split_word(w).0.to_lowercase())
        .collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let mut j = i;
        while j < words.len() && j < i + 2 && is_count(&low[j]) {
            j += 1;
        }
        // The unit's own word: "minutes", or the "s" of "15 s".
        let unit = j > i
            && j < words.len()
            && is_unit(&low[j])
            && !low[j].is_empty()
            && (low[j] != "s" || low[j - 1].bytes().all(|b| b.is_ascii_digit()))
            // "a second time" is no timing; "in a second" is.
            && (!matches!(low[i].as_str(), "a" | "an")
                || j > i + 1
                || out
                    .last()
                    .is_some_and(|w| BEFORE_TIME.contains(&w.to_lowercase().as_str())));
        let end = if unit {
            j
        } else if is_short_time(&low[i]) {
            i
        } else {
            out.push(words[i].to_owned());
            i += 1;
            continue;
        };
        // "in", "for" before it goes with it.
        if out
            .last()
            .is_some_and(|w| BEFORE_TIME.contains(&w.to_lowercase().as_str()))
        {
            out.pop();
        }
        let tail = split_word(words[end]).1;
        if let Some(last) = out.last_mut() {
            last.push_str(tail);
        }
        i = end + 1;
    }
    out.join(" ")
}

/// Each sentence of `s` with its first letter a capital.
fn capitals(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut up = true;
    for c in s.chars() {
        if up && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
            if matches!(c, '.' | '?' | '!' | ':') {
                up = c != ':';
            } else if !c.is_whitespace() {
                up = false;
            }
        }
    }
    out
}

/// Industry's `sentence` as Obeya says it: no tracker named, no timing
/// given, the meaning kept. A sentence with neither comes back as it is.
pub fn sentence(s: &str) -> String {
    let s = s.trim();
    if let Some((_, ours)) = KNOWN.iter().find(|(theirs, _)| *theirs == s) {
        return (*ours).to_owned();
    }
    let mut out = s.to_owned();
    // "GitHub answered 502 to the comment on #432": the status is the
    // tracker's, not the person's to read.
    if let Some(at) = out.find("GitHub answered ") {
        let rest = &out[at + "GitHub answered ".len()..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && rest[digits..].starts_with(" to ") {
            let what = rest[digits + 4..].to_owned();
            out = format!("{}the tracker refused {what}", &out[..at]);
        } else if digits > 0 && rest[digits..].starts_with(" when asked to ") {
            let what = rest[digits + " when asked to ".len()..].to_owned();
            out = format!("{}the tracker would not {what}", &out[..at]);
        }
    }
    for (theirs, ours) in TRACKER {
        out = out.replace(theirs, ours);
    }
    out = unlabelled(&out);
    let timed = untimed(&out);
    let mut out = timed
        .replace(",.", ".")
        .replace("Try again.", "Try again later.")
        .replace("try again.", "try again later.");
    if let Some(rest) = out.strip_prefix("Wait, then ") {
        out = format!("Later, {rest}");
    }
    if !out.is_empty() && !out.ends_with(['.', '?', '!']) && out != s {
        out.push('.');
    }
    if out == s { out } else { capitals(&out) }
}

/// `s` with a plugin's phase named without tehas's prefix (D32): "In
/// audit-review" for industry's "In tehas:p-audit-review". The label is a
/// code name, not the person's to read.
pub fn unlabelled(s: &str) -> String {
    s.replace(crate::decide::state::PHASE_PREFIX, "")
}

/// What a ticket's state says, in Obeya's words. A held ticket's says the
/// hold's reason, which is a person's words, and is kept as it is.
pub fn says(kind: &str, says: &str) -> String {
    if is_held(kind) {
        says.to_owned()
    } else {
        sentence(says)
    }
}

/// An optional sentence at `v[key]`, in Obeya's words.
fn at(v: &mut Value, key: &str) {
    if let Some(s) = v.get(key).and_then(Value::as_str) {
        let plain = sentence(s);
        v[key] = Value::from(plain);
    }
}

/// The sentences of a ticket view that are industry's (N6, N7 act):
/// what the state says, the lock, why a press is greyed out, why a
/// question cannot be answered, what it waits on. A person's words, as the
/// logbook, the ticket's text and a hold's reason, are never changed.
pub fn view(v: &mut Value) {
    if let Some(state) = v
        .get_mut("state")
        .filter(|s| !is_held(s["kind"].as_str().unwrap_or("")))
    {
        at(state, "says");
    }
    at(v, "lock");
    if let Some(q) = v.get_mut("question").filter(|q| q.is_object()) {
        at(q, "why");
    }
    if let Some(w) = v.get_mut("waits").filter(|w| w.is_object()) {
        at(w, "text");
    }
    if let Some(list) = v.get_mut("actions").and_then(Value::as_array_mut) {
        for a in list {
            at(a, "why");
        }
    }
    // The progress line's facts name a plugin's phase by its label.
    let unlabel = |text: Option<&mut Value>| {
        if let Some(text) = text
            && let Some(t) = text
                .as_str()
                .filter(|t| t.contains(crate::decide::state::PHASE_PREFIX))
        {
            *text = Value::from(unlabelled(t));
        }
    };
    let Some(p) = v.get_mut("progress") else {
        return;
    };
    if let Some(list) = p.get_mut("stages").and_then(Value::as_array_mut) {
        for s in list {
            unlabel(s.get_mut("fact").and_then(|f| f.get_mut("text")));
        }
    }
    let rows = p.get_mut("detail").and_then(|d| d.get_mut("rows"));
    for r in rows.and_then(Value::as_array_mut).into_iter().flatten() {
        for c in r.as_array_mut().into_iter().flatten() {
            unlabel(c.get_mut("text"));
        }
    }
}

/// An answer's `said` and `error`, in Obeya's words.
pub fn answer(v: &mut Value) {
    if v.is_object() {
        at(v, "said");
        at(v, "error");
    }
}
