//! The tests of decide's tickets: Obeya's ticket row from industry's list,
//! and where a ready ticket can be tried.

use obeya_core::decide::{self, state::Stage};
use serde_json::json;

use crate::common::tickets;

#[test]
fn tickets_read_from_industry_with_frozen_epics() {
    let (list, at) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    assert_eq!(at.as_deref(), Some("2026-11-18T12:00:00Z"));
    let get = |n: u64| list.iter().find(|t| t.n == n).unwrap().clone();
    // 419 is built, so its epic 415 and the epic's other part 418 are frozen.
    assert!(get(419).frozen);
    assert!(get(418).frozen);
    assert!(get(415).frozen);
    assert!(!get(431).frozen);
    assert!(get(440).frozen);
    assert_eq!(get(431).stage, Some(Stage::Stop));
    assert_eq!(get(418).release.as_deref(), Some("current"));
    assert!(get(418).urgent && get(418).asked);
    // The issue's labels as industry's row has them, for the logbook.
    assert_eq!(get(415).labels, ["epic"]);
    assert!(get(431).labels.is_empty());
    assert!(crate::common::tickets_in(&json!({"no": 1}), &crate::common::places()).is_none());
}

pub(super) fn preview(url: Option<&str>, state: &str) -> obeya_core::answers::Preview {
    obeya_core::answers::Preview {
        url: url.map(str::to_owned),
        state: state.to_owned(),
    }
}

pub(super) fn link(url: &str) -> decide::tickets::TryIt {
    decide::tickets::try_it(Some(&preview(Some(url), "serving"))).unwrap()
}

#[test]
fn a_link_to_try_is_only_a_serving_preview_at_a_web_address() {
    let up = preview(Some("https://uat-512.acme.tehas/"), "serving");
    assert_eq!(
        decide::tickets::try_it(Some(&up)),
        Some(decide::tickets::TryIt {
            url: "https://uat-512.acme.tehas/".into(),
            host: "uat-512.acme.tehas".into()
        })
    );
    // As reported: http stays http, a port is part of the host shown.
    assert_eq!(
        link("http://Preview.Example:8443/a?b#c").host,
        "preview.example:8443"
    );
    assert_eq!(link("https://[::1]:9000/").host, "[::1]:9000");
    // No preview, not serving, or no address: no link.
    assert_eq!(decide::tickets::try_it(None), None);
    assert_eq!(
        decide::tickets::try_it(Some(&preview(Some("https://a.example/"), "building"))),
        None
    );
    assert_eq!(
        decide::tickets::try_it(Some(&preview(None, "serving"))),
        None
    );
    for bad in [
        "",
        "uat-512.acme.tehas",
        "//uat-512.acme.tehas/",
        "ftp://uat.example/",
        "javascript:alert(1)",
        "https://",
        "https:///path",
        "https://user@uat.example/",
        "https://uat.example/a b",
        "https://uat.example/\"x",
        "https://uat.example/<x>",
        "https://uat.example\\x/",
        "https://uat.example/`",
        "https://-uat.example/",
        "https://uat..example/",
        "https://uat.example:/",
        "https://uat.example:99999999/",
        "https://uat_1.example/",
        "https://[zz]/",
    ] {
        assert_eq!(
            decide::tickets::try_it(Some(&preview(Some(bad), "serving"))),
            None,
            "{bad}"
        );
    }
}
