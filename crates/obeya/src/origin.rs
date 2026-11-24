//! An origin's parts, as both the config's check and industry's adapter
//! read them: the one reading, so they never differ.

/// The host and port of an origin, as a `Host` header names it.
pub fn authority(origin: &str) -> Option<&str> {
    let (scheme, rest) = origin.split_once("://")?;
    (matches!(scheme, "http" | "https") && !rest.is_empty() && !rest.contains(['/', '?', '#', '@']))
        .then_some(rest)
}

/// The host of an origin, without its scheme and port.
pub(crate) fn host(origin: &str) -> &str {
    let rest = origin.split_once("://").map_or(origin, |(_, r)| r);
    rest.split(':').next().unwrap_or(rest)
}
