//! A ticket in a stage Obeya does not know (D28): a plugin's phase, which
//! industry sends as the kind `phase` with its label `tehas:p-<name>` in
//! `state.phase` (D32). Every server path keeps the ticket, names its stage
//! by the label without tehas's prefix and freezes it as its own work under
//! way. A phase with no readable label is the stage "phase", and a state
//! word of its own is named as it came; only what is not a word at all is
//! unreadable.

use hyper::Method;
use obeya::bridge;
use obeya::decide::{self, state::Stage};
use serde_json::{Value, json};

use crate::common::{Ask, World, calls, results};

const F: &str = "/api/f/acme";
/// The sample plugin's phase, as industry labels it, and as Obeya names it.
const LABEL: &str = "tehas:p-audit-review";
const NAME: &str = "audit-review";

/// Industry's state for a ticket in the sample plugin's phase.
fn phase() -> Value {
    json!({"kind": "phase", "phase": LABEL, "says": "In tehas:p-audit-review", "tone": "run"})
}

/// Industry's state of kind `kind`, with no phase.
fn plain(kind: &str) -> Value {
    json!({"kind": kind, "says": "x", "tone": "go"})
}

/// The ticket list with #457 in `state`.
fn listed(state: Value) -> Value {
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 457 {
            row["state"] = state.clone();
        }
    }
    t
}

/// Signed in, with #457 in `state` on the list and as its view.
async fn world(state: Value) -> (World, String) {
    let w = World::new();
    w.industry.set(Ask::Tickets, listed(state.clone()));
    let mut view = crate::common::view(457, "queued", "", json!([]));
    view["state"] = state;
    w.industry.set(Ask::Ticket(457), view);
    let c = w.sign_in("alice").await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    (w, c)
}

#[test]
fn a_plugins_phase_is_named_by_its_label_without_the_prefix_and_frozen() {
    let kind = decide::state::kind_of("phase", Some(LABEL));
    assert_eq!(kind, LABEL);
    assert_eq!(decide::state::stage(&kind), None);
    assert_eq!(decide::state::phase_name(&kind), Some(NAME));
    assert_eq!(decide::state::other_stage(&kind), Some(NAME));
    assert_eq!(decide::state::stage_name(&kind), NAME);
    assert_eq!(decide::state::state_words(&kind), "at audit-review");
    assert_eq!(
        decide::state::said(&kind, 457, "alice"),
        "#457 is now at audit-review."
    );
    // A plugin's phase is the factory working on the ticket.
    assert!(decide::state::own_frozen(&kind));
    assert!(decide::state::frozen_now(&kind, None));
    // A label is read only with the kind phase; another kind is as it came.
    assert_eq!(decide::state::kind_of("running", Some(LABEL)), "running");
    assert_eq!(decide::state::kind_of("queued", None), "queued");
}

#[test]
fn a_phase_with_no_readable_label_is_the_stage_phase_never_guessed() {
    let long = format!("tehas:p-{}", "x".repeat(41));
    for label in [
        None,
        Some(""),
        Some("audit-review"),
        Some("tehas:p-"),
        Some("tehas:p-<b>"),
        Some("tehas:p- x"),
        Some(long.as_str()),
    ] {
        let kind = decide::state::kind_of("phase", label);
        assert_eq!(kind, "phase", "{label:?}");
        assert_eq!(decide::state::stage(&kind), None);
        assert_eq!(decide::state::stage_name(&kind), "phase");
        assert_eq!(decide::state::state_words(&kind), "at phase");
        assert!(!decide::state::own_frozen(&kind), "{label:?}");
    }
    assert!(decide::state::own_frozen(&decide::state::kind_of(
        "phase",
        Some(&format!("tehas:p-{}", "x".repeat(40)))
    )));
}

