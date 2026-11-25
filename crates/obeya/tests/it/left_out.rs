//! The tickets industry leaves out of N3 and R1 as it could not read them,
//! the top-level `left_out` list (OB-66). The answers here are hand-made
//! until industry's recorded samples land, written from the shape agreed
//! with industry: `left_out: [{issue, why}]`, absent when none was left out. A row's own
//! `unread` is reserved and not read.

use obeya_adapters::industry::read;
use obeya_core::answers::{Board, LeftOut, ReleasesAnswer, Verbatim};
use obeya_core::outcomes::Fail;
use serde_json::{Value, json};

/// A hand-made N3 answer with one row, #440, and `left_out` as given.
fn tickets(left_out: Option<Value>) -> Value {
    let mut v = json!({"factory": "acme", "managed": true, "generatedAt": "2026-11-18T12:00:00Z",
        "tickets": [{"issue": 440, "title": "Footer overlaps the chat on phones", "url": null, "author": null,
            "state": {"kind": "queue", "says": "In line"}, "hold": null, "epic": null, "isEpic": false,
            "parts": [], "release": null, "labels": [], "pulls": [], "urgent": false, "pinned": false,
            "asked": false, "preview": null}]});
    if let Some(u) = left_out {
        v["left_out"] = u;
    }
    v
}

/// A hand-made R1 answer with no slots, and `left_out` as given.
fn releases(left_out: Option<Value>) -> Value {
    let mut v = json!({"slots": [], "basis": "b1", "release": null});
    if let Some(u) = left_out {
        v["left_out"] = u;
    }
    v
}

fn tickets_read(v: &Value) -> Result<Vec<LeftOut>, Fail> {
    read::tickets(200, v.to_string().as_bytes()).map(|t| t.left_out)
}

fn releases_read(v: &Value) -> Result<Vec<LeftOut>, Fail> {
    match read::releases(200, v.to_string().as_bytes())? {
        Board::Read(a) => match a.read {
            ReleasesAnswer::Board(r) => Ok(r.left_out),
            ReleasesAnswer::Unread(_) => Err(Fail::Unreadable),
        },
        Board::NotPlanned { .. } => Err(Fail::Unreadable),
    }
}

fn left(issue: u64, why: &str) -> LeftOut {
    LeftOut {
        issue,
        why: why.to_owned(),
    }
}

#[test]
fn no_left_out_list_is_none_left_out() {
    assert_eq!(tickets_read(&tickets(None)), Ok(vec![]));
    assert_eq!(releases_read(&releases(None)), Ok(vec![]));
    assert_eq!(tickets_read(&tickets(Some(json!([])))), Ok(vec![]));
}

#[test]
fn the_left_out_list_reads_in_the_order_sent() {
    let list = json!([{"issue": 437, "why": "more than the read takes"},
                      {"issue": 452, "why": "the code host did not answer"}]);
    let want = vec![
        left(437, "more than the read takes"),
        left(452, "the code host did not answer"),
    ];
    assert_eq!(tickets_read(&tickets(Some(list.clone()))), Ok(want.clone()));
    assert_eq!(releases_read(&releases(Some(list))), Ok(want));
    // The rows still read beside it.
    let t = read::tickets(
        200,
        tickets(Some(json!([{"issue": 437, "why": "x"}])))
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(t.tickets.len(), 1);
}

/// The why is read in Obeya's words, as every industry sentence Obeya
/// shows: the tracker is never named, even if a word slips.
#[test]
fn a_why_that_names_the_tracker_is_read_plain() {
    let list = json!([{"issue": 441, "why": "GitHub's answer could not be read"}]);
    let want = vec![left(441, "The tracker's answer could not be read.")];
    assert_eq!(tickets_read(&tickets(Some(list.clone()))), Ok(want.clone()));
    assert_eq!(releases_read(&releases(Some(list.clone()))), Ok(want));
    // And so the page is passed it.
    let mut doc = Verbatim::parse(releases(Some(list)).to_string().as_bytes()).unwrap();
    doc.plain_left_out();
    assert_eq!(
        doc.as_json()["left_out"],
        json!([{"issue": 441, "why": "The tracker's answer could not be read."}])
    );
}

#[test]
fn an_entry_a_later_industry_widens_still_reads() {
    let list = json!([{"issue": 437, "why": "more than the read takes", "since": "2026-11-18"}]);
    assert_eq!(
        tickets_read(&tickets(Some(list))),
        Ok(vec![left(437, "more than the read takes")])
    );
}

/// A list or an entry that does not read makes the whole answer
/// unreadable, never one with the ticket silently gone (rule 4).
#[test]
fn a_malformed_left_out_list_makes_the_answer_unreadable() {
    for bad in [
        json!(null),
        json!({"issue": 437, "why": "x"}),
        json!("437"),
        json!([437]),
        json!([{"issue": 437}]),
        json!([{"why": "x"}]),
        json!([{"issue": "437", "why": "x"}]),
        json!([{"issue": -1, "why": "x"}]),
        json!([{"issue": 4.5, "why": "x"}]),
        json!([{"issue": 437, "why": null}]),
        json!([{"issue": 437, "why": 3}]),
        json!([{"issue": 437, "why": "x"}, {"issue": 452}]),
    ] {
        assert_eq!(
            tickets_read(&tickets(Some(bad.clone()))),
            Err(Fail::Unreadable),
            "tickets with left_out {bad}"
        );
        assert_eq!(
            releases_read(&releases(Some(bad.clone()))),
            Err(Fail::Unreadable),
            "releases with left_out {bad}"
        );
    }
}
