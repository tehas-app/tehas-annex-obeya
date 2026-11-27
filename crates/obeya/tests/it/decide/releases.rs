//! The tests of decide's releases: where a ticket sits among the releases.

use obeya_core::answers::Board;
use obeya_core::decide;
use obeya_core::decide::releases::{Places, Slot};
use obeya_core::outcomes::{Down, Fail};
use serde_json::{Value, json};

#[test]
fn an_epic_never_goes_into_the_current_release() {
    assert_eq!(
        decide::releases::epic_refused(Some(415), Some(Slot::Next), Slot::Current).as_deref(),
        Some(
            "Epic #415 goes to the next release or later: the current release takes bugs and chores only."
        )
    );
    assert!(decide::releases::epic_refused(Some(415), None, Slot::Current).is_some());
    // One already there moves within it or out; elsewhere an epic goes anywhere.
    assert_eq!(
        decide::releases::epic_refused(Some(415), Some(Slot::Current), Slot::Current),
        None
    );
    assert_eq!(
        decide::releases::epic_refused(Some(415), Some(Slot::Current), Slot::Next),
        None
    );
    assert_eq!(
        decide::releases::epic_refused(Some(415), Some(Slot::Backlog), Slot::Next),
        None
    );
    // A loose ticket keeps current.
    assert_eq!(
        decide::releases::epic_refused(None, Some(Slot::Next), Slot::Current),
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
    assert_eq!(places.of(1, Some("0.8.1")), Some(Slot::Current));
    assert_eq!(places.of(1, Some("0.9.0")), Some(Slot::Next));
    assert_eq!(places.of(1, Some("0.10.0")), Some(Slot::Backlog));
    assert_eq!(places.of(1, Some("0.7.0")), None);
    // Before the first release current has no version, and still reads.
    let mut first = r.clone();
    first["slots"][0]["number"] = Value::Null;
    first["slots"][0]["title"] = Value::Null;
    first["slots"][0]["version"] = Value::Null;
    let places = crate::common::places_in(&first);
    assert_eq!(places.of(1, Some("0.9.0")), Some(Slot::Next));
    assert_eq!(places.of(1, Some("0.8.0")), None);
}

#[test]
fn a_slot_word_obeya_does_not_plan_with_is_kept_as_it_came() {
    use obeya_core::answers::SlotWord;
    for slot in Slot::ALL {
        assert_eq!(SlotWord::from(slot.word().to_owned()), SlotWord::Plan(slot));
        assert_eq!(Slot::of(slot.word()), Some(slot));
    }
    let live = SlotWord::from("live".to_owned());
    assert_eq!(live, SlotWord::Other("live".to_owned()));
    assert_eq!(live.plan(), None);
}

/// The places of a releases read (OB-57): unread when the releases fail,
/// none for a factory that plans none, and a lapsed sign-in or a person
/// who may not read fails the list.
#[test]
fn releases_that_cannot_be_read_leave_the_places_unread() {
    let unplanned = Ok(Board::NotPlanned {
        said: "This factory plans no releases.".to_owned(),
    });
    assert_eq!(
        Places::read(&unplanned).map(|p| p.map(|p| p.of(431, Some("0.9")))),
        Ok(Some(None))
    );
    for f in [
        Fail::Down(Down::Unreachable),
        Fail::Down(Down::Unheard),
        Fail::Unreadable,
    ] {
        assert!(matches!(Places::read(&Err(f)), Ok(None)));
    }
    for d in [Down::SignIn, Down::NotReader] {
        assert!(matches!(Places::read(&Err(Fail::Down(d))), Err(x) if x == d));
    }
}

/// Only an epic's move to current is judged by where it is now (OB-108),
/// so only that move waits on releases that can be read.
#[test]
fn only_an_epics_move_to_current_needs_its_place() {
    use decide::releases::needs_place;
    assert!(needs_place(Some(415), Slot::Current));
    for to in [Slot::Next, Slot::Backlog] {
        assert!(!needs_place(Some(415), to));
    }
    for to in [Slot::Current, Slot::Next, Slot::Backlog] {
        assert!(!needs_place(None, to));
    }
}

/// A write changed the releases when industry said yes, and a refused
/// release too, since an automatic bump may have closed (D13): never read
/// from Obeya's own reply.
#[test]
fn a_write_changed_the_releases_by_industrys_outcome() {
    use obeya_core::decide::releases::Write;
    use obeya_core::outcomes::{Refusal, Why};
    let yes: Result<(), Fail> = Ok(());
    let conflict: Result<(), Fail> = Err(Fail::Refused(Refusal::new(Why::Conflict, None)));
    let invalid: Result<(), Fail> = Err(Fail::Refused(Refusal::new(Why::Invalid, None)));
    let down: Result<(), Fail> = Err(Fail::Down(Down::Unreachable));
    let unreadable: Result<(), Fail> = Err(Fail::Unreadable);
    for w in [Write::Apply, Write::Move, Write::Prepare, Write::Release] {
        assert!(decide::releases::changed(w, &yes));
        assert_eq!(decide::releases::changed(w, &conflict), w == Write::Release);
        for no in [&invalid, &down, &unreadable] {
            assert!(!decide::releases::changed(w, no));
        }
    }
}
