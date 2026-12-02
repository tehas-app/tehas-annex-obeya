//! The tests of decide's apis: whether Obeya fits the industry it runs
//! beside, by the core API versions each names. Industry's own fits()
//! (tehas-industry#2105) has the same cases.

use obeya_core::decide::apis::{ApiVersion, Misfit, fits};

const SERVED: &[(&str, ApiVersion)] = &[
    ("obeya", ApiVersion::new(2, 3)),
    ("view-list", ApiVersion::new(2, 0)),
    ("gateway", ApiVersion::new(2, 1)),
];

#[test]
fn the_same_major_and_a_minor_at_least_obeyas_fits() {
    let needs = [
        ("obeya", ApiVersion::new(2, 3)),
        ("gateway", ApiVersion::new(2, 0)),
    ];
    assert_eq!(fits(SERVED, &needs), Ok(()));
}

#[test]
fn an_api_served_and_not_needed_is_no_misfit() {
    assert_eq!(
        fits(SERVED, &[("view-list", ApiVersion::new(2, 0))]),
        Ok(())
    );
    assert_eq!(fits(SERVED, &[]), Ok(()));
}

#[test]
fn a_minor_above_the_served_one_does_not_fit() {
    assert_eq!(
        fits(SERVED, &[("obeya", ApiVersion::new(2, 4))]),
        Err(vec![Misfit::OlderMinor {
            api: "obeya".into(),
            serves: ApiVersion::new(2, 3),
            needs: ApiVersion::new(2, 4),
        }])
    );
}

#[test]
fn another_major_does_not_fit_either_way() {
    for need in [ApiVersion::new(1, 9), ApiVersion::new(3, 0)] {
        assert_eq!(
            fits(SERVED, &[("obeya", need)]),
            Err(vec![Misfit::OtherMajor {
                api: "obeya".into(),
                serves: ApiVersion::new(2, 3),
                needs: need,
            }])
        );
    }
}

#[test]
fn an_api_not_served_does_not_fit() {
    assert_eq!(
        fits(SERVED, &[("a2ui", ApiVersion::new(2, 0))]),
        Err(vec![Misfit::NotServed {
            api: "a2ui".into(),
            needs: ApiVersion::new(2, 0),
        }])
    );
}

#[test]
fn an_api_named_twice_does_not_fit_even_when_both_would() {
    let needs = [
        ("obeya", ApiVersion::new(2, 0)),
        ("obeya", ApiVersion::new(2, 1)),
    ];
    assert_eq!(
        fits(SERVED, &needs),
        Err(vec![Misfit::Twice {
            api: "obeya".into()
        }])
    );
}

#[test]
fn every_misfit_is_said_in_the_order_declared() {
    let needs = [
        ("a2ui", ApiVersion::new(2, 0)),
        ("obeya", ApiVersion::new(2, 0)),
        ("gateway", ApiVersion::new(3, 0)),
    ];
    let said: Vec<String> = fits(SERVED, &needs)
        .unwrap_err()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        said,
        [
            "it needs the a2ui API 2.0, which industry does not serve",
            "it needs the gateway API 3.0, and industry serves 2.1",
        ]
    );
}

#[test]
fn a_version_reads_as_two_plain_numbers() {
    assert_eq!(ApiVersion::parse("2.1"), Some(ApiVersion::new(2, 1)));
    assert_eq!(ApiVersion::parse("0.0"), Some(ApiVersion::new(0, 0)));
    assert_eq!(ApiVersion::parse("10.20"), Some(ApiVersion::new(10, 20)));
    assert_eq!(ApiVersion::new(2, 1).to_string(), "2.1");
}

#[test]
fn anything_else_is_no_version() {
    for s in [
        "",
        "2",
        "2.",
        ".1",
        "2.1.0",
        "v2.1",
        "+2.1",
        "-2.1",
        "02.1",
        "2.01",
        " 2.1",
        "2.1 ",
        "2,1",
        "1234567890.0",
        "2.x",
    ] {
        assert_eq!(ApiVersion::parse(s), None, "{s:?}");
    }
}
