//! The row flags industry reserves for a later 2.x and Obeya 1.0 reads
//! (OB-66, the owner's A11 option a): a row's `unread` on /tickets and on a
//! ticket of a unit in /releases, and `changes_unread` on a /tickets row.
//! Industry 2.0 sends neither, so the rows here are written from the
//! reservation, not recorded: the example row of industry's contract,
//! "Reserved for a later 2.x release" (docs/contract.md at 57de3bf2).
//! Obeya does not read /queue, so its rows' `unread` has no reader.

use obeya_adapters::industry::read;
use obeya_core::answers::{Board, ReleasesAnswer, Tickets};
use obeya_core::decide::{self, releases::Places, tickets::Ticket};
use obeya_core::outcomes::Fail;
use serde_json::{Value, json};

use crate::industry_samples::body;

/// The contract's example row, written from the reservation: #433 with
/// both flags.
fn reserved_row() -> Value {
    json!({
        "issue": 433,
        "title": "Issue 433",
        "url": "https://github.com/acme/acme-web/issues/433",
        "author": "jules",
        "createdAt": 1793781600,
        "state": {"kind": "in_review", "says": "Waiting for a merge", "tone": "wait"},
        "hold": null,
        "waits": [],
        "epic": null,
        "isEpic": false,
        "parts": [],
        "release": null,
        "queue": null,
        "place": null,
        "labels": [],
        "urgent": false,
        "pinned": false,
        "asked": false,
        "pulls": [],
        "preview": null,
        "unread": true,
        "changes_unread": true
    })
}

/// The tickets sample with `row` in place of its own #433.
fn tickets_with(row: Value) -> Value {
    let mut t = body("tickets.json");
    let rows = t["tickets"].as_array_mut().unwrap();
    rows.retain(|r| r["issue"] != 433);
    rows.push(row);
    t
}

fn tickets_read(v: &Value) -> Result<Tickets, Fail> {
    read::tickets(200, v.to_string().as_bytes())
}

fn ticket(v: &Value, n: u64) -> Ticket {
    let (list, _) = decide::tickets::tickets_from(&tickets_read(v).unwrap(), &Places::default());
    list.into_iter().find(|t| t.n == n).unwrap()
}

/// A row whose own read failed shows unreadable: who it is, and nothing of
/// its state, which is last known, never shown as current.
#[test]
fn an_unread_row_is_unreadable_never_its_last_known_state() {
    let mut row = reserved_row();
    row["changes_unread"] = json!(false);
    row["urgent"] = json!(true);
    row["pinned"] = json!(true);
    row["labels"] = json!(["urgent"]);
    row["pulls"] = json!([463]);
    row["hold"] = json!({"reason": "Waits on the export format"});
    row["preview"] = json!({"state": "serving", "url": "https://uat-463.acme.tehas/"});
    let t = ticket(&tickets_with(row), 433);
    assert!(t.unread);
    assert_eq!((t.n, t.title.as_str()), (433, "Issue 433"));
    assert_eq!((t.stage, t.kind.as_str(), t.says.as_str()), (None, "", ""));
    assert!(!t.urgent && !t.frozen && !t.asked);
    assert!(t.labels.is_empty() && t.pulls.is_empty() && t.try_it.is_none());
    // The page is told so, and the stage is none.
    let page = serde_json::to_value(&t).unwrap();
    assert_eq!(
        (&page["unread"], &page["stage"]),
        (&json!(true), &Value::Null)
    );
}

#[test]
fn a_row_without_the_flags_reads_as_before() {
    let t = ticket(&body("tickets.json"), 433);
    assert!(!t.unread && !t.changes_unread);
    let page = serde_json::to_value(&t).unwrap();
    assert!(page.get("unread").is_none() && page.get("changesUnread").is_none());
}

/// Its pull requests read in part: those read stay, and the page is told
/// the list is not whole.
#[test]
fn a_row_whose_changes_did_not_read_whole_keeps_those_read_and_says_so() {
    let mut row = reserved_row();
    row["unread"] = json!(false);
    row["pulls"] = json!([463]);
    let t = ticket(&tickets_with(row), 433);
    assert!(t.changes_unread && !t.unread);
    assert_eq!(t.pulls, [463]);
    assert_eq!(t.stage, Some(decide::state::Stage::Review));
    assert_eq!(serde_json::to_value(&t).unwrap()["changesUnread"], true);
}

/// A flag that is not a boolean fails the whole answer, never read as false.
#[test]
fn a_flag_that_is_not_a_boolean_makes_the_answer_unreadable() {
    for key in ["unread", "changes_unread"] {
        for bad in [json!(null), json!("true"), json!(1), json!([])] {
            let mut row = reserved_row();
            row[key] = bad.clone();
            assert_eq!(
                tickets_read(&tickets_with(row)),
                Err(Fail::Unreadable),
                "{key}: {bad}"
            );
        }
    }
    let releases = |unread: Value| {
        let mut r = body("releases.json");
        r["slots"][0]["units"][0]["tickets"][0]["unread"] = unread;
        read::releases(200, r.to_string().as_bytes())
    };
    assert!(matches!(
        releases(json!(true)),
        Ok(Board::Read(a)) if matches!(&a.read, ReleasesAnswer::Board(b)
            if b.slots[0].units[0].tickets[0].unread)
    ));
    for bad in [json!(null), json!("true"), json!(0)] {
        assert_eq!(releases(bad.clone()).err(), Some(Fail::Unreadable), "{bad}");
    }
}

/// A read that failed is no stage change: the chat is not told one.
#[test]
fn an_unread_row_tells_no_stage_change() {
    let before = ticket(&body("tickets.json"), 433);
    let mut row = reserved_row();
    row["changes_unread"] = json!(false);
    let now = ticket(&tickets_with(row), 433);
    assert!(
        decide::news::changes(std::slice::from_ref(&before), std::slice::from_ref(&now)).is_empty()
    );
    assert!(decide::news::changes(&[now], &[before]).is_empty());
}
