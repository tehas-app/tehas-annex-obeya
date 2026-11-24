//! Secrets hidden from what Obeya hands over as text: the debug output and
//! what it files (D17). The same rules as industry's console masking
//! (tehas-industry `workshop::console::mask_secrets`), so a value one hides
//! the other hides too. Pure.

use std::ops::Range;

use serde_json::Value;

/// What stands where a secret was.
const HIDDEN: &str = "[hidden]";

/// Every string in `v`, its keys left as they are, masked by
/// [`mask_secrets`], and the value of a field whose name names a secret
/// (`{"token": "..."}`) hidden whole when it is a string, number or
/// boolean: the rules on text never see a field's name.
pub(crate) fn mask_value(v: &mut Value) {
    match v {
        Value::String(s) => *s = mask_secrets(s),
        Value::Array(items) => items.iter_mut().for_each(mask_value),
        Value::Object(fields) => {
            for (k, f) in fields.iter_mut() {
                if names_secret(k)
                    && matches!(f, Value::String(_) | Value::Number(_) | Value::Bool(_))
                {
                    *f = Value::String(HIDDEN.to_owned());
                } else {
                    mask_value(f);
                }
            }
        }
        _ => {}
    }
}

/// The prefixes of known token shapes, and how long the rest must be to
/// count as one.
const SHAPES: &[(&str, usize)] = &[
    ("github_pat_", 16),
    ("ghp_", 16),
    ("gho_", 16),
    ("ghu_", 16),
    ("ghs_", 16),
    ("ghr_", 16),
    ("glpat-", 16),
    ("xoxb-", 10),
    ("xoxp-", 10),
    ("sk-", 16),
    ("AKIA", 16),
];

/// The last words of a name that names a secret: `GITHUB_TOKEN`, `apiKey`,
/// `"password"`, `--secret`.
const NAMES: &[&str] = &[
    "token",
    "password",
    "passwd",
    "pwd",
    "secret",
    "key",
    "apikey",
    "credential",
    "credentials",
];

/// `text` with each value that looks secret replaced by [`HIDDEN`], line by
/// line: the value of a name that names a secret (`TOKEN=...`, `"password":
/// "..."`, `--token ...`), an `Authorization` header's whole value, what
/// follows `Bearer`, a password in an address, and known token shapes.
pub(crate) fn mask_secrets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&mask_line(line));
    }
    out
}

fn mask_line(line: &str) -> String {
    let mut hide = Vec::new();
    hide.extend(assignments(line));
    hide.extend(flags(line));
    hide.extend(bearers(line));
    hide.extend(userinfo(line));
    hide.extend(shapes(line));
    if hide.is_empty() {
        return line.to_owned();
    }
    hide.sort_by_key(|r| (r.start, r.end));
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    for r in hide {
        if r.end <= at {
            continue;
        }
        let start = r.start.max(at);
        out.push_str(&line[at..start]);
        if start == r.start || !out.ends_with(HIDDEN) {
            out.push_str(HIDDEN);
        }
        at = r.end;
    }
    out.push_str(&line[at..]);
    out
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-')
}

/// Whether the name `name` names a secret: its last word is one of
/// [`NAMES`], or ends in a word that can only name one.
fn names_secret(name: &str) -> bool {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut lower_before = false;
    for c in name.chars() {
        if matches!(c, '_' | '-' | '.') {
            words.push(std::mem::take(&mut word));
            lower_before = false;
            continue;
        }
        if c.is_ascii_uppercase() && lower_before {
            words.push(std::mem::take(&mut word));
        }
        lower_before = c.is_ascii_lowercase() || c.is_ascii_digit();
        word.push(c.to_ascii_lowercase());
    }
    words.push(word);
    let Some(last) = words.into_iter().rev().find(|w| !w.is_empty()) else {
        return false;
    };
    NAMES.contains(&last.as_str())
        || ["token", "password", "secret", "apikey"]
            .iter()
            .any(|w| last.ends_with(w))
}

/// The value that starts at or after `from`: quoted to its closing quote,
/// else up to a space or a mark that ends a value. None when it is empty.
fn value_at(line: &str, from: usize) -> Option<Range<usize>> {
    let rest = &line[from..];
    let skipped = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    let mut s = from + skipped;
    let tail = &line[s..];
    let quote = tail
        .strip_prefix('\\')
        .unwrap_or(tail)
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\''));
    let end = if let Some(q) = quote {
        s += tail.find(q)? + 1;
        let close = line[s..].find(q).map_or(line.len(), |i| s + i);
        close - usize::from(line[s..close].ends_with('\\'))
    } else {
        line[s..]
            .find(|c: char| c.is_whitespace() || ",;\"'`)}]&|<>".contains(c))
            .map_or(line.len(), |i| s + i)
    };
    (end > s).then_some(s..end)
}

/// `NAME=value`, `name: value` and `"name": "value"`, and an
/// `Authorization` header's whole value.
fn assignments(line: &str) -> Vec<Range<usize>> {
    let mut hide = Vec::new();
    for (i, c) in line.char_indices() {
        if c != '=' && c != ':' {
            continue;
        }
        let after = &line[i + 1..];
        if c == ':' && (after.starts_with(':') || after.starts_with("//")) {
            continue;
        }
        if c == ':' && line[..i].ends_with(':') {
            continue;
        }
        let before = line[..i].trim_end_matches([' ', '\t']);
        let before = before.trim_end_matches(['"', '\'']);
        let before = before.trim_end_matches('\\');
        let start = before
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_name(*c))
            .last()
            .map_or(before.len(), |(j, _)| j);
        let name = before[start..].trim_start_matches('-');
        // A password in an address is the address's to hide.
        if name.is_empty() || before[..start].ends_with("://") {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower == "authorization" || lower == "proxy-authorization" {
            let s = i + 1 + (after.len() - after.trim_start().len());
            let tail = &line[s..];
            let len = tail.find(['"', '\'']).unwrap_or(tail.len());
            let end = s + tail[..len].trim_end().len();
            if end > s {
                hide.push(s..end);
            }
        } else if names_secret(name)
            && let Some(r) = value_at(line, i + 1)
        {
            hide.push(r);
        }
    }
    hide
}

