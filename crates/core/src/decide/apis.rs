//! Whether the API versions industry serves fit the ones this Obeya
//! needs. An API is named with its version, `major.minor`. A need fits
//! when industry serves the API at the same major and at a minor no lower
//! than the need. An API industry serves and Obeya does not name is
//! ignored, so industry may add an API without an Obeya release.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Serialize, Serializer};

/// An API's version, `major.minor`: two whole numbers joined by one dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ApiVersion {
    pub major: u32,
    pub minor: u32,
}

impl ApiVersion {
    pub const fn new(major: u32, minor: u32) -> ApiVersion {
        ApiVersion { major, minor }
    }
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

/// A needed API that industry does not serve as this Obeya needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// Industry does not serve the API at all.
    Absent { api: String, needs: ApiVersion },
    /// Industry serves another major, above or below.
    Major {
        api: String,
        served: ApiVersion,
        needs: ApiVersion,
    },
    /// Industry serves the major at a lower minor.
    Minor {
        api: String,
        served: ApiVersion,
        needs: ApiVersion,
    },
}

impl fmt::Display for Misfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Misfit::Absent { api, needs } => {
                write!(
                    f,
                    "industry does not serve {api}, this Obeya needs {api} {needs}"
                )
            }
            Misfit::Major { api, served, needs } | Misfit::Minor { api, served, needs } => {
                write!(
                    f,
                    "industry serves {api} {served}, this Obeya needs {api} {needs}"
                )
            }
        }
    }
}

/// Every misfit of `needs` against what industry `served`, at once, or
/// none. A served API that `needs` does not name is ignored.
pub fn fits(
    served: &BTreeMap<String, ApiVersion>,
    needs: &[(&str, ApiVersion)],
) -> Result<(), Vec<Misfit>> {
    let misfits: Vec<Misfit> = needs
        .iter()
        .filter_map(|&(api, needs)| {
            let api = api.to_owned();
            match served.get(&api).copied() {
                None => Some(Misfit::Absent { api, needs }),
                Some(served) if served.major != needs.major => {
                    Some(Misfit::Major { api, served, needs })
                }
                Some(served) if served.minor < needs.minor => {
                    Some(Misfit::Minor { api, served, needs })
                }
                Some(_) => None,
            }
        })
        .collect();
    if misfits.is_empty() {
        Ok(())
    } else {
        Err(misfits)
    }
}

#[cfg(test)]
mod tests {
    use super::{ApiVersion, Misfit, fits};
    use std::collections::BTreeMap;

    const V: fn(u32, u32) -> ApiVersion = ApiVersion::new;

    fn served(apis: &[(&str, ApiVersion)]) -> BTreeMap<String, ApiVersion> {
        apis.iter().map(|&(n, v)| (n.to_owned(), v)).collect()
    }

    #[test]
    fn an_equal_version_fits() {
        assert_eq!(
            fits(&served(&[("obeya", V(2, 0))]), &[("obeya", V(2, 0))]),
            Ok(())
        );
    }

    #[test]
    fn a_higher_industry_minor_fits() {
        assert_eq!(
            fits(&served(&[("obeya", V(2, 3))]), &[("obeya", V(2, 1))]),
            Ok(())
        );
    }

    #[test]
    fn a_lower_industry_minor_is_a_misfit() {
        assert_eq!(
            fits(&served(&[("obeya", V(2, 0))]), &[("obeya", V(2, 1))]),
            Err(vec![Misfit::Minor {
                api: "obeya".into(),
                served: V(2, 0),
                needs: V(2, 1),
            }])
        );
    }

    #[test]
    fn a_higher_or_lower_major_is_a_misfit() {
        for (s, n) in [(V(3, 0), V(2, 0)), (V(1, 9), V(2, 0))] {
            assert_eq!(
                fits(&served(&[("gateway", s)]), &[("gateway", n)]),
                Err(vec![Misfit::Major {
                    api: "gateway".into(),
                    served: s,
                    needs: n,
                }])
            );
        }
    }

