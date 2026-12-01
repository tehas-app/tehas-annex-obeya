//! A ticket's chat while its work goes on (D6), and a change to what a
//! ticket does, shown first and made by the person's press.

use hyper::Method;
use obeya_core::asks::ChangeAsk;
use obeya_core::decide;
use obeya_core::outcomes::{Down, Refusal, Why};
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

use obeya_port::model::Message;

use crate::common::{Ask, NOW, Sent, World, calls};

const F: &str = "/api/f/acme";
const TEXT: &str = "## What\n\nFaster first load.\n\n## Done when\n\nIt is fast.";
const CHANGED: &str = "## What\n\nFaster first load.\n\n## Done when\n\nIt loads in one second.";
const TITLE: &str = "Faster first load of the console";

async fn signed_in() -> (World, String) {
    let w = World::new();
    let c = w.sign_in("alice").await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    (w, c)
}

async fn chat(w: &World, c: &str, cid: &str) -> Value {
    w.call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(c))
        .await
        .body
}

fn version(v: &Value) -> u64 {
    v["chat"]["version"].as_u64().unwrap()
}

/// Industry's view of #457 with `text`, which the person may change or not.
fn view_457(text: &str, may: bool) -> Value {
    let mut v = crate::common::view(457, "queued", "Assigned to be worked on", json!([]));
    v["title"] = json!(TITLE);
    v["text"] = json!(text);
    v["walk"]["may_change"] = json!(may);
    v
}

/// Opens the chat about `n`, whose intro is the model's next answers: its
/// id and the chat.
async fn open(w: &World, c: &str, n: u64) -> (String, Value) {
    let r = w
        .call(Method::GET, &format!("{F}/t/{n}"), None, Some(c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let got = chat(w, c, &cid).await;
    (cid, got)
}

/// What each tool answered in the turns so far, in order.
fn tool_results(w: &World) -> Vec<Value> {
    let asked = w.model.asked.lock().unwrap().clone();
    let mut out: Vec<Value> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for round in asked {
        for (i, m) in round.iter().enumerate() {
            if let Message::Tool { call, result } = m
                && seen.insert((call.clone(), i, result.as_str().to_owned()))
            {
                out.push(serde_json::from_str(result.as_str()).unwrap());
            }
        }
    }
    out
}

async fn say(w: &World, c: &str, cid: &str, text: &str) {
    let got = chat(w, c, cid).await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": text, "files": [], "version": version(&got)})),
            Some(c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
}

async fn choose(w: &World, c: &str, cid: &str, seq: &Value, extra: Value) -> crate::common::Got {
    let got = chat(w, c, cid).await;
    let mut body = json!({"seq": seq, "choice": "c1", "version": version(&got)});
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/choose"),
        Some(body),
        Some(c),
    )
    .await
}

/// The chat about #457, whose intro proposes [`CHANGED`].
async fn proposed(w: &World, c: &str) -> (String, Value) {
    w.industry.set(Ask::Ticket(457), view_457(TEXT, true));
    w.model.push(calls(
        "Press Change the ticket to have it load in one second.",
        &[("propose_change", json!({"number": 457, "body": CHANGED}))],
    ));
    w.model
        .says("Press Change the ticket to have it load in one second.");
    open(w, c, 457).await
}

#[tokio::test]
async fn a_change_to_what_a_ticket_does_is_shown_first_and_made_by_the_press() {
    let (w, c) = signed_in().await;
    w.industry
        .set(Ask::Change(457), json!({"number": 457, "changed": true}));
    let (cid, got) = proposed(&w, &c).await;
    let line = &got["lines"][0];
    assert_eq!(line["edit"]["state"], "open");
    assert_eq!(line["edit"]["was"], TEXT);
    assert_eq!(line["edit"]["body"], CHANGED);
    assert_eq!(line["edit"]["title"], TITLE);
    assert!(
        line["text"]
            .as_str()
            .unwrap()
            .ends_with(decide::text::CHANGE_ENDS_GO_AHEAD)
    );
    let labels: Vec<&str> = line["choices"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["Change the ticket", "Not now"]);
    // Nothing is written before the press.
    assert!(w.industry.calls(&Ask::Change(457)).is_empty());
    // The words sent are the line's as kept, never the page's.
    let r = choose(
        &w,
        &c,
        &cid,
        &line["seq"],
        json!({"body": "Something else."}),
    )
    .await;
    assert_eq!(r.status, 202, "{}", r.text);
    let sent = w.industry.calls(&Ask::Change(457));
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].sent,
        Sent::Change(ChangeAsk {
            title: TITLE.to_owned(),
            body: CHANGED.to_owned()
        })
    );
    assert_eq!(sent[0].session.as_deref(), Some("frame-alice"));
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    assert_eq!(lines[0]["edit"]["state"], "made");
    let notes: Vec<&str> = lines
        .iter()
        .filter(|l| l["who"] == "note")
        .map(|l| l["text"].as_str().unwrap())
        .collect();
    // The note names no words of the change.
    assert_eq!(notes, ["@alice changed #457's text"]);
    // Pressed once, it cannot be pressed again.
    let r = choose(&w, &c, &cid, &lines[0]["seq"], json!({})).await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(w.industry.calls(&Ask::Change(457)).len(), 1);
}