#[test]
fn a_word_obeya_does_not_know_names_its_own_stage() {
    const WORD: &str = "spec-review";
    assert_eq!(decide::state::stage(WORD), None);
    assert_eq!(decide::state::other_stage(WORD), Some(WORD));
    assert_eq!(decide::state::stage_name(WORD), WORD);
    assert_eq!(decide::state::state_words(WORD), "at spec-review");
    assert!(!decide::state::own_frozen(WORD));
    assert_eq!(
        decide::state::said(WORD, 457, "alice"),
        "#457 is now at spec-review."
    );
    // A known kind is never other; what is not a short word is unreadable.
    assert_eq!(decide::state::other_stage("running"), None);
    for bad in ["", " spec", "-x", "spec<b>", "a\nb", &"x".repeat(41)] {
        assert_eq!(decide::state::other_stage(bad), None, "{bad:?}");
        assert_eq!(decide::state::stage_name(bad), "Unreadable", "{bad:?}");
        assert_eq!(
            decide::state::state_words(bad),
            "in a state that could not be read"
        );
        assert_eq!(
            decide::state::said(bad, 457, "alice"),
            "#457 changed, and its state could not be read."
        );
    }
    assert_eq!(
        decide::state::other_stage(&"x".repeat(40)).map(str::len),
        Some(40)
    );
}

#[test]
fn the_list_and_the_bridge_keep_the_ticket() {
    let places = crate::common::places();
    let (list, _) = crate::common::tickets_in(&listed(phase()), &places).unwrap();
    let t = list.iter().find(|t| t.n == 457).expect("kept");
    assert_eq!((t.stage, t.kind.as_str()), (None, LABEL));
    assert!(t.frozen, "its own work is under way");
    assert_eq!(t.says, "In audit-review.");
    assert_eq!(t.release.as_deref(), Some("backlog"));
    assert_eq!(list.len(), 6);
    // One phase to another is a change of stage, and so is coming back.
    let (before, _) = crate::common::tickets_in(&listed(plain("queued")), &places).unwrap();
    let signoff =
        json!({"kind": "phase", "phase": "tehas:p-audit-signoff", "says": "x", "tone": "run"});
    let (later, _) = crate::common::tickets_in(&listed(signoff), &places).unwrap();
    assert_eq!(
        decide::news::changes(&before, &list),
        vec![(457, "queued".to_owned(), LABEL.to_owned())]
    );
    assert_eq!(decide::news::changes(&list, &later).len(), 1);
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
    let (w, c) = world(phase()).await;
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
        (t["stage"].clone(), t["kind"].clone(), t["frozen"].clone()),
        (Value::Null, json!(LABEL), json!(true))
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
    assert_eq!(r.body["state"]["kind"], LABEL);
    assert_eq!(r.body["state"]["phase"], LABEL);
    assert_eq!(r.body["state"]["says"], "In audit-review.");
    assert_eq!(r.body["frozen"], true);
}

#[tokio::test]
async fn a_phase_with_no_label_is_kept_as_the_stage_phase_and_not_frozen() {
    let (w, c) = world(json!({"kind": "phase", "says": "In a phase", "tone": "run"})).await;
    let r = w
        .call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let t = r.body["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["n"] == 457)
        .expect("listed")
        .clone();
    assert_eq!(
        (t["stage"].clone(), t["kind"].clone(), t["frozen"].clone()),
        (Value::Null, json!("phase"), json!(false))
    );
    let r = w
        .call(Method::GET, &format!("{F}/t/457/view"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["state"]["kind"], "phase");
    assert_eq!(r.body["frozen"], false);
}

#[tokio::test]
async fn the_helper_sees_the_ticket_and_its_word_and_a_filter_passes_it_over() {
    let (w, c) = world(phase()).await;
    w.model.says("It is in the audit review.");
    let r = w
        .call(Method::GET, &format!("{F}/t/457"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let system = w.model.asked.lock().unwrap()[0][0].text().to_owned();
    assert!(system.contains("It stands: at audit-review."), "{system}");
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
        (Value::Null, json!(NAME))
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
    let (w, c) = world(plain("queued")).await;
    w.model.says("It is in line.");
    let r = w
        .call(Method::GET, &format!("{F}/t/457"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    w.industry.set(Ask::Tickets, listed(phase()));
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
    assert_eq!(status["text"], "#457 is now at audit-review.");
    assert_eq!(status["status"]["from"], "queue");
    assert_eq!(status["status"]["to"], Value::Null);
    assert_eq!(status["status"]["fromName"], "In line");
    assert_eq!(status["status"]["toName"], NAME);
}
