//! The tests of decide's text: a ticket's text: a point agreed in a chat, a
//! change of the whole, and when it stays as it is.

use obeya_core::decide;

#[test]
fn a_point_for_the_text_is_one_line_of_at_most_500_characters() {
    assert_eq!(
        decide::text::point_of("  Keep the first load\n\tunder one second.  ").as_deref(),
        Some("Keep the first load under one second.")
    );
    assert_eq!(decide::text::point_of(" \n "), None);
    assert!(decide::text::point_of(&"é".repeat(500)).is_some());
    assert_eq!(decide::text::point_of(&"é".repeat(501)), None);
    assert_eq!(decide::text::ADD_TO_TICKET, "Add to the ticket");
    assert!(decide::text::ENDS_GO_AHEAD.contains("ends any earlier go-ahead"));
}

#[test]
fn a_frozen_tickets_text_says_why_it_stays() {
    assert_eq!(
        decide::text::text_frozen(440, "running"),
        "#440 is frozen while it is being built, so its text stays as it is until that ends."
    );
    assert_eq!(
        decide::text::text_frozen(429, "planning"),
        "#429 is frozen while its blueprint is drawn, so its text stays as it is until that ends."
    );
    assert_eq!(
        decide::text::text_frozen(428, "queued"),
        "#428 is frozen while its epic is being worked on, so its text stays as it is until that ends."
    );
}

#[test]
fn an_offer_to_add_to_the_text_always_says_it_ends_a_go_ahead() {
    let said = "That is not in #444's text yet. Adding it changes the ticket's text, which ends any earlier go-ahead.";
    assert_eq!(decide::text::says_go_ahead(said), said);
    assert_eq!(
        decide::text::says_go_ahead("That is not in #444's text yet.\n"),
        "That is not in #444's text yet. Adding it changes the ticket's text, which ends any earlier go-ahead."
    );
    assert_eq!(
        decide::text::says_go_ahead("  "),
        decide::text::ENDS_GO_AHEAD
    );
}

#[test]
fn a_change_is_checked_before_it_is_offered() {
    let e = decide::text::edit_of("Title", "Old.", None, "  New.  ").unwrap();
    assert_eq!(
        e,
        decide::text::Edit {
            title: "Title".into(),
            body: "New.".into()
        }
    );
    assert_eq!(
        decide::text::edit_of("Title", "Old.", Some("Better"), "Old.")
            .unwrap()
            .title,
        "Better"
    );
    assert_eq!(
        decide::text::edit_of("Title", "Old.", None, "Old. "),
        Err("that is the text as it is".to_owned())
    );
    assert!(decide::text::edit_of("Title", "Old.", Some("Two\nlines"), "New.").is_err());
    assert_eq!(
        decide::text::edit_of("Title", "Old.", Some(&"t".repeat(257)), "New."),
        Err("give a title of one line, at most 256 characters".to_owned())
    );
    assert!(decide::text::is_title(
        &"t".repeat(decide::text::TITLE_CHARS)
    ));
    assert!(
        decide::text::edit_of(
            "Title",
            "Old.",
            None,
            &"x".repeat(decide::text::TEXT_CHARS + 1)
        )
        .is_err()
    );
    assert!(decide::text::edit_of("Title", "Old.", None, "  ").is_err());
}

#[test]
fn the_text_a_change_was_made_from_is_known_again() {
    let a = decide::text::text_base("Title", "Text.");
    assert_eq!(a, decide::text::text_base(" Title ", "Text.\n"));
    assert_ne!(a, decide::text::text_base("Title", "Text, changed."));
    assert_ne!(a, decide::text::text_base("Other", "Text."));
    assert_eq!(a.len(), 64);
}

#[test]
fn a_change_says_it_ends_a_go_ahead() {
    assert_eq!(
        decide::text::says_go_ahead_for(
            "Press Change the ticket.",
            decide::text::CHANGE_ENDS_GO_AHEAD
        ),
        "Press Change the ticket. Changing the ticket's text ends any earlier go-ahead."
    );
    assert_eq!(
        decide::text::says_go_ahead_for("It ends the go-ahead.", "x"),
        "It ends the go-ahead."
    );
}