#[tokio::test]
async fn a_change_on_text_that_changed_since_is_refused() {
    let (w, c) = signed_in().await;
    let (cid, got) = proposed(&w, &c).await;
    w.industry.set(
        Ask::Ticket(457),
        view_457("## What\n\nSomething else now.", true),
    );
    let r = choose(&w, &c, &cid, &got["lines"][0]["seq"], json!({})).await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(r.body["error"], decide::text::text_stale(457));
    assert!(w.industry.calls(&Ask::Change(457)).is_empty());
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["lines"][0]["edit"]["state"], "stale");
}

#[tokio::test]
async fn industrys_refusal_of_a_change_is_said_plainly() {
    let (w, c) = signed_in().await;
    w.industry.fail(
        Ask::Change(457),
        Refusal::new(
            Why::Forbidden,
            Some("only the author or a triager may change this issue on GitHub"),
        ),
    );
    let (cid, got) = proposed(&w, &c).await;
    let r = choose(&w, &c, &cid, &got["lines"][0]["seq"], json!({})).await;
    assert_eq!(r.status, 403, "{}", r.text);
    assert_eq!(r.body["error"], decide::text::not_yours(457));
    w.industry.fail(
        Ask::Change(457),
        Refusal::new(Why::Conflict, Some("the issue is closed on GitHub")),
    );
    let got = chat(&w, &c, &cid).await;
    let r = choose(&w, &c, &cid, &got["lines"][0]["seq"], json!({})).await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert!(!r.body["error"].as_str().unwrap().contains("GitHub"));
}

#[tokio::test]
async fn a_later_proposal_replaces_the_open_one() {
    let (w, c) = signed_in().await;
    let (cid, got) = proposed(&w, &c).await;
    let first = got["lines"][0]["seq"].clone();
    w.model.push(calls(
        "Press Change the ticket.",
        &[(
            "propose_change",
            json!({"number": 457, "body": format!("{CHANGED}\n\nOn a phone too.")}),
        )],
    ));
    w.model.says("Press Change the ticket.");
    say(&w, &c, &cid, "On a phone too").await;
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    assert_eq!(lines[0]["edit"]["state"], "replaced");
    assert_eq!(lines.last().unwrap()["edit"]["state"], "open");
    let r = choose(&w, &c, &cid, &first, json!({})).await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert!(w.industry.calls(&Ask::Change(457)).is_empty());
}

#[tokio::test]
async fn a_change_is_refused_where_it_does_not_belong() {
    let (w, c) = signed_in().await;
    w.industry.set(Ask::Ticket(457), view_457(TEXT, true));
    let long = "x".repeat(decide::text::TEXT_CHARS + 1);
    w.model.push(calls(
        "",
        &[
            ("propose_change", json!({"number": 431, "body": CHANGED})),
            ("propose_change", json!({"number": 457, "body": TEXT})),
            ("propose_change", json!({"number": 457, "body": long})),
        ],
    ));
    w.model.says("It stays as it is.");
    let (_, got) = open(&w, &c, 457).await;
    assert!(got["lines"][0].get("edit").is_none());
    // Frozen: the ticket is being built.
    w.model.push(calls(
        "",
        &[("propose_change", json!({"number": 440, "body": CHANGED}))],
    ));
    w.model.says("It is frozen.");
    open(&w, &c, 440).await;
    // Not the person's to change.
    let mut v = view_457(TEXT, false);
    v["issue"] = json!(431);
    w.industry.set(Ask::Ticket(431), v);
    w.model.push(calls(
        "",
        &[("propose_change", json!({"number": 431, "body": CHANGED}))],
    ));
    w.model.says("Only its author can.");
    open(&w, &c, 431).await;
    let errors: Vec<String> = tool_results(&w)
        .iter()
        .map(|v| v["error"].as_str().unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        errors,
        [
            "only this chat's ticket, or a ticket of its epic, is changed from it".to_owned(),
            "that is the text as it is".to_owned(),
            "the text is too long".to_owned(),
            decide::text::text_frozen(440, "running"),
            decide::text::not_yours(431),
        ]
    );
}

