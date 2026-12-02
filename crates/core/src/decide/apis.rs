//! Whether Obeya fits the industry it runs beside, by the core API
//! versions each names (industry's UI layer spec, section 11; #443).
//! Industry serves each API at one `major.minor`; Obeya declares the
//! `major.minor` of each API it needs. It fits when every API it needs is
//! served with the same major and a minor at least its own. Within a major
//! industry's served APIs only add (tehas-industry#2226), so a higher minor
//! holds everything a lower one did. Industry decides the same way with
//! the same cases when it installs Obeya (tehas-industry#2105).
//!
//! Pure (AGENTS rule 5): the served versions are read by the program, from
//! `config.json` and industry's answers; this decides on what was read.

use std::fmt;

/// One API's version, `major.minor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApiVersion {
    pub major: u32,
    pub minor: u32,
}

impl ApiVersion {
    pub const fn new(major: u32, minor: u32) -> ApiVersion {
        ApiVersion { major, minor }
    }

    /// Reads `major.minor`: two numbers of 1 to 9 digits, no sign, no
    /// leading zero but `0` itself, nothing else. Anything else is `None`,
    /// so a version is never guessed.
    pub fn parse(s: &str) -> Option<ApiVersion> {
        let (major, minor) = s.split_once('.')?;
        Some(ApiVersion::new(number(major)?, number(minor)?))
    }
}

fn number(s: &str) -> Option<u32> {
    let digits = !s.is_empty() && s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit());
    let leading_zero = s.len() > 1 && s.starts_with('0');
    if digits && !leading_zero {
        s.parse().ok()
    } else {
        None
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// Why Obeya does not fit, one API at a time, in the order it declares
/// them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// It needs an API industry does not serve.
    NotServed { api: String, needs: ApiVersion },
    /// Industry serves another major.
    OtherMajor {
        api: String,
        serves: ApiVersion,
        needs: ApiVersion,
    },
    /// Industry serves the major at a lower minor than Obeya needs.
    OlderMinor {
        api: String,
        serves: ApiVersion,
        needs: ApiVersion,
    },
    /// It names the same API twice, so what it needs is not one thing.
    Twice { api: String },
}

impl fmt::Display for Misfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Misfit::NotServed { api, needs } => {
                write!(
                    f,
                    "it needs the {api} API {needs}, which industry does not serve"
                )
            }
            Misfit::OtherMajor { api, serves, needs }
            | Misfit::OlderMinor { api, serves, needs } => {
                write!(
                    f,
                    "it needs the {api} API {needs}, and industry serves {serves}"
                )
            }
            Misfit::Twice { api } => write!(f, "it names the {api} API twice"),
        }
    }
}

/// Whether Obeya, needing `needs`, fits an industry that serves
/// `served`. Every misfit is said, not only the first. An API served and
/// not needed is no misfit.
pub fn fits(
    served: &[(&str, ApiVersion)],
    needs: &[(&str, ApiVersion)],
) -> Result<(), Vec<Misfit>> {
    let mut misfits = Vec::new();
    for (i, (api, need)) in needs.iter().enumerate() {
        let api = (*api).to_owned();
        if needs[..i].iter().any(|(earlier, _)| *earlier == api) {
            misfits.push(Misfit::Twice { api });
            continue;
        }
        let need = *need;
        match served.iter().find(|(name, _)| *name == api) {
            None => misfits.push(Misfit::NotServed { api, needs: need }),
            Some((_, serves)) if serves.major != need.major => misfits.push(Misfit::OtherMajor {
                api,
                serves: *serves,
                needs: need,
            }),
            Some((_, serves)) if serves.minor < need.minor => misfits.push(Misfit::OlderMinor {
                api,
                serves: *serves,
                needs: need,
            }),
            Some(_) => {}
        }
    }
    if misfits.is_empty() {
        Ok(())
    } else {
        Err(misfits)
    }
}
