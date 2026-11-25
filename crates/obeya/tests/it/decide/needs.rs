//! The tests of decide's needs: what needs the person.

use std::collections::BTreeSet;

use obeya_core::decide::needs::{self, ChatFacts, Need};

use crate::common::tickets;

#[test]
fn needs_of_a_person() {
    let (list, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    let watched: BTreeSet<u64> = [431].into();
    let chats = [
        ChatFacts {
            cid: "aaaaaaaa1",
            title: "Left",
            open_choice: true,
            unread: false,
            at: 5,
        },
        ChatFacts {
            cid: "aaaaaaaa2",
            title: "Waiting",
            open_choice: true,
            unread: true,
            at: 6,
        },
        ChatFacts {
            cid: "aaaaaaaa3",
            title: "Done",
            open_choice: false,
            unread: true,
            at: 7,
        },
    ];
    let needs = needs::needs("alice", &list, &watched, &chats);
    let kinds: Vec<&str> = needs
        .iter()
        .map(|n| match n {
            Need::Ticket { kind, .. } | Need::Chat { kind, .. } => *kind,
        })
        .collect();
    assert_eq!(kinds, vec!["ask", "stop", "left", "decision"]);
    // Another person sees neither 418 (alice's) nor 431 (alice's chat).
    assert!(needs::needs("bob", &list, &BTreeSet::new(), &[]).is_empty());
}