/// A draft is held to a ticket's limits, `decide::text`'s, and refused
/// in the same words as before they were built from them.
#[tokio::test]
async fn a_draft_is_refused_past_a_tickets_limits() {
    let (w, c) = signed_in().await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&c),
        )
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let title = "t".repeat(decide::text::TITLE_CHARS);
    let long = "x".repeat(decide::text::TEXT_CHARS + 1);
    let draft = |title: &str, body: &str, subs: Value| json!({"kind": "idea", "title": title, "body": body, "subs": subs});
    let sub = |title: &str, body: &str| json!([{"title": title, "body": body}]);
    w.model.push(calls(
        "",
        &[
            (
                "draft_ticket",
                draft(&format!("{title}t"), "New.", json!([])),
            ),
            ("draft_ticket", draft("Two\nlines", "New.", json!([]))),
            ("draft_ticket", draft(&title, &long, json!([]))),
        ],
    ));
    // Three tools a round: the sub-tickets' in a second.
    w.model.push(calls(
        "",
        &[
            (
                "draft_ticket",
                draft("Box", "New.", sub(&format!("{title}t"), "It.")),
            ),
            ("draft_ticket", draft("Box", "New.", sub("Part", &long))),
        ],
    ));
    w.model.says("It stays as it is.");
    say(&w, &c, &cid, "A search box").await;
    let errors: Vec<String> = tool_results(&w)
        .iter()
        .map(|v| v["error"].as_str().unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        errors,
        [
            "give a title of one line, at most 256 characters",
            "give a title of one line, at most 256 characters",
            "the body is too long",
            "give each sub-ticket a title of one line, at most 256 characters",
            "a sub-ticket's body is too long",
        ]
    );
    assert_eq!(
        decide::text::title_refused(),
        "give a title of one line, at most 256 characters"
    );
}

#[tokio::test]
async fn a_tickets_chat_drafts_no_new_ticket() {
    let (w, c) = signed_in().await;
    w.model.push(calls(
        "",
        &[(
            "draft_ticket",
            json!({"kind": "idea", "title": "Something new", "body": "New."}),
        )],
    ));
    w.model.says("It stays as it is.");
    let (_, got) = open(&w, &c, 457).await;
    assert!(
        got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l.get("draft").is_none())
    );
    assert_eq!(
        tool_results(&w)[0]["error"],
        "that tool is not for this chat"
    );
    let offered = w.model.offered();
    assert!(!offered[0].contains(&"draft_ticket"));
    assert!(offered[0].contains(&"propose_change"));
}

