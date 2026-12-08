//! Chat ids, ticket numbers, the factory's page address, and where text
//! names them.

/// The letters and digits of a chat id: no i, l, o, 0 or 1, which read
/// alike.
const CHAT_ID_CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
const CHAT_ID_LEN: usize = 9;

/// A new chat id from a source of random numbers: nine letters and digits
/// with no i, l, o, 0 or 1, at least one a letter, so it never reads as a
/// ticket.
pub fn chat_id(mut next: impl FnMut() -> u32) -> String {
    loop {
        let id: String = (0..CHAT_ID_LEN)
            .map(|_| {
                let i = usize::try_from(next()).unwrap_or(0) % CHAT_ID_CHARS.len();
                char::from(CHAT_ID_CHARS[i])
            })
            .collect();
        if is_chat_id(&id) {
            return id;
        }
    }
}

pub fn is_chat_id(s: &str) -> bool {
    s.len() == CHAT_ID_LEN
        && s.bytes().all(|b| CHAT_ID_CHARS.contains(&b))
        && s.bytes().any(|b| b.is_ascii_lowercase())
}

/// A ticket number in a path: 1 to 999999999, no leading zero.
pub fn ticket_number(s: &str) -> Option<u64> {
    (!s.is_empty() && s.len() <= 9 && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// The chat ids a message mentions as `#k7m2q9x4a` or `Name#k7m2q9x4a`,
/// each once, in order. Only the id form, as the page links it, so text
/// that cannot be a chat id is not a mention; a mention of someone else's
/// chat is seen too, and refused.
pub fn chat_refs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (at, _) in text.match_indices('#') {
        let rest = &text[at + 1..];
        let word: String = rest
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        if is_chat_id(&word) && !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// The ticket numbers a message mentions as `#123`, each once, in order.
pub fn ticket_refs(text: &str) -> Vec<u64> {
    let mut out = Vec::new();
    for (at, _) in text.match_indices('#') {
        let rest = &text[at + 1..];
        let word: String = rest
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        if (2..=9).contains(&word.len())
            && word.bytes().all(|b| b.is_ascii_digit())
            && let Ok(n) = word.parse::<u64>()
            && !out.contains(&n)
        {
            out.push(n);
        }
    }
    out
}

/// Whether `words` are a ticket number or a chat id, which match exactly
/// only.
pub fn exact_only(words: &str) -> bool {
    let w = words.trim().trim_start_matches('#');
    (!w.is_empty() && w.bytes().all(|b| b.is_ascii_digit())) || is_chat_id(w)
}

/// A factory's base address, the form industry's bridge fragment menu link
/// carries, industry's contract. Obeya answers Not found there since the
/// 2.0 alpha page rip-out and the fragment's menu has been empty since
/// 2.0.0-rc.2; the address is kept for the menu item that returns when
/// industry's shell frames Obeya's embedded UI plugin, and is written here
/// alone.
pub fn page_base(factory: &str) -> String {
    format!("/f/{factory}/")
}
