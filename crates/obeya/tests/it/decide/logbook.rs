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

/// The same press of the same words is one key, and neither another press,
/// other words nor a removal shares it; what industry takes is 200 bytes.
#[test]
fn a_comments_key_is_its_press_and_its_words() {
    let key = |name: &str, text: &str| logbook::comment_key(name, text);
    let one = key("0a1b-2C", "It fails.").unwrap();
    assert_eq!(key("0a1b-2C", "It fails."), Some(one.clone()));
    assert_ne!(key("0a1b-2C", "It fails!"), Some(one.clone()));
    assert_ne!(key("0a1b-2D", "It fails."), Some(one.clone()));
    assert!(one.starts_with("comment 0a1b-2C ") && !one.contains("fails"));
    let longest = "x".repeat(logbook::PRESS_NAME_MAX);
    assert!(key(&longest, "It fails.").unwrap().len() <= 200);
    for off in ["", "a b", "a\n", "ä", &format!("{longest}x")] {
        assert_eq!(key(off, "It fails."), None, "{off:?}");
    }
}