/// The factory's tickets with six finished ones, the sample's spans.
fn with_finished(w: &World) {
    let mut t = crate::common::tickets();
    let base = t["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["issue"] == 457)
        .unwrap()
        .clone();
    for (n, plan, prod) in [
        (409, 1800, 6000),
        (410, 2100, 7800),
        (411, 2460, 8760),
        (416, 2400, 10200),
        (422, 3000, 13800),
        (423, 3600, 15600),
    ] {
        let mut row = base.clone();
        row["issue"] = json!(n);
        row["state"] = json!({"kind": "done", "says": "Done", "tone": "go"});
        t["tickets"].as_array_mut().unwrap().push(row);
        let mut v = crate::common::view(n, "done", "Done", json!([]));
        v["progress"] = json!({"stages": [], "detail": {"at": 5, "tone": "ship", "ask": false, "ticks": null, "rows": [
            [{"kind": "what", "text": "Shipped"}],
            [{"kind": "took", "pre": "planning ", "seconds": plan}, {"kind": "took", "pre": "production ", "seconds": prod}]]}});
        w.industry.set(Ask::Ticket(n), v);
    }
    w.industry.set(Ask::Tickets, t);
}

#[tokio::test]
async fn a_question_about_work_being_built_is_answered_with_an_estimate() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    with_finished(&w);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let mut v = crate::common::view(440, "running", "Being worked on", json!([]));
    v["progress"] = json!({"stages": [], "detail": {"at": 3, "tone": "prod", "ask": false, "ticks": {"at": 6, "total": 11}, "rows": [
        [{"kind": "what", "text": "Writing the code"}, {"kind": "since", "pre": "this step ", "at": NOW / 1000 - 1080}]]}});
    w.industry.set(Ask::Ticket(440), v);
    w.model.push(calls(
        "",
        &[
            ("read_progress", json!({"number": 440})),
            ("read_progress", json!({"number": 457})),
        ],
    ));
    w.model.says("It is being built.");
    let (cid, got) = open(&w, &c, 440).await;
    let results = tool_results(&w);
    let p = &results[0];
    assert_eq!(
        p["estimate"],
        json!({"atLeastHours": 5, "from": 6, "longerThanUsual": false})
    );
    assert_eq!(p["progress"]["step"], json!({"at": 6, "total": 11}));
    assert_eq!(p["cannot"], decide::frozen::FROZEN_CANNOT);
    assert_eq!(
        p["say"],
        "#440 is being built: writing the code, at step 6 of 11. It cannot be paused or pulled from the production line until the work is done. Going by the last 6 finished tickets, it takes at least 5 hours more. It may take longer."
    );
    assert_eq!(
        results[1]["error"],
        "the ticket is not being blueprinted or built now"
    );
    // The brief says it cannot be paused, and where it stands.
    let asked = w.model.asked.lock().unwrap().clone();
    let system = asked[0][0].text();
    assert!(system.contains(decide::frozen::FROZEN_CANNOT));
    assert!(system.contains("Writing the code"));
    assert!(got["lines"][0]["text"] == "It is being built.");
    // A finished ticket's span is read once.
    w.model
        .push(calls("", &[("read_progress", json!({"number": 440}))]));
    w.model.says("Still being built.");
    say(&w, &c, &cid, "How far along is it?").await;
    assert_eq!(w.industry.calls(&Ask::Ticket(409)).len(), 1);
}

#[tokio::test]
async fn the_progress_of_a_view_that_does_not_read_says_nothing_of_its_state() {
    // The progress is read by key, and the state's word only as read: a
    // state that does not read gives the helper null says, never a stage
    // of the server's making (rule 4).
    let w = World::new();
    let c = w.sign_in("alice").await;
    with_finished(&w);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let mut v = crate::common::view(440, "running", "Being worked on", json!([]));
    v["state"]["says"] = json!(7);
    v["progress"] = json!({"stages": [], "detail": {"at": 3, "tone": "prod", "ask": false, "ticks": null, "rows": [
        [{"kind": "what", "text": "Writing the code"}]]}});
    w.industry.set(Ask::Ticket(440), v);
    w.model
        .push(calls("", &[("read_progress", json!({"number": 440}))]));
    w.model.says("It is being built.");
    open(&w, &c, 440).await;
    let results = tool_results(&w);
    assert!(
        results[0].get("says").is_some_and(|v| v.is_null()),
        "says is null, not missing and not guessed: {}",
        results[0]
    );
    // The progress itself still reaches the helper, read by key.
    assert!(results[0]["say"].is_string(), "{}", results[0]);
}

/// The whole progress object the helper reads, as bytes: its keys in this
/// order, a step as `{at,total}`, a round as `{at,limit}`, and null for what
/// the box does not say.
#[tokio::test]
async fn the_progress_the_helper_reads_is_written_key_by_key_in_order() {
    let (w, c) = signed_in().await;
    let mut v = crate::common::view(440, "running", "Being worked on", json!([]));
    v["progress"] = json!({"stages": [], "detail": {"at": 3, "tone": "prod", "ask": false, "ticks": {"at": 6, "total": 11}, "rows": [
        [{"kind": "what", "text": " Writing the code "}, {"kind": "round", "at": 2, "limit": 3, "stopped": false}],
        [{"kind": "value", "pre": "turn ", "value": "4", "post": ""}, {"kind": "since", "pre": "this step ", "at": NOW / 1000 - 600}]]}});
    w.industry.set(Ask::Ticket(440), v);
    let mut v = crate::common::view(419, "running", "Being worked on", json!([]));
    v["progress"] = json!({"stages": [], "detail": {"at": 3, "tone": "prod", "ask": false, "ticks": null, "rows": [
        [{"kind": "round", "at": 1, "limit": null, "stopped": false}]]}});
    w.industry.set(Ask::Ticket(419), v);
    w.model.push(calls(
        "",
        &[
            ("read_progress", json!({"number": 440})),
            ("read_progress", json!({"number": 419})),
        ],
    ));
    w.model.says("It is being built.");
    open(&w, &c, 440).await;
    let bytes: Vec<String> = tool_results(&w)
        .iter()
        .map(|r| serde_json::to_string(&r["progress"]).unwrap())
        .collect();
    assert_eq!(
        bytes,
        [
            r#"{"doing":"Writing the code","step":{"at":6,"total":11},"turn":4,"round":{"at":2,"limit":3}}"#,
            r#"{"doing":null,"step":null,"turn":null,"round":{"at":1,"limit":null}}"#,
        ]
    );
}

