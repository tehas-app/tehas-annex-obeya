//! The tests of decide's search: finding by words and by meaning.

use obeya_core::decide::{self, search::Subject};

use crate::common::tickets;

#[test]
fn a_better_chat_needs_two_words_and_more_than_here() {
    let chats = [
        Subject {
            cid: "here00000",
            text: String::new(),
        },
        Subject {
            cid: "dark00000",
            text: "Dark mode for the dashboard Tokens for the dark set Charts read in dark".into(),
        },
        Subject {
            cid: "srch00000",
            text: "Search box for tickets".into(),
        },
    ];
    assert_eq!(
        decide::search::better_chat(
            "here00000",
            "Can the dark theme charts use softer colours?",
            &chats
        ),
        Some("dark00000")
    );
    assert_eq!(
        decide::search::better_chat("here00000", "How is the weather", &chats),
        None
    );
    assert_eq!(
        decide::search::better_chat(
            "dark00000",
            "Can the dark theme charts use softer colours?",
            &chats
        ),
        None
    );
    assert_eq!(
        decide::search::better_chat("here00000", "dark", &chats),
        Some("dark00000")
    );
    assert_eq!(
        decide::search::better_chat("here00000", "the and for", &chats),
        None
    );
}

#[test]
fn search_finds_words_first_then_meaning() {
    let (list, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    let found = decide::search::search_tickets("slow", &list);
    assert_eq!(
        found,
        vec![decide::search::Found {
            n: 457,
            related: true,
            pull: None
        }]
    );
    let found = decide::search::search_tickets("limit", &list);
    assert_eq!(
        found[0],
        decide::search::Found {
            n: 418,
            related: false,
            pull: None
        }
    );
    assert!(found.iter().any(|f| f.n == 415 && !f.related));
    assert!(found.iter().any(|f| f.n == 419 && f.related));
    assert_eq!(
        decide::search::search_tickets("#43", &list),
        vec![decide::search::Found {
            n: 431,
            related: false,
            pull: None
        }]
    );
    let mut by_pull = list.clone();
    by_pull[0].pulls = vec![38];
    assert_eq!(
        decide::search::search_tickets("38", &by_pull),
        vec![decide::search::Found {
            n: by_pull[0].n,
            related: false,
            pull: Some(38)
        }],
        "a pull request's number finds its ticket"
    );
    assert!(
        decide::search::search_tickets("3", &by_pull)
            .iter()
            .all(|f| f.pull.is_none()),
        "a pull request matches whole"
    );
    assert!(decide::refs::exact_only("#431"));
    assert!(decide::refs::exact_only("k7m2q9x4a"));
}

#[test]
fn snippets_cut_around_the_word() {
    let text = format!("{}track{}", "a".repeat(60), "b".repeat(100));
    let s = decide::search::snippet(&text, "TRACK");
    assert!(s.starts_with("...") && s.ends_with("..."));
    assert!(s.contains("track"));
    assert_eq!(decide::search::snippet("short text", "none"), "short text");
}
