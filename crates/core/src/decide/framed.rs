//! Whether this Obeya serves the framed version a relayed call names.
//! Industry's shell frames the room at a versioned address and sends that
//! version with each call it relays; a version this Obeya does not serve
//! is a page loaded before an upgrade, which is told to load again. A call
//! that names none is served: industry sends none while its view site
//! serves no versioned paths.

/// True when `framed`, the version a call names, is `own`, the one this
/// Obeya serves, with or without one leading lowercase `v` (a release's
/// tag and its version are the same), or when the call names none.
/// Anything else is another version: the words are compared whole.
#[must_use]
pub fn serves(framed: Option<&str>, own: &str) -> bool {
    framed.is_none_or(|v| v.strip_prefix('v').unwrap_or(v) == own)
}
