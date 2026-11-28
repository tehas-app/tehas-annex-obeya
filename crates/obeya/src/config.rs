//! What `tehas-obeya serve` reads before it starts anything: its
//! `config.json`, written by `industry obeya create`. The file comes from
//! industry's settings on another machine, so what industry checked is
//! checked again here. Anything missing or malformed is refused, every
//! problem at once, and Obeya does not start (AGENTS rule 4).

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::Path;

use serde::{Deserialize, Serialize};

use obeya_adapters::origin::{authority, host};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub obeya: Obeya,
    pub gateway_url: String,
    pub workshop: WorkshopReach,
    pub industry_version: String,
    pub factories: BTreeMap<String, Factory>,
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
    /// The one origin that may frame this factory's pages. None: no page may.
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

/// An http(s) URL with a host, and no user, query or fragment.
pub fn is_server_url(s: &str) -> bool {
    let Some(rest) = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    !authority.is_empty()
        && !authority.contains('@')
        && !s.contains('?')
        && !s.contains('#')
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn origin_host(s: &str) -> Option<&str> {
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))?;
    match rest.split_once(':') {
        Some((host, port)) => {
            let whole = !port.starts_with('0') && port.bytes().all(|b| b.is_ascii_digit());
            (whole && port.parse::<u16>().is_ok_and(|p| p != 0)).then_some(host)
        }
        None => Some(rest),
    }
}

/// An origin as a browser writes it: http or https, a host of lowercase
/// labels, and a port if any. Nothing else.
pub fn is_origin(s: &str) -> bool {
    origin_host(s).is_some_and(|h| !h.is_empty() && h.len() <= 253 && h.split('.').all(is_name))
}

/// Whether origin `s` names its scheme's own port, which a browser leaves
/// out of `location.origin`.
fn has_default_port(s: &str) -> bool {
    let Some((scheme, rest)) = s.split_once("://") else {
        return false;
    };
    matches!(
        (scheme, rest.rsplit_once(':').map(|(_, p)| p)),
        ("http", Some("80")) | ("https", Some("443"))
    )
}

/// The stage words of a pre-release, as industry names its alphas, betas
/// and release candidates. One rule holds for all three: `<stage>.N`.
const STAGES: [&str; 3] = ["alpha", "beta", "rc"];

/// `X.Y.Z`, numbers only, or a pre-release of it: `X.Y.Z-<stage>.N` for a
/// stage in `STAGES`.
pub fn is_version(s: &str) -> bool {
    let number = |p: &str| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit());
    let (base, pre) = match s.split_once('-') {
        Some((b, p)) => (b, Some(p)),
        None => (s, None),
    };
    let parts: Vec<&str> = base.split('.').collect();
    let base_ok = parts.len() == 3 && parts.iter().all(|p| number(p));
    let pre_ok = match pre {
        None => true,
        Some(p) => match p.split_once('.') {
            Some((stage, n)) => STAGES.contains(&stage) && number(n),
            _ => false,
        },
    };
    base_ok && pre_ok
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
        !has_default_port(&o.url),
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
    check(
        is_version(&c.industry_version),
        "industry_version is not X.Y.Z",
    );
    check(!c.factories.is_empty(), "no factory is named");
    for (name, f) in &c.factories {
        let problem = |what: &str| format!("factory {name:?}: {what}");
        if !is_name(name) {
            out.push(problem("not a factory's name"));
        }
        if let Some(d) = &f.dashboard {
            if !is_origin(d) {
                out.push(problem("dashboard is not an origin"));
            } else if host(d) == host(&o.url) {
                out.push(problem("dashboard is on Obeya's own host"));
            }
        }
    }
    out
}
