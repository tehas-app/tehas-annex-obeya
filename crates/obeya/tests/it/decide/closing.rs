//! The tests of decide's closing: closing a ticket (D15).

use obeya::asks::{Close, CloseReason, PressKind};
use obeya::decide::closing;
use serde_json::{Value, json};

#[test]
fn a_close_is_held_to_industrys_shape_before_it_goes_out() {
    let ok = |v: Value| closing::close_request(446, &v);
    assert_eq!(
        ok(
            json!({"kind": "close", "reason": "completed", "note": "  Done in #445.  ", "extra": 1})
        ),
        Ok(Close {
            reason: CloseReason::Completed,
            of: None,
            note: Some("Done in #445.".to_owned()),
        })
    );
    // An empty note is none, and so is a null one.
    assert_eq!(
        ok(json!({"kind": "close", "reason": "not_planned", "note": "   ", "of": null})),
        Ok(Close {
            reason: CloseReason::NotPlanned,
            of: None,
            note: None,
        })
    );
    assert_eq!(
        ok(json!({"kind": "close", "reason": "duplicate", "of": 432})),
        Ok(Close {
            reason: CloseReason::Duplicate,
            of: Some(432),
            note: None,
        })
    );
    for (bad, why) in [
        (
            json!({"kind": "close"}),
            "Choose how it is closed: done, not planned or a duplicate.",
        ),
        (
            json!({"kind": "close", "reason": "wontfix"}),
            "Choose how it is closed: done, not planned or a duplicate.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate"}),
            "Name the ticket it duplicates.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": "#432"}),
            "Name the ticket it duplicates.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": 0}),
            "Name the ticket it duplicates.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": 446}),
            "#446 cannot duplicate itself.",
        ),
        (
            json!({"kind": "close", "reason": "completed", "of": 432}),
            "Only a duplicate names another ticket.",
        ),
        (
            json!({"kind": "close", "reason": "completed", "note": 5}),
            "A note is text.",
        ),
    ] {
        assert_eq!(ok(bad.clone()), Err(why.to_owned()), "{bad}");
    }
    let long = "x".repeat(closing::CLOSE_NOTE_CHARS);
    assert!(ok(json!({"reason": "completed", "note": long})).is_ok());
    assert_eq!(
        ok(json!({"reason": "completed", "note": format!("{long}x")})),
        Err("A note is at most 2000 characters.".to_owned())
    );
    // Characters are counted, not bytes.
    assert!(ok(json!({"reason": "completed", "note": "ä".repeat(2000)})).is_ok());
    assert_eq!(closing::close_words("completed", None), "done");
    assert_eq!(closing::close_words("not_planned", None), "not planned");
    assert_eq!(
        closing::close_words("duplicate", Some(432)),
        "a duplicate of #432"
    );
    assert_eq!(
        closing::close_said("#433 is closed as completed. Its pull request #512 stays open."),
        "#433 is closed as done. Its pull request #512 stays open."
    );
    assert_eq!(
        closing::close_said("#433 is closed as not planned."),
        "#433 is closed as not planned."
    );
    // The helper never offers a close: it is not among its presses.
    assert!(PressKind::of("close").is_none());
}