#[tokio::test]
async fn nothing_is_kept_for_later_outside_frozen_work() {
    let (w, c) = signed_in().await;
    w.model.push(calls("", &[("keep_for_later", json!({}))]));
    w.model.says("It stays as it is.");
    let (_, got) = open(&w, &c, 457).await;
    assert_eq!(
        tool_results(&w)[0]["error"],
        "only while the work on this ticket goes on"
    );
    assert!(
        got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["queued"].is_null())
    );
}

#[tokio::test]
async fn a_line_kept_while_the_epic_was_frozen_is_answered_when_it_ends() {
    let (w, c) = signed_in().await;
    // #418 is frozen while its epic's #419 is built.
    w.model.says("It waits for the epic.");
    let (cid, _) = open(&w, &c, 418).await;
    w.model.push(calls("", &[("keep_for_later", json!({}))]));
    w.model.says(&decide::frozen::kept_said(418, "question"));
    say(&w, &c, &cid, "Change it so it counts per account").await;
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    let kept = lines.iter().find(|l| l["who"] == "person").unwrap();
    assert_eq!(kept["queued"], "waiting");
    assert!(
        lines.last().unwrap()["text"]
            .as_str()
            .unwrap()
            .starts_with("Kept. #418 is frozen while its epic is being worked on")
    );
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 419 {
            row["state"]["kind"] = json!("in_review");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.model
        .says("What you asked while it was frozen: it counts per account.");
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    let kept = lines.iter().find(|l| l["who"] == "person").unwrap();
    assert_eq!(kept["queued"], "answered");
    assert!(
        lines.last().unwrap()["text"]
            .as_str()
            .unwrap()
            .starts_with(obeya::turn::CATCH_UP)
    );
}

#[tokio::test]
async fn a_part_whose_work_ends_waits_for_the_rest_of_its_epic() {
    let (w, c) = signed_in().await;
    let state = |kinds: &[(u64, &str)]| {
        let mut t = crate::common::tickets();
        for row in t["tickets"].as_array_mut().unwrap() {
            for (n, k) in kinds {
                if row["issue"] == *n {
                    row["state"]["kind"] = json!(k);
                }
            }
        }
        t
    };
    // #418 and #419 are both being built.
    w.industry.set(Ask::Tickets, state(&[(418, "running")]));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    w.model.says("It is being built.");
    let (cid, _) = open(&w, &c, 418).await;
    w.model.push(calls("", &[("keep_for_later", json!({}))]));
    w.model.says(&decide::frozen::kept_said(418, "running"));
    say(&w, &c, &cid, "Change it so it counts per account").await;
    let waiting = |got: &Value| {
        got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["who"] == "person")
            .unwrap()["queued"]
            .clone()
    };
    assert_eq!(waiting(&chat(&w, &c, &cid).await), "waiting");
    // #418's own work ends, but #419 is still built: #418 stays frozen.
    w.industry.set(Ask::Tickets, state(&[(418, "in_review")]));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    assert_eq!(waiting(&chat(&w, &c, &cid).await), "waiting");
    // Once #419's ends too, nothing of the epic is frozen.
    w.industry.set(
        Ask::Tickets,
        state(&[(418, "in_review"), (419, "in_review")]),
    );
    w.model.says("What you asked: it counts per account.");
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    assert_eq!(waiting(&chat(&w, &c, &cid).await), "answered");
}

