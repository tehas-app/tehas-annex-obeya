//! What this Obeya needs of industry, and what it serves for industry to
//! read: each API by its name, at the `major.minor` it needs. The adapter
//! alone knows industry's routes and headers, so it alone says which of
//! industry's APIs they belong to. The gateway is industry's too, and its
//! version rides in the same table.
//!
//! The pull request that first calls a route, reads a field or serves a
//! list that industry added in a later minor moves that API's entry here
//! in the same change.

use std::collections::BTreeMap;

use serde::Serialize;

use obeya_core::decide::apis::ApiVersion;

/// The industry APIs this Obeya calls, sorted by name, each name once:
/// `gateway` for the model calls through the gateway, and `obeya` for
/// every ask at industry's annex door and its headers.
pub const NEEDS: &[(&str, ApiVersion)] = &[
    ("gateway", ApiVersion::new(2, 0)),
    ("obeya", ApiVersion::new(2, 0)),
];

/// The APIs this Obeya serves for industry to read, sorted by name, each
/// name once. None yet.
pub const SERVES: &[(&str, ApiVersion)] = &[];

/// The declaration's own shape version. Only a change in meaning moves it;
/// a new API is a new name in `apis` or `serves`.
pub const REQUIRES: u32 = 1;

/// What `tehas-obeya requires --json` says, and the signed requires asset
/// of a release holds. Its keys come in this order and are always present,
/// even when a map is empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Declaration {
    pub requires: u32,
    pub apis: BTreeMap<&'static str, ApiVersion>,
    pub serves: BTreeMap<&'static str, ApiVersion>,
}

impl Declaration {
    /// This Obeya's declaration: `NEEDS` and `SERVES`.
    pub fn now() -> Declaration {
        Declaration {
            requires: REQUIRES,
            apis: NEEDS.iter().copied().collect(),
            serves: SERVES.iter().copied().collect(),
        }
    }

    /// The declaration as one compact JSON line, without its newline.
    pub fn line(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

#[cfg(test)]
mod tests {
    use super::{Declaration, NEEDS, SERVES};

    #[test]
    fn needs_and_serves_are_sorted_and_name_each_api_once() {
        for table in [NEEDS, SERVES] {
            let names: Vec<&str> = table.iter().map(|&(n, _)| n).collect();
            assert!(
                names.windows(2).all(|w| w[0] < w[1]),
                "sorted, each once: {names:?}"
            );
        }
    }

    #[test]
    fn the_declaration_is_these_exact_bytes() {
        assert_eq!(
            Declaration::now().line().unwrap(),
            r#"{"requires":1,"apis":{"gateway":"2.0","obeya":"2.0"},"serves":{}}"#
        );
    }
}
