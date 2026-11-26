//! An answer by a plugin (D34): from tehas 2.1 a plugin may answer a
//! question as the factory's bot, with `how` "plugin", `by` the bot's login
//! and a `plugin` naming it. It reaches Obeya as a logbook entry and a chat
//! item of the ticket's view. Obeya reads both and draws them by their
//! text, never as the person's own act, and the question's presses stay
//! open to the person.

use hyper::Method;
use obeya_core::asks::{AnswerAsk, Choice, Press, PressKind};
use obeya_core::{answers, decide};
use serde_json::{Value, json};

use crate::common::{Ask, Sent, World};

const F: &str = "/api/f/acme";
const BOT: &str = "tehas-acme[bot]";

/// The plugin that answered, as tehas 2.1 names it.
fn plugin() -> Value {
    json!({"name": "audit", "commit": "0123456789abcdef0123456789abcdef01234567"})
}

/// #418's view with its question open, answered already by a plugin: the
/// answer in the logbook and in the chat, each with fields Obeya does not
/// know (`how`, `by`, `plugin`, and `blocks` on a chat item, D31), and a
/// logbook entry and a chat item of kinds it does not know.
fn answered_by_a_plugin() -> Value {
    let mut v = crate::common::view(418, "question", "Waiting on an answer", json!([]));
    v["question"] = json!({"answers": [{"label": "Per account", "choice": "option:1"},
                                       {"label": "Per internet address", "choice": "option:2"}], "why": null});
    v["logbook"] = json!([
        {"id": "q", "at": 1_793_781_600, "who": "tehas", "kind": "question", "text": "Per account, or per internet address?"},
        {"id": "a", "at": 1_793_781_700, "who": BOT, "kind": "answer", "how": "plugin", "by": BOT,
         "plugin": plugin(), "text": "Per account."},
        {"id": "b", "at": 1_793_781_800, "who": BOT, "kind": "widget", "text": "The audit's summary.",
         "blocks": [{"type": "table", "rows": [["a", "b"]]}]},
    ]);
    v["chat"] = json!([
        {"id": 1, "at": 1_793_781_700, "kind": "press", "who": BOT, "how": "plugin", "by": BOT,
         "plugin": plugin(), "text": "Answered: Per account", "logged": null},
        {"id": 2, "at": 1_793_781_800, "kind": "widget", "who": BOT, "text": "The audit's summary.",
         "blocks": [{"type": "table", "rows": [["a", "b"]]}]},
    ]);
    v
}

/// Signed in as alice, with #418's view answered by a plugin.
async fn world() -> (World, String) {
    let w = World::new();
    w.industry.set(Ask::Ticket(418), answered_by_a_plugin());
    let c = w.sign_in("alice").await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    (w, c)
}

#[test]
fn an_answer_by_a_plugin_reads_with_its_unknown_how_and_fields() {
    let v: answers::View = answers::read(&answered_by_a_plugin()).expect("reads");
    let log: Vec<(Option<&str>, &str, &str)> = v
        .logbook
        .iter()
        .map(|e| (e.who.as_deref(), e.kind.as_str(), e.text.as_str()))
        .collect();
    assert_eq!(
        log,
        [
            (
                Some("tehas"),
                "question",
                "Per account, or per internet address?"
            ),
            (Some(BOT), "answer", "Per account."),
            (Some(BOT), "widget", "The audit's summary."),
        ]
    );
    // Nothing waits: the plugin's answer is no press of the person's.
    assert!(v.waiting().is_none());
    assert_eq!(v.question.as_ref().unwrap().answers.len(), 2);
    // Read as a library caller reads it.
    let bytes = serde_json::to_vec(&answered_by_a_plugin()).unwrap();
    let t = obeya_adapters::industry::read::ticket(200, &bytes).expect("reads");
    assert!(t.view.is_some());
}

#[test]
fn an_answer_by_a_plugin_is_never_the_persons_press() {
    let v = answered_by_a_plugin();
    // The bot's press is someone else's, for every person.
    assert_eq!(
        decide::blueprint::others_pressed(
            &obeya_adapters::industry::read::ticket(200, &serde_json::to_vec(&v).unwrap())
                .unwrap()
                .doc
                .presses(),
            "alice"
        ),
        [1_793_781_700]
    );
    let read: answers::View = answers::read(&v).unwrap();
    for (label, choice) in [
        ("Per account", "option:1"),
        ("Per internet address", "option:2"),
    ] {
        assert!(!decide::presses::waits_already(
            read.waiting().as_ref(),
            PressKind::Answer,
            Some(label)
        ));
        assert_eq!(
            read.question.as_ref().unwrap().choice_of(label),
            Choice::of(choice)
        );
    }
    let doc = answers::Verbatim::parse(&serde_json::to_vec(&v).unwrap()).unwrap();
    assert_eq!(obeya::tools::pending(&doc), None);
}

#[tokio::test]
async fn the_pages_view_passes_the_plugins_answer_on_by_its_text() {
    let (w, c) = world().await;
    let r = w
        .call(Method::GET, &format!("{F}/t/418/view"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let log = r.body["logbook"].as_array().unwrap();
    assert_eq!(log.len(), 3);
    assert_eq!(
        (&log[1]["who"], &log[1]["text"], &log[1]["plugin"]),
        (&json!(BOT), &json!("Per account."), &plugin())
    );
    assert_eq!(log[2]["text"], "The audit's summary.");
    assert_eq!(r.body["chat"].as_array().unwrap().len(), 2);
    assert_eq!(r.body["pending"], Value::Null);
    assert_eq!(r.body["question"]["answers"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn the_questions_presses_stay_open_after_a_plugins_answer() {
    let (w, c) = world().await;
    let mut after = answered_by_a_plugin();
    after["pending"] =
        json!({"kind": "answer", "choice": "option:2", "by": "alice", "at": 0, "stale": false});
    after["said"] = json!("Your answer is recorded.");
    w.industry.set(Ask::Press(418), after);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/418/act"),
            Some(json!({"kind": "answer", "choice": "Per internet address"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(
        w.industry.calls(&Ask::Press(418))[0].sent,
        Sent::Press(Press::Answer(AnswerAsk {
            choice: Choice::Option(2),
            by: "alice".to_owned()
        }))
    );
}
