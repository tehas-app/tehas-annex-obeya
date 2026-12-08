//! The tests of decide's refs: chat ids, ticket numbers, the factory's
//! page address, and where text names them.

use obeya_core::decide;

/// The page base is the factory's address, one way. The three old writers
/// (the bridge menu, the redirect and the fixture's line) each wrote it
/// apart; all three now take it from here.
#[test]
fn page_base_is_the_factory_address_slashed() {
    assert_eq!(decide::refs::page_base("acme"), "/f/acme/");
    assert_eq!(decide::refs::page_base("tehas-obeya"), "/f/tehas-obeya/");
    // The redirect's Location and the fixture's line were each this base,
    // and the bridge menu's url was too until its item left in 2.0.0-rc.2;
    // the menu item that comes back takes it from here again.
    assert_eq!(
        format!(
            "http://obeya.example.org{}",
            decide::refs::page_base("acme")
        ),
        "http://obeya.example.org/f/acme/"
    );
}

#[test]
fn chat_ids_have_a_letter_and_no_look_alikes() {
    // A source that gives digits first: the id is made again until it has a letter.
    let mut n = 0u32;
    let id = decide::refs::chat_id(|| {
        n += 1;
        if n <= 9 { 23 } else { n }
    });
    assert!(decide::refs::is_chat_id(&id), "{id}");
    assert!(id.bytes().any(|b| b.is_ascii_lowercase()));
    assert!(!decide::refs::is_chat_id("234567892"));
    assert!(!decide::refs::is_chat_id("k7m2q9x4i"));
    assert!(!decide::refs::is_chat_id("k7m2q9x4"));
    assert!(decide::refs::is_chat_id("k7m2q9x4a"));
}

#[test]
fn ticket_numbers_in_paths() {
    assert_eq!(decide::refs::ticket_number("431"), Some(431));
    assert_eq!(decide::refs::ticket_number("0431"), None);
    assert_eq!(decide::refs::ticket_number("1234567890"), None);
    assert_eq!(decide::refs::ticket_number("4a"), None);
}

#[test]
fn refs_in_a_message() {
    assert_eq!(
        decide::refs::ticket_refs("see #427 and #9 and #427, #1234567890"),
        vec![427]
    );
    assert_eq!(
        decide::refs::chat_refs("Compare with #j1i2j3123 and Kissankello#k7m2q9x4a and #432"),
        vec!["k7m2q9x4a".to_owned()]
    );
    assert!(decide::refs::chat_refs("#123456789").is_empty());
    assert!(decide::refs::chat_refs("#hello1234").is_empty());
}

/// The samples a page's link was held to until the 2.0 alpha page rip-out
/// took the page and its node test: a mention takes one form,
/// `is_chat_id`'s.
#[test]
fn mentions_are_the_samples_the_page_links() {
    let samples: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../../chat-ref-samples.json")).unwrap();
    assert!(samples.len() >= 5);
    for s in samples {
        let text = s["text"].as_str().unwrap();
        let chats: Vec<String> = s["chats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(decide::refs::chat_refs(text), chats, "{text}");
        for c in &chats {
            assert!(decide::refs::is_chat_id(c), "{c}");
        }
    }
}
