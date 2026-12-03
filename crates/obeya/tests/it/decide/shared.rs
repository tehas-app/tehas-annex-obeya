//! The tests of decide's shared: what the shared memory keeps of a
//! ticket's view and of the releases board, and that it names no person.

use obeya_core::answers::{Releases, View};
use obeya_core::decide::shared;
use serde_json::json;

fn view() -> View {
    let mut v = crate::common::view(431, "needs_person", "Stopped, needs a person", json!([]));
    v["title"] = json!("Index ticket titles and bodies");
    v["text"] = json!("  Search finds tickets by their bodies.  ");
    v["logbook"] = json!([
        {"who": "bea", "kind": "opened", "text": "Filed."},
        {"who": "alice", "kind": "comment", "text": "A chat about this ticket, added by @alice: hers"},
        {"who": "bea", "kind": "question", "text": "  "},
        {"who": null, "kind": "question", "text": "Bodies too?"},
        {"who": "bea", "kind": "reopened", "text": "Again."},
        {"who": "bea", "kind": "closed", "text": "Done."},
        {"who": "dan", "kind": "a_later_kind", "text": "dan's words"},
    ]);
    v["question"] = json!({"answers": [{"label": "Yes", "choice": "yes"}], "why": "carol asked"});
    v["pending"] = json!({"kind": "retry", "choice": null, "by": "carol", "at": 0, "stale": false});
    v["millwright"] = json!({"ask": null, "acts": []});
    serde_json::from_value(v).unwrap()
}

#[test]
fn a_tickets_items_are_its_head_and_the_factorys_entries_alone() {
    let items = shared::ticket(&view());
    let got: Vec<(&str, u64, &str)> = items
        .iter()
        .map(|i| (i.cid.as_str(), i.seq, i.text.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "ticket-431",
                0,
                "#431 Index ticket titles and bodies\nStopped, needs a person\n\nSearch finds tickets by their bodies."
            ),
            (
                "ticket-431",
                1,
                "#431 Index ticket titles and bodies (opened): Filed."
            ),
            (
                "ticket-431",
                4,
                "#431 Index ticket titles and bodies (question): Bodies too?"
            ),
            (
                "ticket-431",
                5,
                "#431 Index ticket titles and bodies (reopened): Again."
            ),
            (
                "ticket-431",
                6,
                "#431 Index ticket titles and bodies (closed): Done."
            ),
        ]
    );
    // No login, no comment and no kind the factory does not write.
    for i in &items {
        for word in ["alice", "bea", "carol", "dan", "hers", "comment"] {
            assert!(!i.text.contains(word), "{word} in {}", i.text);
        }
    }
}

#[test]
fn a_ticket_with_no_text_is_its_title_and_state() {
    let mut v = view();
    v.text = String::new();
    v.logbook.clear();
    let items = shared::ticket(&v);
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].text,
        "#431 Index ticket titles and bodies\nStopped, needs a person"
    );
}

#[test]
fn the_boards_items_are_its_numbered_releases_with_their_decisions() {
    let mut r = crate::common::releases();
    // A release with no milestone yet is not one of the record.
    r["slots"][1]["number"] = json!(null);
    let r: Releases = serde_json::from_value(r).unwrap();
    let items = shared::board(&r);
    let cids: Vec<&str> = items.iter().map(|i| i.cid.as_str()).collect();
    assert_eq!(cids, vec!["release-5", "release-7"]);
    assert!(items.iter().all(|i| i.seq == 0));
    assert_eq!(
        items[0].text,
        "Release 0.9 Ripe\u{e4} Ilves (version 0.9)\n- epic #415 Rate limits on the ticket API (fixed, frozen, urgent)\n  #418 Decide what a limit counts\n  #419 429 answer with Retry-After"
    );
    assert_eq!(
        items[1].text,
        "Release 0.11 Kirkas Kettu (version 0.11)\n- #440 Footer overlaps the chat on phones (fixed, frozen)\n  #440 Footer overlaps the chat on phones\n- #457 Faster first load of the console\n  #457 Faster first load of the console"
    );
}

#[test]
fn the_shared_store_keeps_each_item_once_and_a_change_takes_its_place() {
    use shared::Keep;
    // Written again, as after a restart: nothing more is kept.
    assert_eq!(shared::keep(Some("a"), "a", true), Keep::Kept);
    // New: added.
    assert_eq!(shared::keep(None, "a", true), Keep::Add);
    // Changed: the older line goes, never kept beside the new one.
    assert_eq!(shared::keep(Some("a"), "b", true), Keep::Remake);
    // A change left unfinished: the store is made again from its record,
    // whatever the item is.
    assert_eq!(shared::keep(Some("a"), "a", false), Keep::Remake);
    assert_eq!(shared::keep(None, "a", false), Keep::Remake);
}

#[test]
fn a_shared_hit_is_the_readers_only_of_their_factory_and_its_record() {
    assert_eq!(shared::SPEAKER, "factory");
    assert!(shared::readable("acme", "acme", shared::SPEAKER));
    // Another factory's item, though the store holds it.
    assert!(!shared::readable("acme", "beta", shared::SPEAKER));
    // A line that names a person is never the factory's record.
    assert!(!shared::readable("acme", "acme", "alice"));
    assert!(!shared::readable("acme", "acme", ""));
    assert!(!shared::readable("", "acme", shared::SPEAKER));
}
