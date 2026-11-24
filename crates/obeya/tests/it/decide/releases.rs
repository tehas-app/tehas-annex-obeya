//! The tests of decide's releases: where a ticket sits among the releases.

use obeya::decide;
use serde_json::{Value, json};

#[test]
fn an_epic_never_goes_into_the_current_release() {
    assert_eq!(
        decide::releases::epic_refused(Some(415), Some("next"), "current").as_deref(),
        Some(
            "Epic #415 goes to the next release or later: the current release takes bugs and chores only."
        )
    );
    assert!(decide::releases::epic_refused(Some(415), None, "current").is_some());
    // One already there moves within it or out; elsewhere an epic goes anywhere.
    assert_eq!(
        decide::releases::epic_refused(Some(415), Some("current"), "current"),
        None
    );
    assert_eq!(
        decide::releases::epic_refused(Some(415), Some("current"), "next"),
        None
    );
    assert_eq!(
        decide::releases::epic_refused(Some(415), Some("backlog"), "next"),
        None
    );
    // A loose ticket keeps current.
    assert_eq!(
        decide::releases::epic_refused(None, Some("next"), "current"),
        None
    );
}

#[test]
fn the_places_are_industrys_three_releases_and_no_live_one() {
    // Current is the latest release's minor, which takes patches. A ticket
    // the board does not hold is placed by its version among the three,
    // and a version of none of them is in no release Obeya names.
    let r = json!({"slots": [
        {"slot": "current", "number": 4, "title": "0.8 Hiljainen Hirvi", "version": "0.8", "open": 0, "cap": null, "units": []},
        {"slot": "next", "number": 5, "title": "0.9 Ripeä Ilves", "version": "0.9", "open": 0, "cap": 10, "units": []},
        {"slot": "backlog", "number": 7, "title": "0.10 Kirkas Kettu", "version": "0.10", "open": 0, "cap": null, "units": []}],
        "basis": "b", "generatedAt": "2026-11-19T12:00:00Z"});
    let places = crate::common::places_in(&r);
    assert_eq!(places.of(1, Some("0.8.1")).as_deref(), Some("current"));
    assert_eq!(places.of(1, Some("0.9.0")).as_deref(), Some("next"));
    assert_eq!(places.of(1, Some("0.10.0")).as_deref(), Some("backlog"));
    assert_eq!(places.of(1, Some("0.7.0")), None);
    // Before the first release current has no version, and still reads.
    let mut first = r.clone();
    first["slots"][0]["number"] = Value::Null;
    first["slots"][0]["title"] = Value::Null;
    first["slots"][0]["version"] = Value::Null;
    let places = crate::common::places_in(&first);
    assert_eq!(places.of(1, Some("0.9.0")).as_deref(), Some("next"));
    assert_eq!(places.of(1, Some("0.8.0")), None);
}
