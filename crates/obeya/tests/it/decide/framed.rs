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
    assert!(serves(Some("2.0.0-rc.4"), "2.0.0-rc.4"));
}

#[test]
fn the_same_version_with_one_leading_v_is_served() {
    assert!(serves(Some("v2.1.0"), "2.1.0"));
    assert!(serves(Some("v2.0.0-rc.4"), "2.0.0-rc.4"));
}

#[test]
fn a_near_miss_is_not() {
    for near in [
        "V2.0.0-rc.4",
        "2.0.0-rc.4+x",
        "v2.0.0-rc.4+x",
        "2.0.0-rc.4 ",
        "v2.0.0-rc.4 ",
        " 2.0.0-rc.4",
        "vv2.0.0-rc.4",
        "v",
        "",
    ] {
        assert!(!serves(Some(near), "2.0.0-rc.4"), "{near:?}");
    }
}

#[test]
fn any_other_version_is_not() {
    for other in ["2.0.0", "2.1.1", "2.1.0-rc.1", "v2.1.1", "2.1"] {
        assert!(!serves(Some(other), "2.1.0"), "{other:?}");
    }
}
