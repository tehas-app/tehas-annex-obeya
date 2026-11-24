//! A chat as one comment on the ticket, within industry's limit.

/// The most one comment on a ticket may take, counted as its bytes once
/// written as a JSON string. Industry takes a comment of 60000 characters
/// in a request of 64 KiB; a text within this fits both, whatever its
/// characters.
pub const COMMENT_BYTES: usize = 60_000;

/// What `text` takes of [`COMMENT_BYTES`]: its length as a JSON string,
/// without the quotes. Escapes are per character, so the parts of a text
/// add up.
fn json_bytes(text: &str) -> usize {
    serde_json::to_string(text).map_or(usize::MAX, |s| s.len().saturating_sub(2))
}

/// Whether `text` fits in one comment on a ticket.
pub fn comment_fits(text: &str) -> bool {
    json_bytes(text) <= COMMENT_BYTES
}

/// A chat as one logbook comment, added by `login`: each `(name, text)` as
/// a paragraph. A chat too long for one comment keeps its newest lines and
/// says the earlier ones are left out, so posting it never fails on its
/// length.
pub fn logbook(login: &str, said: &[(String, String)]) -> String {
    let head = format!("A chat about this ticket, added by @{login}:\n");
    let cut = "\n(The earlier lines are left out.)\n";
    let parts: Vec<String> = said
        .iter()
        .filter(|(_, t)| !t.trim().is_empty())
        .map(|(who, t)| format!("\n**{who}**: {}\n", t.trim()))
        .collect();
    let whole = json_bytes(&head) + parts.iter().map(|p| json_bytes(p)).sum::<usize>();
    if whole <= COMMENT_BYTES {
        return head + &parts.concat();
    }
    let end = "\u{2026}\n";
    let mut room = COMMENT_BYTES.saturating_sub(json_bytes(&head) + json_bytes(cut));
    let mut kept: Vec<String> = Vec::new();
    for p in parts.iter().rev() {
        let b = json_bytes(p);
        if b <= room {
            room -= b;
            kept.push(p.clone());
            continue;
        }
        if kept.is_empty() {
            // The newest line alone is too long: its start is kept.
            room = room.saturating_sub(json_bytes(end));
            let mut part = String::new();
            for ch in p.chars() {
                let c = json_bytes(ch.encode_utf8(&mut [0; 4]));
                if c > room {
                    break;
                }
                room -= c;
                part.push(ch);
            }
            part.push_str(end);
            kept.push(part);
        }
        break;
    }
    kept.reverse();
    head + cut + &kept.concat()
}
