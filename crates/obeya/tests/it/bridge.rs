use obeya_core::bridge;

use crate::common::tickets;

#[test]
fn the_time_is_rfc_3339() {
    assert_eq!(bridge::rfc3339(0), "1970-01-01T00:00:00Z");
    assert_eq!(bridge::rfc3339(1_795_003_200_000), "2026-11-18T12:00:00Z");
    assert_eq!(bridge::rfc3339(951_782_400_000), "2000-02-29T00:00:00Z");
}

#[test]
fn notes_come_from_ticket_state_only() {
    let (list, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    let f = bridge::fragment("acme", 1_795_003_200_000, Some(&list));
    assert_eq!(f.fragment, 1);
    let notes = &f.ticket_notes;
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].text, "A question waits for an answer");
    assert_eq!(notes[1].issue, 431);
    let text = serde_json::to_string(&f).unwrap();
    assert!(!text.contains("link"));
    assert!(!text.contains("alice") && !text.contains("bea"));
}

#[test]
fn no_tickets_read_yet_is_an_empty_menu_and_no_notes() {
    let f = bridge::fragment("acme", 0, None);
    assert_eq!(f.ticket_notes.len(), 0);
    assert!(f.menu.is_empty());
}

#[test]
fn the_menu_is_empty_for_every_factory() {
    let (list, _) = crate::common::tickets_in(&tickets(), &crate::common::places()).unwrap();
    for factory in ["acme", "tehas-obeya", ""] {
        let f = bridge::fragment(factory, 0, None);
        assert!(f.menu.is_empty(), "{factory}");
        let f = bridge::fragment(factory, 1_795_003_200_000, Some(&list));
        assert!(f.menu.is_empty(), "{factory}");
        // On the wire too: the field is there and reads as an empty list.
        assert!(
            serde_json::to_string(&f).unwrap().contains(r#""menu":[]"#),
            "{factory}"
        );
    }
}