#[tokio::test]
async fn the_helper_does_not_offer_to_move_frozen_work() {
    let (w, c) = signed_in().await;
    w.model.push(calls(
        "",
        &[("propose_press", json!({"number": 440, "kind": "top"}))],
    ));
    w.model.says("It stays where it is.");
    let (_, got) = open(&w, &c, 440).await;
    assert_eq!(
        tool_results(&w)[0]["error"],
        "work in progress is never pulled from the production line, so it is not offered a move"
    );
    assert!(
        got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["choices"].is_null())
    );
}

const DOWN: &str = "Obeya cannot reach the factory's records just now. Try again soon.";

/// The press reads the tickets before the frozen hold runs (OB-S1): a
/// factory that cannot answer now answers DOWN, and nothing is written.
#[tokio::test]
async fn a_point_press_answers_down_when_the_tickets_cannot_be_read() {
    let (w, c) = signed_in().await;
    w.industry.set(
        Ask::AddPoint(457),
        json!({"ok": true, "url": "https://tracker.example/acme/issues/457"}),
    );
    w.model.push(calls(
        "That is not in the ticket's text yet.",
        &[(
            "propose_text",
            json!({"number": 457, "point": "Keep it fast."}),
        )],
    ));
    w.model.says("That is not in the ticket's text yet.");
    let (cid, got) = open(&w, &c, 457).await;
    let line = &got["lines"][0];
    assert!(line.get("adds").is_some());
    // The offer came while the factory answered; then it stops.
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    w.industry.fail(Ask::Tickets, Down::Unreachable);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = choose(&w, &c, &cid, &line["seq"], json!({})).await;
    assert_eq!(
        (r.status, &r.body["error"]),
        (502, &json!(DOWN)),
        "{}",
        r.text
    );
    // Asked once, and the hold never ran on the stale cache.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::AddPoint(457)).is_empty());
}

/// The same press on a stale list that no longer holds the ticket: the
/// hold does not pass because the ticket is not there to be checked.
#[tokio::test]
async fn a_point_press_answers_down_when_the_stale_list_lacks_the_ticket() {
    let (w, c) = signed_in().await;
    w.industry.set(
        Ask::AddPoint(457),
        json!({"ok": true, "url": "https://tracker.example/acme/issues/457"}),
    );
    w.model.push(calls(
        "That is not in the ticket's text yet.",
        &[(
            "propose_text",
            json!({"number": 457, "point": "Keep it fast."}),
        )],
    ));
    w.model.says("That is not in the ticket's text yet.");
    let (cid, got) = open(&w, &c, 457).await;
    let line = &got["lines"][0];
    // #457 drops out of the list while the factory still answers.
    let mut t = crate::common::tickets();
    t["tickets"]
        .as_array_mut()
        .unwrap()
        .retain(|x| x["issue"] != 457);
    w.industry.set(Ask::Tickets, t);
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    let r = w
        .call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    // Then it stops answering: the read again is asked and does not
    // answer, and the list kept is a stale one that lacks the ticket.
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    w.industry.fail(Ask::Tickets, Down::Unreachable);
    let r = choose(&w, &c, &cid, &line["seq"], json!({})).await;
    assert_eq!(
        (r.status, &r.body["error"]),
        (502, &json!(DOWN)),
        "{}",
        r.text
    );
    assert!(w.industry.calls(&Ask::AddPoint(457)).is_empty());
}

#[tokio::test]
async fn a_change_press_answers_down_when_the_tickets_cannot_be_read() {
    let (w, c) = signed_in().await;
    w.industry
        .set(Ask::Change(457), json!({"number": 457, "changed": true}));
    let (cid, got) = proposed(&w, &c).await;
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    w.industry.fail(Ask::Tickets, Down::Unreachable);
    let r = choose(&w, &c, &cid, &got["lines"][0]["seq"], json!({})).await;
    assert_eq!(
        (r.status, &r.body["error"]),
        (502, &json!(DOWN)),
        "{}",
        r.text
    );
    assert!(w.industry.calls(&Ask::Change(457)).is_empty());
}

/// A message to a ticket chat is refused while its tickets cannot be
/// read: the turn that may act on the ticket never sees a stale or empty
/// view of it.
#[tokio::test]
async fn a_message_to_a_ticket_chat_answers_down_when_the_tickets_cannot_be_read() {
    let (w, c) = signed_in().await;
    w.model.says("Noted.");
    let (cid, got) = open(&w, &c, 457).await;
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    w.industry.fail(Ask::Tickets, Down::Unreachable);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "Any news?", "files": [], "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, &r.body["error"]),
        (502, &json!(DOWN)),
        "{}",
        r.text
    );
    // The line is not kept: the chat is as it was.
    let after = chat(&w, &c, &cid).await;
    assert_eq!(after["lines"], got["lines"]);
}