/// `--token value`, a flag that names a secret followed by its value.
fn flags(line: &str) -> Vec<Range<usize>> {
    let mut hide = Vec::new();
    let mut at = 0;
    while let Some(i) = line[at..].find("--").map(|i| at + i) {
        at = i + 2;
        if line[..i]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace())
        {
            continue;
        }
        let name_end = line[at..]
            .find(|c: char| !is_name(c))
            .map_or(line.len(), |j| at + j);
        let name = &line[at..name_end];
        if !line[name_end..].starts_with(' ') || !names_secret(name) {
            continue;
        }
        if line[name_end..].trim_start().starts_with('-') {
            continue;
        }
        if let Some(r) = value_at(line, name_end) {
            hide.push(r);
        }
    }
    hide
}

/// The shortest word after `Bearer` taken for a token, so prose such as
/// "the bearer of" stays.
const BEARER_MIN: usize = 8;

/// What follows `Bearer`, as an authorization says it.
fn bearers(line: &str) -> Vec<Range<usize>> {
    const SCHEME: &str = "bearer ";
    // ASCII lowering keeps every byte where it was.
    let lower = line.to_ascii_lowercase();
    let mut hide = Vec::new();
    let mut at = 0;
    while let Some(i) = lower[at..].find(SCHEME).map(|i| at + i) {
        at = i + SCHEME.len();
        if lower[..i].chars().next_back().is_some_and(is_word) {
            continue;
        }
        let s = at + (line[at..].len() - line[at..].trim_start().len());
        let end = line[s..]
            .find(|c: char| c.is_whitespace() || "\"'`,;".contains(c))
            .map_or(line.len(), |j| s + j);
        if end >= s + BEARER_MIN {
            hide.push(s..end);
        }
    }
    hide
}

/// The password of `scheme://user:password@host`.
fn userinfo(line: &str) -> Vec<Range<usize>> {
    let mut hide = Vec::new();
    let mut at = 0;
    while let Some(i) = line[at..].find("://").map(|i| at + i) {
        at = i + 3;
        let authority_end = line[at..]
            .find(|c: char| c == '/' || c.is_whitespace() || "\"'`".contains(c))
            .map_or(line.len(), |j| at + j);
        let authority = &line[at..authority_end];
        if let Some(a) = authority.rfind('@')
            && let Some(c) = authority[..a].find(':')
            && a > c + 1
        {
            hide.push(at + c + 1..at + a);
        }
    }
    hide
}

/// Words in a known token shape, whole.
fn shapes(line: &str) -> Vec<Range<usize>> {
    let mut hide = Vec::new();
    let mut at = 0;
    while at < line.len() {
        let Some(c) = line[at..].chars().next() else {
            break;
        };
        if !is_word(c) {
            at += c.len_utf8();
            continue;
        }
        let end = line[at..]
            .find(|c: char| !is_word(c))
            .map_or(line.len(), |j| at + j);
        let word = &line[at..end];
        if SHAPES
            .iter()
            .any(|(p, min)| word.strip_prefix(p).is_some_and(|r| r.len() >= *min))
        {
            hide.push(at..end);
        }
        at = end;
    }
    hide
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_secrets_are_hidden() {
        for (line, shown) in [
            ("GITHUB_TOKEN=abc123", "GITHUB_TOKEN=[hidden]"),
            ("export API_KEY='a b c'", "export API_KEY='[hidden]'"),
            (
                r#"{"password": "hunter2", "user": "j"}"#,
                r#"{"password": "[hidden]", "user": "j"}"#,
            ),
            ("--token abc --verbose", "--token [hidden] --verbose"),
        ] {
            assert_eq!(mask_secrets(line), shown, "{line}");
        }
    }

    #[test]
    fn names_that_are_not_secrets_stay() {
        for line in [
            "max_tokens: 4096",
            "keyboard=us",
            "a basic test",
            "the bearer of news",
        ] {
            assert_eq!(mask_secrets(line), line, "{line}");
        }
    }

    #[test]
    fn headers_bearers_addresses_and_shapes_are_hidden() {
        let ghp = format!("ghp_{}", "a".repeat(36));
        assert_eq!(
            mask_secrets("Authorization: Bearer abc.def"),
            "Authorization: [hidden]"
        );
        assert_eq!(
            mask_secrets("sent Bearer abc.def.ghi ok"),
            "sent Bearer [hidden] ok"
        );
        assert_eq!(
            mask_secrets("git clone https://x-access-token:abc@github.com/a/b"),
            "git clone https://x-access-token:[hidden]@github.com/a/b"
        );
        assert_eq!(
            mask_secrets(&format!("pushed with {ghp}")),
            "pushed with [hidden]"
        );
        let mut v = serde_json::json!({"a": [format!("t {ghp}")], "b": {"c": ghp}});
        mask_value(&mut v);
        assert!(!v.to_string().contains("ghp_a"), "{v}");
    }
}
