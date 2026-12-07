//! What `tehas-obeya serve` reads before it starts anything: its
//! `config.json`, written by `industry obeya create`. The file comes from
//! industry's settings on another machine, so what industry checked is
//! checked again here. Anything missing or malformed is refused, every
//! problem at once, and Obeya does not start (AGENTS rule 4).

use std::collections::BTreeMap;
use std::fmt;
use std::net::SocketAddr;
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};

use obeya_adapters::origin::{authority, host_port, names_default_port, url_authority};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub obeya: Obeya,
    pub gateway_url: String,
    pub workshop: WorkshopReach,
    /// A legacy key, accepted and ignored since the 2.0 alpha page rip-out,
    /// removed by issue #476.
    pub industry_version: String,
    pub factories: BTreeMap<String, Factory>,
    /// The API versions industry serves, by the API's name (issue #559).
    /// Absent from an older industry's file. A name Obeya does not know is
    /// kept, so industry may add an API without stopping a running Obeya;
    /// nothing reads the versions yet.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "industry_apis"
    )]
    pub industry_apis: BTreeMap<String, ApiVersion>,
}

/// An API's version, `major.minor`: two whole numbers joined by one dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ApiVersion {
    pub major: u32,
    pub minor: u32,
}

impl FromStr for ApiVersion {
    type Err = ();