/// A Hold press is refused while the tickets cannot be read: the held
/// list does not freeze #440, so only the read again can stop the press
/// (#440). Without the read the press goes: the fake factory takes it.
#[tokio::test]
async fn a_hold_press_answers_down_when_the_tickets_cannot_be_read() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    // The list kept says #440 is not frozen: nothing of it is built.
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 440 {
            row["state"]["kind"] = json!("queued");
            row["state"]["says"] = json!("Assigned to be worked on");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    // A press the factory would take: only the hold can stop it.
    w.industry.set(
        Ask::Press(440),
        crate::common::view(440, "running", "Being worked on", json!([])),
    );
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    w.industry.fail(Ask::Tickets, Down::Unreachable);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "hold", "reason": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, &r.body["error"]),
        (502, &json!(DOWN)),
        "{}",
        r.text
    );
    // Asked once, and nothing was sent.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::Press(440)).is_empty());
}

/// A Release press on a stale list that lacks the ticket is refused too:
/// the hold does not pass because the ticket is not there to be checked
/// (#440).
#[tokio::test]
async fn a_release_press_answers_down_when_the_stale_list_lacks_the_ticket() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let mut t = crate::common::tickets();
    t["tickets"]
        .as_array_mut()
        .unwrap()
        .retain(|x| x["issue"] != 440);
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(
        Ask::Press(440),
        crate::common::view(440, "running", "Being worked on", json!([])),
    );
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    w.industry.fail(Ask::Tickets, Down::Unreachable);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "release"})),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, &r.body["error"]),
        (502, &json!(DOWN)),
        "{}",
        r.text
    );
    // Asked once, and nothing was sent.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::Press(440)).is_empty());
}

/// The held list does not freeze #440 and the read again says it is
/// built: the Hold press is refused and nothing is sent. The hold runs
/// on the read, not on the list kept (#440, the case the issue gave).
#[tokio::test]
async fn a_hold_press_is_refused_when_the_read_again_freezes_the_ticket() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 440 {
            row["state"]["kind"] = json!("queued");
            row["state"]["says"] = json!("Assigned to be worked on");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(
        Ask::Press(440),
        crate::common::view(440, "running", "Being worked on", json!([])),
    );
    // The truth now freezes #440.
    w.industry.set(Ask::Tickets, crate::common::tickets());
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "hold", "reason": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        r.body["error"],
        json!(
            "#440 is frozen while it is being built. Work in progress is never pulled from the production line."
        ),
    );
    // Asked once, and nothing was sent.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::Press(440)).is_empty());
}

/// The read again answers and its list lacks #440: the hold cannot tell
/// whether it is frozen, so it fails closed and nothing is sent (#440).
#[tokio::test]
async fn a_hold_press_is_refused_when_the_read_again_lacks_the_ticket() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let mut t = crate::common::tickets();
    t["tickets"]
        .as_array_mut()
        .unwrap()
        .retain(|x| x["issue"] != 440);
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(
        Ask::Press(440),
        crate::common::view(440, "running", "Being worked on", json!([])),
    );
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "hold", "reason": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        r.body["error"],
        json!(
            "#440 is not in the factory's list of open tickets, so Obeya cannot tell whether it is frozen."
        ),
    );
    // Asked once, and nothing was sent.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::Press(440)).is_empty());
}

/// A Release press fails closed the same way: a ticket the read again
/// lacks has no knowable frozen state (#440).
#[tokio::test]
async fn a_release_press_is_refused_when_the_read_again_lacks_the_ticket() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let mut t = crate::common::tickets();
    t["tickets"]
        .as_array_mut()
        .unwrap()
        .retain(|x| x["issue"] != 440);
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(
        Ask::Press(440),
        crate::common::view(440, "running", "Being worked on", json!([])),
    );
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "release"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        r.body["error"],
        json!(
            "#440 is not in the factory's list of open tickets, so Obeya cannot tell whether it is frozen."
        ),
    );
    // Asked once, and nothing was sent.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::Press(440)).is_empty());
}

