//! Which framed version a relayed call may name: the one this Obeya
//! serves, or none at all, as industry sends none until its view site
//! serves versioned paths.

use obeya_core::decide::framed::serves;

#[test]
fn a_call_that_names_no_framed_version_is_served() {
    assert!(serves(None, "2.1.0"));
}

#[test]
fn the_version_this_obeya_serves_is_served() {
    assert!(serves(Some("2.1.0"), "2.1.0"));
    assert!(serves(Some("2.1.0-rc.1"), "2.1.0-rc.1"));
}

#[test]
fn any_other_version_is_not() {
    for other in [
        "2.0.0",
        "2.1.1",
        "2.1.0-rc.1",
        "v2.1.0",
        "2.1",
        "",
        " 2.1.0",
    ] {
        assert!(!serves(Some(other), "2.1.0"), "{other:?}");
    }
}
