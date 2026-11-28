//! An origin's parts, as both the config's check and industry's adapter
//! read them: the one reading, so they never differ. The config's checks
//! ask these for every split of an origin (OB-77g); they keep their own
//! rules and never read an origin by a rule of their own.

/// The scheme of an http(s) origin or URL, and what comes after `://`.
/// None for any other shape, so no reader splits an origin its own way.
pub fn parts(origin: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = origin.split_once("://")?;
    matches!(scheme, "http" | "https").then_some((scheme, rest))
}

/// The host and port of an origin, as a `Host` header names it.
pub fn authority(origin: &str) -> Option<&str> {
    let (_, rest) = parts(origin)?;
    (!rest.is_empty() && !rest.contains(['/', '?', '#', '@'])).then_some(rest)
}

/// The host of an origin, without its scheme and port.
pub fn host(origin: &str) -> &str {
    let rest = origin.split_once("://").map_or(origin, |(_, r)| r);
    rest.split(':').next().unwrap_or(rest)
}

/// An origin's host and the port it names: the one reading of where they
/// split. The port is `Some` only when the origin names one.
pub fn host_port(origin: &str) -> Option<(&str, Option<&str>)> {
    let (_, rest) = parts(origin)?;
    Some(
        rest.split_once(':')
            .map_or((rest, None), |(h, p)| (h, Some(p))),
    )
}

/// The authority of a URL: what comes after the scheme and before any
/// path. An origin must carry no path, query or fragment; a server's URL
/// may, and this reads its authority all the same.
pub fn url_authority(origin: &str) -> Option<&str> {
    let (_, rest) = parts(origin)?;
    Some(rest.split('/').next().unwrap_or(""))
}

/// Whether origin `s` names its scheme's own port, which a browser leaves
/// out of `location.origin`.
pub fn names_default_port(origin: &str) -> bool {
    let Some((scheme, rest)) = parts(origin) else {
        return false;
    };
    matches!(
        (scheme, rest.rsplit_once(':').map(|(_, p)| p)),
        ("http", Some("80")) | ("https", Some("443"))
    )
}
