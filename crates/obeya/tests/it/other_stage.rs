//! A ticket in a state Obeya does not know (D28): a plugin's phase, which
//! industry sends as a state word of its own. Every server path keeps the
//! ticket and names its stage by the word as it came; only what is not a
//! word at all is unreadable.

use hyper::Method;
use obeya::bridge;
use obeya::decide::{self, Stage};
use serde_json::{Value, json};

use crate::common::{Ask, World, calls, results};

const F: &str = "/api/f/acme";
const PHASE: &str = "spec-review";

/// The ticket list with #457 in state `kind`.
fn listed(kind: &str) -> Value {
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 457 {
            row["state"]["kind"] = json!(kind);
        }
    }
    t
}

/// Signed in, with #457 in state `kind` on the list and as its view.
async fn world(kind: &str) -> (World, String) {
    let w = World::new();
    w.industry.set(Ask::Tickets, listed(kind));
    w.industry.set(
        Ask::Ticket(457),
        crate::common::view(457, kind, "Waiting on the spec review", json!([])),
    );
    let c = w.sign_in("alice").await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    (w, c)
}

#[test]
fn a_word_obeya_does_not_know_names_its_own_stage() {
    assert_eq!(decide::stage(PHASE), None);
    assert_eq!(decide::other_stage(PHASE), Some(PHASE));
    assert_eq!(decide::stage_name(PHASE), PHASE);
    assert_eq!(decide::state_words(PHASE), "at spec-review");
    assert_eq!(
        decide::said(PHASE, 457, "alice"),
        "#457 is now at spec-review."
    );
    // A known kind is never other; what is not a short word is unreadable.
    assert_eq!(decide::other_stage("running"), None);
    for bad in ["", " spec", "-x", "spec<b>", "a\nb", &"x".repeat(41)] {
        assert_eq!(decide::other_stage(bad), None, "{bad:?}");
        assert_eq!(decide::stage_name(bad), "Unreadable", "{bad:?}");
        assert_eq!(
            decide::state_words(bad),
            "in a state that could not be read"
        );
        assert_eq!(
            decide::said(bad, 457, "alice"),
            "#457 changed, and its state could not be read."
        );
    }
    assert_eq!(decide::other_stage(&"x".repeat(40)).map(str::len), Some(40));
}

#[test]
fn the_list_and_the_bridge_keep_the_ticket() {
    let places = crate::common::places();
    let (list, _) = crate::common::tickets_in(&listed(PHASE), &places).unwrap();
    let t = list.iter().find(|t| t.n == 457).expect("kept");
    assert_eq!((t.stage, t.kind.as_str()), (None, PHASE));
    assert_eq!(t.release.as_deref(), Some("backlog"));
    assert_eq!(list.len(), 6);
    // One phase to another is a change of stage, and so is coming back.
    let (before, _) = crate::common::tickets_in(&listed("queued"), &places).unwrap();
    let (later, _) = crate::common::tickets_in(&listed("spec-signoff"), &places).unwrap();
    assert_eq!(
        decide::changes(&before, &list),
        vec![(457, "queued".to_owned(), PHASE.to_owned())]
    );
    assert_eq!(decide::changes(&list, &later).len(), 1);
    // The bridge's fragment is what it is with #457 in line: it notes only a
    // question or a stop.
    let now = 1_795_003_200_000;
    let with = bridge::fragment("acme", "http://o", now, Some(&list));
    let without = bridge::fragment("acme", "http://o", now, Some(&before));
    assert_eq!(with.to_string(), without.to_string());
    assert_eq!(with["ticketNotes"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn the_pages_reads_keep_the_ticket_and_its_word() {
    let (w, c) = world(PHASE).await;
    let r = w
        .call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let t = r.body["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["n"] == 457)
        .expect("listed")
        .clone();
    assert_eq!(
        (t["stage"].clone(), t["kind"].clone()),
        (Value::Null, json!(PHASE))
    );
    let r = w
        .call(
            Method::GET,
            &format!("{F}/search?q=console"),
            None,
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert!(
        r.body["tickets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["n"] == 457)
    );
    let r = w
        .call(Method::GET, &format!("{F}/t/457/view"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["stage"], Value::Null);
    assert_eq!(r.body["state"]["kind"], PHASE);
}

#[tokio::test]
async fn the_helper_sees_the_ticket_and_its_word_and_a_filter_passes_it_over() {
    let (w, c) = world(PHASE).await;
    w.model.says("It waits on the spec review.");
    let r = w
        .call(Method::GET, &format!("{F}/t/457"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let system = w.model.asked.lock().unwrap()[0][0].text().to_owned();
    assert!(system.contains("It stands: at spec-review."), "{system}");
    // The list tool: the ticket with its word, and no stage filter matches it.
    w.model.push(calls(
        "",
        &[
            ("list_tickets", json!({})),
            ("list_tickets", json!({"stage": "queue"})),
        ],
    ));
    w.model.says("Noted.");
    let v = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&c))
        .await
        .body["chat"]["version"]
        .clone();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "What is in line", "version": v})),
            Some(&c),
        )
        .await;
    assert!(r.status < 300, "{}", r.text);
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap().clone();
    let round = asked.iter().rev().find(|m| !results(m).is_empty()).unwrap();
    let got: Vec<Value> = results(round)
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    let all = got[0]["tickets"].as_array().unwrap();
    let t = all.iter().find(|t| t["number"] == 457).expect("listed");
    assert_eq!(
        (t["stage"].clone(), t["state"].clone()),
        (Value::Null, json!(PHASE))
    );
    // A known stage's ticket is written as before, with no state.
    assert!(
        all.iter()
            .filter(|t| t["number"] != 457)
            .all(|t| t.get("state").is_none())
    );
    let queued = got[1]["tickets"].as_array().unwrap();
    assert!(
        queued
            .iter()
            .all(|t| t["number"] != 457 && t["stage"] == json!(Stage::Queue))
    );
}

#[tokio::test]
async fn a_move_into_a_phase_is_told_by_its_word() {
    let (w, c) = world("queued").await;
    w.model.says("It is in line.");
    let r = w
        .call(Method::GET, &format!("{F}/t/457"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    w.industry.set(Ask::Tickets, listed(PHASE));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    let got = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&c))
        .await
        .body;
    let status = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|l| l["who"] == "status")
        .expect("told")
        .clone();
    assert_eq!(status["text"], "#457 is now at spec-review.");
    assert_eq!(status["status"]["from"], "queue");
    assert_eq!(status["status"]["to"], Value::Null);
    assert_eq!(status["status"]["fromName"], "In line");
    assert_eq!(status["status"]["toName"], PHASE);
}