    /// Another major at a lower minor is a major misfit, never a minor one:
    /// the major is weighed before the minor.
    #[test]
    fn another_major_at_a_lower_minor_is_a_major_misfit() {
        assert_eq!(
            fits(&served(&[("gateway", V(2, 1))]), &[("gateway", V(1, 4))]),
            Err(vec![Misfit::Major {
                api: "gateway".into(),
                served: V(2, 1),
                needs: V(1, 4),
            }])
        );
    }

    #[test]
    fn an_absent_api_is_a_misfit() {
        assert_eq!(
            fits(&served(&[("obeya", V(2, 0))]), &[("gateway", V(2, 0))]),
            Err(vec![Misfit::Absent {
                api: "gateway".into(),
                needs: V(2, 0),
            }])
        );
    }

    #[test]
    fn an_extra_served_api_is_ignored() {
        let s = served(&[("a2ui", V(7, 4)), ("obeya", V(2, 0)), ("later", V(0, 0))]);
        assert_eq!(fits(&s, &[("obeya", V(2, 0))]), Ok(()));
    }

    #[test]
    fn empty_needs_fit_anything() {
        assert_eq!(fits(&served(&[]), &[]), Ok(()));
        assert_eq!(fits(&served(&[("obeya", V(9, 9))]), &[]), Ok(()));
    }

    #[test]
    fn empty_served_is_a_misfit_for_each_need() {
        assert_eq!(
            fits(&served(&[]), &[("gateway", V(2, 0)), ("obeya", V(2, 0))]),
            Err(vec![
                Misfit::Absent {
                    api: "gateway".into(),
                    needs: V(2, 0),
                },
                Misfit::Absent {
                    api: "obeya".into(),
                    needs: V(2, 0),
                },
            ])
        );
    }

    #[test]
    fn every_misfit_is_returned_at_once() {
        let s = served(&[("gateway", V(3, 0)), ("obeya", V(2, 0))]);
        let e = fits(&s, &[("gateway", V(2, 0)), ("obeya", V(2, 1))]).unwrap_err();
        assert_eq!(
            e,
            vec![
                Misfit::Major {
                    api: "gateway".into(),
                    served: V(3, 0),
                    needs: V(2, 0),
                },
                Misfit::Minor {
                    api: "obeya".into(),
                    served: V(2, 0),
                    needs: V(2, 1),
                },
            ]
        );
    }

    #[test]
    fn a_misfit_names_the_api_and_both_versions() {
        let minor = Misfit::Minor {
            api: "obeya".into(),
            served: V(2, 0),
            needs: V(2, 1),
        };
        assert_eq!(
            minor.to_string(),
            "industry serves obeya 2.0, this Obeya needs obeya 2.1"
        );
        let major = Misfit::Major {
            api: "gateway".into(),
            served: V(3, 0),
            needs: V(2, 0),
        };
        assert_eq!(
            major.to_string(),
            "industry serves gateway 3.0, this Obeya needs gateway 2.0"
        );
        let absent = Misfit::Absent {
            api: "gateway".into(),
            needs: V(2, 0),
        };
        assert_eq!(
            absent.to_string(),
            "industry does not serve gateway, this Obeya needs gateway 2.0"
        );
    }

    #[test]
    fn a_version_is_two_plain_whole_numbers() {
        for ok in ["0.0", "1.0", "2.13", "10.0", "4294967295.0"] {
            let v: ApiVersion = ok.parse().unwrap_or_else(|()| panic!("{ok:?}"));
            assert_eq!(v.to_string(), ok, "written back as read");
            assert_eq!(serde_json::to_string(&v).unwrap(), format!("{ok:?}"));
        }
        assert_eq!("2.13".parse(), Ok(V(2, 13)));
        for bad in [
            "",
            ".",
            "1",
            "1.",
            ".1",
            "1.2.3",
            "01.0",
            "1.00",
            "+1.0",
            "-1.0",
            "1.-0",
            " 1.0",
            "1.0 ",
            "1 .0",
            "1. 0",
            "a.0",
            "1.0x",
            "4294967296.0",
            "1,0",
        ] {
            assert_eq!(bad.parse::<ApiVersion>(), Err(()), "{bad:?}");
        }
    }
}
