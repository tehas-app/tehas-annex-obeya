//! A blueprint's question and the presses that wait for the factory (D16,
//! D26): an answer is sent by the word the question offers for it, Reply to
//! the planner sends the person's own words, a press waits as pending until
//! the factory acts, and the helper keeps to all of it.

use hyper::Method;
use obeya_core::asks::{Press, PressKind};
use obeya_core::outcomes::{Refusal, Why};
use obeya_core::{answers, decide};
use serde_json::{Value, json};

use crate::common::{Ask, Sent, World, calls};

const F: &str = "/api/f/acme";

/// Industry's answer to an answer press: `act.answer.recorded.json` at
/// tehas-industry b82e214a.
const ACT_ANSWER: &str = include_str!("../industry-samples/act.answer.recorded.json");
/// Industry's answer to Reply to the planner: `act.reply.json` at
/// tehas-industry b82e214a.
const ACT_REPLY: &str = include_str!("../industry-samples/act.reply.json");
/// Industry's refusal of a press that waits already: the problem
/// `act.pending.refused.json`, as the samples' MANIFEST records it.
const ACT_PENDING_REFUSED: &str = include_str!("../industry-samples/act.pending.refused.json");

fn sample(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}

/// #457's view with its blueprint's question waiting: tehas's two answers,
/// Reply to the planner, and the drafted blueprint in the factory's newest
/// comment.
fn asking(pending: Value) -> Value {
    let mut v = crate::common::view(
        457,
        "question",
        "Waiting on an answer",
        json!([{"kind": "reply", "text": "Reply to the planner", "enabled": true, "why": null}]),
    );
    v["question"] = json!({"answers": [{"label": decide::blueprint::UPDATE_ISSUE, "choice": "update"},
                                       {"label": decide::blueprint::END_SESSION, "choice": "end"}], "why": null});
    v["logbook"] = json!([{"who": "tehas", "kind": "question", "text": format!(
        "Blueprint, turn 1.\n\n1. Count per account.\n\n- {}\n- {}", decide::blueprint::UPDATE_ISSUE, decide::blueprint::END_SESSION)}]);
    v["pending"] = pending;
    v
}

/// The ticket list with #457 in state `kind`, on its own.
fn listed(kind: &str) -> Value {
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 457 {
            row["state"]["kind"] = json!(kind);
        }
    }
    t
}

/// Signed in, with #457 in state `kind` on the list and `view` its view.
async fn world(kind: &str, view: Value) -> (World, String) {
    let w = World::new();
    w.industry.set(Ask::Tickets, listed(kind));
    let c = w.sign_in("alice").await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(Ask::Ticket(457), view.clone());
    w.industry.set(Ask::Press(457), view);
    // The intro of #457's chat, said with no tool.
    w.model.says("Its blueprint waits on you.");
    (w, c)
}

/// Opens #457's chat and says `text` there: the chat's id and its lines
/// after the turn.
async fn say(w: &World, c: &str, text: &str) -> (String, Value) {
    let r = w
        .call(Method::GET, &format!("{F}/t/457"), None, Some(c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let v = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(c))
        .await
        .body["chat"]["version"]
        .clone();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": text, "files": [], "version": v})),
            Some(c),
        )
        .await;
    assert!(r.status < 300, "{}", r.text);
    w.app.settled().await;
    let got = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(c))
        .await
        .body;
    (cid, got)
}

/// The results of the tools the last turn's first round called.
fn results(w: &World) -> Vec<Value> {
    let asked = w.model.asked.lock().unwrap().clone();
    let round = asked
        .iter()
        .rev()
        .find(|m| !crate::common::results(m).is_empty())
        .unwrap();
    crate::common::results(round)
        .into_iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect()
}

/// The system words of the last turn.
fn system_of_last(w: &World) -> String {
    let asked = w.model.asked.lock().unwrap().clone();
    asked.last().unwrap()[0].text().to_owned()
}