/// The read again answers and its list holds #440 as one the factory
/// could not read: its state shown is last known, not current, so the
/// hold fails closed (#440).
#[tokio::test]
async fn a_hold_press_is_refused_when_the_read_again_cannot_read_the_ticket() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    // The list kept says #440 is not frozen.
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 440 {
            row["state"]["kind"] = json!("queued");
            row["state"]["says"] = json!("Assigned to be worked on");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(
        Ask::Press(440),
        crate::common::view(440, "running", "Being worked on", json!([])),
    );
    // The read again holds #440, but could not read it.
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 440 {
            row["unread"] = json!(true);
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "hold", "reason": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        r.body["error"],
        json!(
            "#440's state could not be read just now, so Obeya cannot tell whether it is frozen."
        ),
    );
    // Asked once, and nothing was sent.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::Press(440)).is_empty());
}

/// A point press fails closed too: the read again lacks #457, so its
/// frozen state cannot be told and the point is not added (#440).
#[tokio::test]
async fn a_point_press_is_refused_when_the_read_again_lacks_the_ticket() {
    let (w, c) = signed_in().await;
    w.industry.set(
        Ask::AddPoint(457),
        json!({"ok": true, "url": "https://tracker.example/acme/issues/457"}),
    );
    w.model.push(calls(
        "That is not in the ticket's text yet.",
        &[(
            "propose_text",
            json!({"number": 457, "point": "Keep it fast."}),
        )],
    ));
    w.model.says("That is not in the ticket's text yet.");
    let (cid, got) = open(&w, &c, 457).await;
    let line = &got["lines"][0];
    // #457 drops out of the list while the factory still answers.
    let mut t = crate::common::tickets();
    t["tickets"]
        .as_array_mut()
        .unwrap()
        .retain(|x| x["issue"] != 457);
    w.industry.set(Ask::Tickets, t);
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = choose(&w, &c, &cid, &line["seq"], json!({})).await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        r.body["error"],
        json!(
            "#457 is not in the factory's list of open tickets, so Obeya cannot tell whether it is frozen."
        ),
    );
    // Asked once, and the point was not added.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::AddPoint(457)).is_empty());
}

/// A change press fails closed the same way: the read again lacks #457,
/// so its frozen state cannot be told and the text is not changed
/// (#440).
#[tokio::test]
async fn a_change_press_is_refused_when_the_read_again_lacks_the_ticket() {
    let (w, c) = signed_in().await;
    w.industry
        .set(Ask::Change(457), json!({"number": 457, "changed": true}));
    let (cid, got) = proposed(&w, &c).await;
    let mut t = crate::common::tickets();
    t["tickets"]
        .as_array_mut()
        .unwrap()
        .retain(|x| x["issue"] != 457);
    w.industry.set(Ask::Tickets, t);
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = choose(&w, &c, &cid, &got["lines"][0]["seq"], json!({})).await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        r.body["error"],
        json!(
            "#457 is not in the factory's list of open tickets, so Obeya cannot tell whether it is frozen."
        ),
    );
    // Asked once, and the text was not changed.
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert!(w.industry.calls(&Ask::Change(457)).is_empty());
}

/// The frozen check's window is `TICKETS_FRESH_MS`: a list kept for less
/// than it is used as it is, and a list older is read again before the
/// hold runs. The list is un-frozen behind the read in both phases, so
/// the refused press can only come from the list kept.
#[tokio::test]
async fn the_frozen_check_uses_the_list_inside_the_window_and_reads_past_it() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(
        Ask::Press(440),
        crate::common::view(440, "running", "Being worked on", json!([])),
    );
    // The truth un-freezes #440: only a list kept can still freeze it.
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 440 {
            row["state"]["kind"] = json!("queued");
            row["state"]["says"] = json!("Assigned to be worked on");
        }
    }
    w.industry.set(Ask::Tickets, t);
    // Inside the window the kept list answers, and the read is not asked.
    w.clock
        .fetch_add(decide::limits::TICKETS_FRESH_MS / 3, Ordering::SeqCst);
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "hold", "reason": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before);
    assert!(w.industry.calls(&Ask::Press(440)).is_empty());
    // Older than the window, the list is read again before the hold: the
    // fresh list does not freeze #440, so the press is not refused.
    w.clock.fetch_add(
        decide::limits::TICKETS_FRESH_MS * 2 / 3 + 1,
        Ordering::SeqCst,
    );
    let before = w.industry.calls(&Ask::Tickets).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "hold", "reason": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1);
    assert_eq!(w.industry.calls(&Ask::Press(440)).len(), 1);
}
