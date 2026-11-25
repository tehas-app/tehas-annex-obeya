//! The tests of decide's logbook: a chat as one comment on the ticket.

use obeya_core::decide::logbook;

#[test]
fn a_logbook_comment_always_fits_and_keeps_the_newest_lines() {
    let short = vec![
        ("@alice".to_owned(), "Is it slow?".to_owned()),
        ("Mustikka".to_owned(), "  ".to_owned()),
        ("Mustikka".to_owned(), "Yes, on big lists.".to_owned()),
    ];
    assert_eq!(
        logbook::logbook("alice", &short),
        "A chat about this ticket, added by @alice:\n\n**@alice**: Is it slow?\n\n**Mustikka**: Yes, on big lists.\n"
    );
    // Quotes and line breaks take two bytes each once sent: the limit counts
    // them so.
    let long: Vec<(String, String)> = (0..200)
        .map(|i| {
            (
                "Mustikka".to_owned(),
                format!("line {i} \"{}\"\n", "\u{e4}x\"".repeat(150)),
            )
        })
        .collect();
    let text = logbook::logbook("alice", &long);
    assert!(logbook::comment_fits(&text));
    assert!(serde_json::to_string(&text).unwrap().len() <= logbook::COMMENT_BYTES + 2);
    assert!(text.contains("(The earlier lines are left out.)"));
    assert!(text.contains("line 199 "));
    assert!(!text.contains("line 0 "));
    // One line too long alone keeps its start.
    let one = vec![("@alice".to_owned(), "\"".repeat(80_000))];
    let text = logbook::logbook("alice", &one);
    assert!(logbook::comment_fits(&text));
    assert!(text.ends_with("\u{2026}\n"));
    assert!(text.len() > 25_000);
}
