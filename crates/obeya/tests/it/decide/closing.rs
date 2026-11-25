//! The tests of decide's closing: closing a ticket (D15).

use obeya_core::asks::{Close, CloseReason, PressKind};
use obeya_core::decide::closing::{self, Asked, Field};

#[test]
fn a_close_is_held_to_industrys_shape_before_it_goes_out() {
    let ok = |reason, note, of| closing::close_request(446, &Asked { reason, note, of });
    assert_eq!(
        ok(
            Some("completed"),
            Field::Is("  Done in #445.  "),
            Field::Missing
        ),
        Ok(Close {
            reason: CloseReason::Completed,
            of: None,
            note: Some("Done in #445.".to_owned()),
        })
    );
    // An empty note is none, and so is a missing one.
    assert_eq!(
        ok(Some("not_planned"), Field::Is("   "), Field::Missing),
        Ok(Close {
            reason: CloseReason::NotPlanned,
            of: None,
            note: None,
        })
    );
    assert_eq!(
        ok(Some("duplicate"), Field::Missing, Field::Is(432)),
        Ok(Close {
            reason: CloseReason::Duplicate,
            of: Some(432),
            note: None,
        })
    );
    let choose = "Choose how it is closed: done, not planned or a duplicate.";
    let name = "Name the ticket it duplicates.";
    for (reason, note, of, why) in [
        (None, Field::Missing, Field::Missing, choose),
        (Some("wontfix"), Field::Missing, Field::Missing, choose),
        (Some("duplicate"), Field::Missing, Field::Missing, name),
        // "#432", a negative or a fraction is not a ticket's number.
        (Some("duplicate"), Field::Missing, Field::Other, name),
        (Some("duplicate"), Field::Missing, Field::Is(0), name),
        (
            Some("duplicate"),
            Field::Missing,
            Field::Is(446),
            "#446 cannot duplicate itself.",
        ),
        (
            Some("completed"),
            Field::Missing,
            Field::Is(432),
            "Only a duplicate names another ticket.",
        ),
        (
            Some("completed"),
            Field::Missing,
            Field::Other,
            "Only a duplicate names another ticket.",
        ),
        (
            Some("completed"),
            Field::Other,
            Field::Missing,
            "A note is text.",
        ),
    ] {
        assert_eq!(
            ok(reason, note, of),
            Err(why.to_owned()),
            "{reason:?} {note:?} {of:?}"
        );
    }
    let long = "x".repeat(closing::CLOSE_NOTE_CHARS);
    assert!(ok(Some("completed"), Field::Is(&long), Field::Missing).is_ok());
    let longer = format!("{long}x");
    assert_eq!(
        ok(Some("completed"), Field::Is(&longer), Field::Missing),
        Err("A note is at most 2000 characters.".to_owned())
    );
    // Characters are counted, not bytes.
    let wide = "ä".repeat(2000);
    assert!(ok(Some("completed"), Field::Is(&wide), Field::Missing).is_ok());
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
