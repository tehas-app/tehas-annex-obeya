//! Search by meaning, the small way: a word's stem and the words that mean
//! about the same. Pure: a fixed list and a few endings, no model. A
//! search by words finds what was said; this finds what was meant when it
//! was said with other words.

/// Groups of words that mean about the same, as people ask about work.
pub const GROUPS: [&[&str]; 9] = [
    &[
        "slow",
        "fast",
        "faster",
        "speed",
        "load",
        "quick",
        "performance",
        "lag",
    ],
    &[
        "colour", "colours", "color", "colors", "dark", "theme", "mode", "light",
    ],
    &[
        "limit", "limits", "rate", "requests", "throttle", "quota", "429",
    ],
    &["find", "search", "look", "lookup", "query"],
    &["email", "mail", "report", "weekly", "summary", "newsletter"],
    &["login", "sign", "signin", "password", "account", "auth"],
    &[
        "bug", "broken", "overlaps", "wrong", "error", "fails", "paused",
    ],
    &["export", "spreadsheet", "csv", "download", "excel"],
    &[
        "notify",
        "notification",
        "notifications",
        "alert",
        "finished",
        "tell",
    ],
];

/// Endings taken off a word, longest first: English and Finnish ones.
const ENDINGS: [&str; 22] = [
    "ssa", "ssä", "sta", "stä", "lla", "llä", "lta", "ltä", "lle", "ksi", "ing", "ness", "ies",
    "ed", "es", "er", "ly", "en", "s", "n", "a", "ä",
];

/// The stem of a lowercase word: one ending off, keeping three letters at
/// least.
pub fn stem(word: &str) -> &str {
    for end in ENDINGS {
        if let Some(rest) = word.strip_suffix(end)
            && rest.chars().count() >= 3
        {
            return rest;
        }
    }
    word
}

/// The words related to `word`, without the word itself: those of each
/// group one of whose words starts with it or that it starts with, by the
/// word and by its stem. Words of two letters or fewer match nothing.
pub fn expand(word: &str) -> Vec<String> {
    let word = word.trim().to_lowercase();
    if word.chars().count() < 3 || word.bytes().all(|b| b.is_ascii_digit()) {
        return Vec::new();
    }
    let root = stem(&word).to_owned();
    let mut out: Vec<String> = Vec::new();
    for group in GROUPS {
        let hit = group.iter().any(|x| {
            x.starts_with(word.as_str())
                || word.starts_with(x)
                || (root.chars().count() >= 4
                    && (x.starts_with(root.as_str()) || root.starts_with(x)))
        });
        if hit {
            for x in group {
                if *x != word && x.chars().count() > 2 && !out.iter().any(|o| o == x) {
                    out.push((*x).to_owned());
                }
            }
        }
    }
    out
}
