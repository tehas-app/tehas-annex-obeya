//! The tickets industry leaves out of N3 and R1 as it could not read them,
//! the top-level `left_out: [{issue, why}]` (OB-66), absent when none was.
//! Read from industry's recorded samples, tickets.left-out.json and
//! releases.left-out.json (industry 57de3bf2), and from those changed.

use obeya_adapters::industry::read;
use obeya_core::answers::{Board, LeftOut, ReleasesAnswer, Verbatim};
use obeya_core::outcomes::Fail;
use serde_json::{Value, json};

use crate::industry_samples::body;

/// `name`'s answer with `left_out` as given, or left out.
fn with(name: &str, left_out: Option<Value>) -> Value {
    let mut v = body(name);
    v.as_object_mut().unwrap().remove("left_out");
    if let Some(u) = left_out {
        v["left_out"] = u;
    }
    v
}

fn tickets(left_out: Option<Value>) -> Value {
    with("tickets.left-out.json", left_out)
}

fn releases(left_out: Option<Value>) -> Value {
    with("releases.left-out.json", left_out)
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

/// Industry's samples: two tickets left out, in issue order, neither a
/// row nor on the board.
#[test]
fn the_samples_list_what_industry_left_out_in_the_order_sent() {
    let want = vec![
        left(440, "more than the read takes"),
        left(441, "the code host's answer could not be read"),
    ];
    let t = read::tickets(200, body("tickets.left-out.json").to_string().as_bytes()).unwrap();
    assert_eq!(t.left_out, want);
    assert!(t.tickets.iter().all(|r| r.issue != 440 && r.issue != 441));
    assert_eq!(
        releases_read(&body("releases.left-out.json")),
        Ok(want.clone())
    );
    // The answers without the list, as industry 2.0 sends most, leave none out.
    assert_eq!(tickets_read(&body("tickets.json")), Ok(vec![]));
    assert_eq!(releases_read(&body("releases.json")), Ok(vec![]));
    // As sent, never sorted again.
    let turned = json!([{"issue": 441, "why": "b"}, {"issue": 440, "why": "a"}]);
    assert_eq!(
        tickets_read(&tickets(Some(turned))),
        Ok(vec![left(441, "b"), left(440, "a")])
    );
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
        doc.fields().at("left_out").json(),
        json!([{"issue": 441, "why": "The tracker's answer could not be read."}]).to_string()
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

/// Industry lists each ticket once, in order, never also as a row, and
/// never #0 (its contract, "What an answer left out"). Obeya trusts that, as
/// it trusts a row's own number: such a list reads as sent, and the page
/// says each entry it was given. Pinned here so a change to it is a choice.
#[test]
fn a_list_against_industrys_promise_reads_as_sent() {
    let odd = json!([{"issue": 0, "why": "a"}, {"issue": 455, "why": "b"}, {"issue": 455, "why": "c"}, {"issue": 405, "why": "d"}]);
    assert_eq!(
        tickets_read(&tickets(Some(odd))),
        Ok(vec![
            left(0, "a"),
            left(455, "b"),
            left(455, "c"),
            left(405, "d")
        ])
    );
}
