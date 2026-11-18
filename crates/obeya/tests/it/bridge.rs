use obeya::bridge;
use obeya::decide;

use crate::common::tickets;

#[test]
fn the_time_is_rfc_3339() {
    assert_eq!(bridge::rfc3339(0), "1970-01-01T00:00:00Z");
    assert_eq!(bridge::rfc3339(1_795_003_200_000), "2026-11-18T12:00:00Z");
    assert_eq!(bridge::rfc3339(951_782_400_000), "2000-02-29T00:00:00Z");
}

#[test]
fn notes_come_from_ticket_state_only() {
    let (list, _) = decide::tickets_from(&tickets(), &crate::common::places()).unwrap();
    let f = bridge::fragment(
        "acme",
        "http://obeya.example.org",
        1_795_003_200_000,
        Some(&list),
    );
    assert_eq!(f["fragment"], 1);
    assert_eq!(f["menu"][0]["url"], "http://obeya.example.org/f/acme/");
    assert_eq!(f["menu"][0]["open"], "page");
    let notes = f["ticketNotes"].as_array().unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0]["text"], "A question waits for an answer");
    assert_eq!(notes[1]["issue"], 431);
    assert!(notes.iter().all(|n| n.get("link").is_none()));
    let text = f.to_string();
    assert!(!text.contains("alice") && !text.contains("bea"));
}

#[test]
fn no_tickets_read_yet_is_the_menu_alone() {
    let f = bridge::fragment("acme", "http://o", 0, None);
    assert_eq!(f["ticketNotes"].as_array().unwrap().len(), 0);
    assert_eq!(f["menu"].as_array().unwrap().len(), 1);
}