fn labels(line: &Value) -> Vec<String> {
    line["choices"]["items"]
        .as_array()
        .map(|l| {
            l.iter()
                .map(|i| i["label"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn last_helper(got: &Value) -> Value {
    got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|l| l["who"] == "helper")
        .unwrap()
        .clone()
}

#[test]
fn industrys_answers_to_the_new_presses_read_with_their_pending_press() {
    let a = sample(ACT_ANSWER);
    let v: answers::View = answers::read(&a["body"]).expect("an answer's view");
    let p = v.pending.clone().expect("the answer waits");
    assert_eq!(
        (p.kind.as_str(), p.choice.as_deref(), p.stale),
        ("answer", Some("option:1"), false)
    );
    // The question still offers every answer, each by its word; the one
    // that waits reads back as its label.
    let q = v.question.clone().unwrap();
    assert_eq!(
        q.offered().map(|(l, c)| (l, c.word())).collect::<Vec<_>>(),
        [
            ("Adopt all", "option:1".to_owned()),
            (decide::blueprint::UPDATE_ISSUE, "update".to_owned()),
            (decide::blueprint::END_SESSION, "end".to_owned())
        ]
    );
    let w = v.waiting().unwrap();
    assert_eq!(w.label, Some("Adopt all"));
    assert!(decide::presses::waits_already(
        Some(&w),
        PressKind::Answer,
        Some("Adopt all")
    ));
    assert!(!decide::presses::waits_already(
        Some(&w),
        PressKind::Answer,
        Some(decide::blueprint::UPDATE_ISSUE)
    ));
    // A word the question no longer offers has no label: never guessed.
    let mut gone = a["body"].clone();
    gone["question"]["answers"] =
        json!([{"label": decide::blueprint::END_SESSION, "choice": "end"}]);
    let v2: answers::View = answers::read(&gone).unwrap();
    assert_eq!(v2.waiting().unwrap().label, None);
    // A label without a word Obeya can send is not offered.
    gone["question"]["answers"] = json!([{"label": "Adopt all", "choice": "adopt"}, {"label": decide::blueprint::END_SESSION, "choice": "end"}]);
    let q: answers::Question = answers::read(&gone["question"]).unwrap();
    assert_eq!(q.choice_of("Adopt all"), None);
    assert_eq!(q.label_of("adopt"), None);
    assert_eq!(
        q.choice_of(decide::blueprint::END_SESSION)
            .map(|c| c.word())
            .as_deref(),
        Some("end")
    );
    // A question without its answers, or an answer without its word, does
    // not read.
    gone["question"] = json!({"choices": [decide::blueprint::END_SESSION], "why": null});
    assert!(answers::read::<answers::View>(&gone).is_none());
    gone["question"] = json!({"answers": [{"label": decide::blueprint::END_SESSION}], "why": null});
    assert!(answers::read::<answers::View>(&gone).is_none());
    let r = sample(ACT_REPLY);
    let v: answers::View = answers::read(&r["body"]).expect("a reply's view");
    let p = v.pending.expect("the reply waits");
    assert_eq!((p.kind.as_str(), p.choice), ("reply", None));
    assert!(v.actions.iter().any(|a| a.kind == "reply" && a.enabled));
    assert_eq!(r["body"]["actions"][5]["text"], decide::presses::REPLY);
    let x = sample(ACT_PENDING_REFUSED);
    assert_eq!(x["status"], 409);
    assert_eq!(x["body"]["title"], decide::presses::SENT_ALREADY);
    // A view without its pending does not read, nor does a pending that
    // does not: it is unreadable with the view, never a silent "nothing
    // waits" that offers a press again (A6, OB-46).
    let mut old = a["body"].clone();
    old.as_object_mut().unwrap().remove("pending");
    assert!(answers::read::<answers::View>(&old).is_none());
    old["pending"] = json!({"kind": 3});
    assert!(answers::read::<answers::View>(&old).is_none());
}

#[test]
fn a_pending_press_whose_kind_names_no_press_is_none_never_an_answer_sent() {
    let a = sample(ACT_ANSWER);
    // The answer that waits, as industry sends it, is said as waiting.
    assert!(obeya::tools::pending(&answers::read::<answers::View>(&a["body"]).unwrap()).is_some());
    // A kind Obeya does not know reads as a pending, but names no press:
    // nothing waits, and the helper is told of none (hard rule 4).
    let mut odd = a["body"].clone();
    odd["pending"]["kind"] = json!("nudge");
    let v: answers::View = answers::read(&odd).expect("the view still reads");
    assert_eq!(v.pending.as_ref().map(|p| p.kind.as_str()), Some("nudge"));
    assert!(v.waiting().is_none());
    assert!(obeya::tools::pending(&v).is_none());
}

#[tokio::test]
async fn a_reply_is_offered_only_in_the_persons_own_words_and_sends_them_once_pressed() {
    let (w, c) = world("question", asking(Value::Null)).await;
    let mine = "Count it per account, by eye";
    w.model.push(calls(
        "",
        &[
            (
                "propose_press",
                json!({"number": 457, "kind": "reply", "words": "Count it per address"}),
            ),
            (
                "propose_press",
                json!({"number": 457, "kind": "reply", "words": mine}),
            ),
        ],
    ));
    w.model
        .says("Press Reply to the planner to send it your words.");
    let (cid, got) = say(&w, &c, mine).await;
    let r = results(&w);
    assert_eq!(
        r[0]["error"],
        "a reply to the planner carries only the person's own words, quoted as they wrote them in this chat"
    );
    assert_eq!(r[1]["proposed"], true);
    let line = last_helper(&got);
    assert_eq!(
        labels(&line),
        [
            format!("Reply to the planner: {mine}"),
            "Not now".to_owned()
        ]
    );
    // Nothing is sent before the press.
    assert!(w.industry.calls(&Ask::Press(457)).is_empty());
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": line["seq"], "choice": "c1", "version": got["chat"]["version"]})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    let act = w.industry.calls(&Ask::Press(457));
    assert_eq!(
        act[0].sent,
        Sent::Press(Press::Reply {
            text: mine.to_owned()
        })
    );
}

#[tokio::test]
async fn a_reply_is_not_offered_where_no_question_of_the_planner_waits() {
    let (w, c) = world(
        "queued",
        crate::common::view(457, "queued", "Waiting its turn", json!([])),
    )
    .await;
    w.model.push(calls(
        "",
        &[(
            "propose_press",
            json!({"number": 457, "kind": "reply", "words": "By eye"}),
        )],
    ));
    w.model.says("");
    say(&w, &c, "By eye").await;
    assert_eq!(
        results(&w)[0]["error"],
        "no question of the planner waits for a reply"
    );
}

#[tokio::test]
async fn a_press_that_waits_for_the_factory_is_not_offered_again_until_it_is_stale() {
    let end = json!({"kind": "answer", "choice": "end", "by": "alice", "at": 0, "stale": false});
    let (w, c) = world("question", asking(end.clone())).await;
    w.model.push(calls(
        "",
        &[
            (
                "propose_press",
                json!({"number": 457, "kind": "answer", "choice": decide::blueprint::END_SESSION}),
            ),
            (
                "propose_press",
                json!({"number": 457, "kind": "answer", "choice": decide::blueprint::UPDATE_ISSUE}),
            ),
        ],
    ));
    w.model.says("");
    let (_, got) = say(&w, &c, "End the planning session").await;
    let r = results(&w);
    assert!(
        r[0]["error"]
            .as_str()
            .unwrap()
            .starts_with(decide::presses::SENT_ALREADY),
        "{}",
        r[0]
    );
    assert_eq!(
        r[0]["say"],
        decide::presses::pending_said(PressKind::Answer, Some(decide::blueprint::END_SESSION))
    );
    assert_eq!(r[1]["proposed"], true);
    assert_eq!(
        labels(&last_helper(&got)),
        [decide::blueprint::UPDATE_ISSUE, "Not now"]
    );
    // The briefing says it waits, and that it is never offered again.
    let system = system_of_last(&w);
    assert!(
        system.contains("never offer this press again while it waits"),
        "{system}"
    );
    let mut stale = end;
    stale["stale"] = json!(true);
    let (w, c) = world("question", asking(stale)).await;
    w.model.push(calls(
        "",
        &[(
            "propose_press",
            json!({"number": 457, "kind": "answer", "choice": decide::blueprint::END_SESSION}),
        )],
    ));
    w.model.says("");
    say(&w, &c, "End the planning session").await;
    assert_eq!(results(&w)[0]["proposed"], true);
    assert!(system_of_last(&w).contains(&decide::presses::stale_said(
        PressKind::Answer,
        Some(decide::blueprint::END_SESSION)
    )));
}

#[tokio::test]
async fn while_the_session_is_open_the_text_is_not_changed_from_the_chat() {
    let (w, c) = world("question", asking(Value::Null)).await;
    w.model.push(calls(
        "",
        &[
            (
                "propose_text",
                json!({"number": 457, "point": "Count per account."}),
            ),
            (
                "propose_change",
                json!({"number": 457, "body": "## What\n\nCount per account."}),
            ),
        ],
    ));
    w.model.says("");
    let (_, got) = say(&w, &c, "It should count per account").await;
    let r = results(&w);
    for x in &r {
        assert_eq!(x["error"], decide::text::session_text(457), "{x}");
    }
    assert!(
        labels(&last_helper(&got))
            .iter()
            .all(|l| l != decide::text::ADD_TO_TICKET && l != decide::text::CHANGE_TICKET)
    );
    assert!(w.industry.calls(&Ask::AddPoint(457)).is_empty());
    let system = system_of_last(&w);
    assert!(system.contains("A blueprint session is open."), "{system}");
    assert!(
        system.contains("\"drafted\":"),
        "the drafted blueprint is given: {system}"
    );
}

#[tokio::test]
async fn a_point_offered_before_the_session_opened_is_not_written_during_it() {
    let (w, c) = world(
        "queued",
        crate::common::view(457, "queued", "Waiting its turn", json!([])),
    )
    .await;
    w.model.push(calls(
        "",
        &[(
            "propose_text",
            json!({"number": 457, "point": "Count per account."}),
        )],
    ));
    w.model.says("Press Add to the ticket.");
    let (cid, got) = say(&w, &c, "It should count per account").await;
    let line = last_helper(&got);
    assert_eq!(labels(&line)[0], decide::text::ADD_TO_TICKET);
    // Then the blueprint's question opened the session.
    w.industry.set(Ask::Tickets, listed("question"));
    w.clock
        .fetch_add(60_000, std::sync::atomic::Ordering::SeqCst);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": line["seq"], "choice": "c1", "version": got["chat"]["version"]})),
            Some(&c),
        )
        .await;
    w.app.settled().await;
    assert!(
        w.industry.calls(&Ask::AddPoint(457)).is_empty(),
        "{}",
        r.text
    );
}

#[tokio::test]
async fn a_reply_press_sends_trimmed_words_and_says_once_that_it_waits() {
    let mut answered =
        asking(json!({"kind": "reply", "choice": null, "by": "alice", "at": 0, "stale": false}));
    answered["said"] = json!("Your reply is sent to the planner. It reads it on its next turn.");
    let (w, c) = world("question", asking(Value::Null)).await;
    w.industry.set(Ask::Press(457), answered);
    let (cid, _) = say(&w, &c, "Hello").await;
    for bad in [String::new(), " ".to_owned(), "a".repeat(4001)] {
        let r = w
            .call(
                Method::POST,
                &format!("{F}/t/457/act"),
                Some(json!({"kind": "reply", "text": bad})),
                Some(&c),
            )
            .await;
        assert_eq!(r.status, 400, "{}", r.text);
    }
    assert!(w.industry.calls(&Ask::Press(457)).is_empty());
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/457/act"),
            Some(json!({"kind": "reply", "text": "  By eye.  ", "extra": 1})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(
        w.industry.calls(&Ask::Press(457))[0].sent,
        Sent::Press(Press::Reply {
            text: "By eye.".to_owned()
        })
    );
    w.app.settled().await;
    let lines = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&c))
        .await
        .body["lines"]
        .clone();
    let notes: Vec<&str> = lines
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["who"] == "note")
        .map(|l| l["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        notes,
        [
            "@alice replied to the planner on #457",
            "Your reply to the planner is sent. The factory acts on it at its next look."
        ]
    );
    // The same press again while it waits: industry's words, as a conflict.
    w.industry.fail(
        Ask::Press(457),
        Refusal::new(Why::Conflict, Some(decide::presses::SENT_ALREADY)),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/457/act"),
            Some(json!({"kind": "reply", "text": "By eye."})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["error"], decide::presses::SENT_ALREADY);
}

#[tokio::test]
async fn the_turn_the_persons_reply_started_is_said_to_be_theirs() {
    let (w, c) = world("question", asking(Value::Null)).await;
    let (_, _) = say(&w, &c, "Hello").await;
    w.call(
        Method::POST,
        &format!("{F}/t/457/act"),
        Some(json!({"kind": "reply", "text": "By eye."})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    // The factory took the reply up: a new turn of the blueprint runs.
    let began = w.app.now() / 1000 + 30;
    let mut v = crate::common::view(457, "planning", "Drawing the blueprint", json!([]));
    v["progress"] = json!({"stages": [], "detail": {"rows": [[{"kind": "what", "text": "Drawing the blueprint"},
        {"kind": "since", "pre": "this turn ", "at": began}]]}});
    w.industry.set(Ask::Ticket(457), v);
    let r = w
        .call(Method::GET, &format!("{F}/t/457"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let ver = r.body["chat"]["version"].clone();
    w.model
        .says("Your answer started a new turn of the blueprint; it ends when that turn ends.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Why is it running?", "files": [], "version": ver})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let system = system_of_last(&w);
    assert!(
        system.contains("\"started_by\":\"the person's own press\""),
        "{system}"
    );
    assert!(system.contains(decide::blueprint::OWN_TURN));
    assert!(system.contains("Never say that the factory's maintainer"));
}

#[tokio::test]
async fn the_view_is_not_frozen_once_its_own_state_is_not() {
    // The list, read before the label came off, still says planning.
    let (w, c) = world("planning", asking(Value::Null)).await;
    let r = w
        .call(Method::GET, &format!("{F}/t/457/view"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["frozen"], false);
}

#[tokio::test]
async fn the_helpers_words_name_the_press_by_its_button() {
    let (w, c) = world(
        "queued",
        crate::common::view(457, "queued", "Waiting its turn", json!([])),
    )
    .await;
    w.model
        .says("Once it is ready, Ask for a plan has it drawn.");
    let (_, got) = say(&w, &c, "What now?").await;
    assert_eq!(
        last_helper(&got)["text"],
        "Once it is ready, Ask for a blueprint has it drawn."
    );
}
