//! A person's commands: the built-in ones, and the names and definitions
//! of their own.

pub const BUILTIN: [(&str, &str); 6] = [
    ("new", "Start a new ticket"),
    ("needs", "What needs me"),
    ("status", "How the next release is going"),
    ("find", "Search chats and tickets: /find words"),
    ("define", "Define a command: /define name: what it does"),
    ("commands", "See and manage commands"),
];

/// The longest a command's name may be; the page's fields take the same.
const NAME_CHARS: usize = 32;
/// The most characters of what a command does, as a person saves it.
pub const TEXT_CHARS: usize = 2000;
/// Why a name that is not a command name is refused, as the person reads it.
pub const NAME_RULE: &str = "Use lowercase letters, digits and dashes, and a name not built in.";

/// A command's name: lowercase letters, digits and dashes, a letter first,
/// at most `NAME_CHARS` long, and not a built-in one.
pub fn is_command_name(s: &str) -> bool {
    let mut b = s.bytes();
    s.len() <= NAME_CHARS
        && b.next().is_some_and(|c| c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !BUILTIN.iter().any(|(n, _)| *n == s)
}

/// `/name rest` as (name, rest), when the text starts with a command.
pub fn command_of(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('/')?;
    let end = rest
        .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
        .unwrap_or(rest.len());
    let name = &rest[..end];
    let first_ok = name.bytes().next().is_some_and(|c| c.is_ascii_lowercase());
    first_ok.then(|| (name, rest[end..].trim()))
}

/// `/define name: text` as (name, text).
pub fn definition(arg: &str) -> Option<(&str, &str)> {
    let (name, text) = arg.split_once(':')?;
    let (name, text) = (name.trim(), text.trim());
    let mut b = name.bytes();
    let ok = b.next().is_some_and(|c| c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    (ok && !text.is_empty()).then_some((name, text))
}