    /// Digits only on each side, no sign, space or leading zero, so the
    /// value written back is the one read.
    fn from_str(s: &str) -> Result<ApiVersion, ()> {
        let number = |part: &str| {
            let plain = !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (part == "0" || !part.starts_with('0'));
            plain.then(|| part.parse::<u32>().ok()).flatten().ok_or(())
        };
        let (major, minor) = s.split_once('.').ok_or(())?;
        Ok(ApiVersion {
            major: number(major)?,
            minor: number(minor)?,
        })
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl Serialize for ApiVersion {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ApiVersion {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<ApiVersion, D::Error> {
        let s = String::deserialize(d)?;
        s.parse()
            .map_err(|()| D::Error::custom(format!("{s:?} is not a version major.minor")))
    }
}

/// `industry_apis`, refused with the rest of the file when it is not a map
/// or any version in it is not `major.minor`. The message names the key and
/// every bad entry at once.
fn industry_apis<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, ApiVersion>, D::Error> {
    let serde_json::Value::Object(map) = serde_json::Value::deserialize(d)? else {
        return Err(D::Error::custom(
            "industry_apis is not a map of API names to versions",
        ));
    };
    let mut apis = BTreeMap::new();
    let mut bad = Vec::new();
    for (name, value) in map {
        match value.as_str().map(str::parse::<ApiVersion>) {
            Some(Ok(version)) => {
                apis.insert(name, version);
            }
            _ => bad.push(format!("{name:?} is {value}")),
        }
    }
    if bad.is_empty() {
        Ok(apis)
    } else {
        Err(D::Error::custom(format!(
            "industry_apis: a version is not major.minor: {}",
            bad.join(", ")
        )))
    }
}

/// Industry's `settings::Obeya`, serialized.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Obeya {
    pub listen: SocketAddr,
    /// How people's browsers reach Obeya: an origin.
    pub url: String,
    pub model: String,
    pub pool: String,
    pub limits: Limits,
    #[serde(default)]
    pub attachments: bool,
    #[serde(default)]
    pub memory: MemoryKind,
    /// Obeya's experimental parts, off by default: today a ticket's debug
    /// output and filing it as an issue (D17). Anything but a JSON boolean
    /// is refused with the rest of the file.
    #[serde(default)]
    pub experimental: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub messages_per_10_minutes: u32,
    pub tokens_per_person_per_day: u64,
}

impl Limits {
    /// The keys' names, which a refused message names its limit by.
    pub const MESSAGES: &'static str = "messages_per_10_minutes";
    pub const TOKENS: &'static str = "tokens_per_person_per_day";
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            messages_per_10_minutes: 30,
            tokens_per_person_per_day: 2_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryKind {
    #[default]
    Local,
    Vipune,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkshopReach {
    /// Where the workshop is reached from Obeya's host. http only: the
    /// industry client speaks no TLS, so an https address is refused by
    /// the check below rather than fail every call.
    pub url: String,
    /// The landing site's origin, `[workshop] url`, sent as `Host`.
    pub landing: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Factory {
    /// A legacy key, accepted and ignored since the 2.0 alpha page rip-out,
    /// removed by issue #476.
    pub dashboard: Option<String>,
}

/// The config at `path`, or every problem it has.
pub fn load(path: &Path) -> Result<Config, Vec<String>> {
    let at = path.display();
    let text = std::fs::read_to_string(path).map_err(|e| vec![format!("{at}: {e}")])?;
    let config: Config = serde_json::from_str(&text).map_err(|e| vec![format!("{at}: {e}")])?;
    let problems = problems(&config);
    if problems.is_empty() {
        Ok(config)
    } else {
        Err(problems.into_iter().map(|p| format!("{at}: {p}")).collect())
    }
}

/// A name that can be a DNS label.
fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

/// A model id, as industry's settings name one.
fn is_model(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".:_/-".contains(&b))
}

/// An http(s) URL with a host, and no user, query or fragment. The
/// origin's parts come from the adapter's one reading; only the rules
/// that make an origin acceptable sit here (R1, OB-77g).
pub fn is_server_url(s: &str) -> bool {
    let Some(authority) = url_authority(s) else {
        return false;
    };
    !authority.is_empty()
        && !authority.contains('@')
        && !s.contains('?')
        && !s.contains('#')
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The host of origin `s`, when it is an http(s) origin whose port, if
/// any, is a plain whole port. The reading of the parts is the adapter's;
/// the rules are these.
fn origin_host(s: &str) -> Option<&str> {
    let (host, port) = host_port(s)?;
    let named = port.is_none_or(|p| {
        !p.is_empty()
            && !p.starts_with('0')
            && p.bytes().all(|b| b.is_ascii_digit())
            && p.parse::<u16>().is_ok_and(|p| p != 0)
    });
    named.then_some(host)
}

/// An origin as a browser writes it: http or https, a host of lowercase
/// labels, and a port if any. Nothing else.
pub fn is_origin(s: &str) -> bool {
    origin_host(s).is_some_and(|h| !h.is_empty() && h.len() <= 253 && h.split('.').all(is_name))
}

pub fn problems(c: &Config) -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |ok: bool, what: &str| {
        if !ok {
            out.push(what.to_owned());
        }
    };
    let o = &c.obeya;
    check(
        is_server_url(&c.gateway_url),
        "gateway_url is not an http(s) URL without a user or a query",
    );
    check(o.listen.port() != 0, "obeya listen has no port");
    check(is_origin(&o.url), "obeya url is not an origin");
    check(
        !names_default_port(&o.url),
        "obeya url names its scheme's default port, which a browser leaves out",
    );
    check(is_model(&o.model), "obeya model is not a model id");
    check(is_name(&o.pool), "obeya pool is not a name");
    check(
        o.limits.messages_per_10_minutes != 0 && o.limits.tokens_per_person_per_day != 0,
        "an obeya limit of 0 lets no one in",
    );
    check(
        o.memory == MemoryKind::Local,
        "the vipune memory is not built yet",
    );
    check(
        is_server_url(&c.workshop.url),
        "workshop url is not an http(s) URL without a user or a query",
    );
    check(
        !c.workshop.url.starts_with("https://"),
        "workshop url is https, which is not supported yet: the workshop address must be http",
    );
    check(
        is_origin(&c.workshop.landing) && authority(&c.workshop.landing).is_some(),
        "workshop landing is not an origin",
    );
    check(!c.factories.is_empty(), "no factory is named");
    for name in c.factories.keys() {
        let problem = |what: &str| format!("factory {name:?}: {what}");
        if !is_name(name) {
            out.push(problem("not a factory's name"));
        }
    }
    out
}
