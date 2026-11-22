//! A blueprint's question and the presses that wait for the factory (D16):
//! an answer ticks its box, Reply to the planner sends the person's own
//! words, a press waits as pending until the factory acts, and the helper
//! keeps to all of it.

use hyper::Method;
use obeya::{answers, decide};
use serde_json::{Value, json};

use crate::common::{World, calls};

const F: &str = "/api/f/acme";
const VIEW: &str = "/obeya/f/acme/ticket/457";
const ACT: &str = "/obeya/f/acme/ticket/457/act";

/// Industry's answer to the ticked-box answer press, inlined from
/// tehas-industry d1a3dca0 (`crates/workshop/tests/samples/obeya/`). Since
/// 7c1eadec industry answers that press with a 409 (`act.answer.json`), and
/// its 2.0 answer press has samples of its own (`act.answer.recorded.json`
/// and the four beside it). Obeya keeps the old press until the
/// answer-press pull request, so this answer stays as that press had it,
/// Prototype stage and all.
const ACT_ANSWER: &str = r#"{"status":200,"body":{"factory":"acme-web","issue":434,"title":"Issue 434","url":"https://github.com/acme/acme-web/issues/434","you":"janit","managed":true,"state":{"says":"Waiting on an answer","tone":"ask","kind":"question"},"lock":null,"waits":null,"question":{"choices":[],"why":null},"actions":[{"kind":"start","text":"Start","enabled":false,"why":"A question waits for an answer first."},{"kind":"hold","text":"Hold","enabled":true,"why":null},{"kind":"top","text":"To the top","enabled":true,"why":null},{"kind":"retry","text":"Retry","enabled":false,"why":"Only a stopped ticket can be tried again."},{"kind":"plan","text":"Ask for a blueprint","enabled":false,"why":"A question waits for an answer first."},{"kind":"reply","text":"Reply to the planner","enabled":true,"why":null},{"kind":"close","text":"Close","enabled":true,"why":null,"reasons":["completed","not_planned","duplicate"]}],"chat":[{"id":1,"at":0,"kind":"press","who":"janit","text":"janit answered: End this planning session","logged":"https://github.com/acme/acme-web/issues/434#issuecomment-9"}],"assistant":{"on":false,"thinking":false},"logbook":[{"id":"opened","at":1793781600,"who":"janit","kind":"opened","text":"Shaped with the ticket wizard.\n\nWhat issue 434 asks for.","url":"https://github.com/acme/acme-web/issues/434","more":0,"html":"<p>Shaped with the ticket wizard.</p><p>What issue 434 asks for.</p>"},{"id":"7","at":1793782800,"who":"acme-bot","kind":"question","text":"How should the ball be drawn?\n\n- [x] Update this issue\n- [ ] End this planning session\n\nTick one box, or reply in a comment. Only an answer from an account that may authorise work counts.","url":"https://github.com/acme/acme-web/issues/434#issuecomment-7","more":0,"html":"<p>How should the ball be drawn?</p><ul><li>[x] Update this issue</li><li>[ ] End this planning session</li></ul><p>Tick one box, or reply in a comment. Only an answer from an account that may authorise work counts.</p>"},{"id":"9","at":1793782800,"who":"acme-bot","kind":"question","text":"How should the ball be drawn?\n\n- [ ] Update this issue\n- [x] End this planning session\n\nTick one box, or reply in a comment. Only an answer from an account that may authorise work counts.","url":"https://github.com/acme/acme-web/issues/434#issuecomment-9","more":0,"html":"<p>How should the ball be drawn?</p><ul><li>[ ] Update this issue</li><li>[x] End this planning session</li></ul><p>Tick one box, or reply in a comment. Only an answer from an account that may authorise work counts.</p>"}],"pending":{"kind":"answer","choice":"End this planning session","by":"janit","at":0,"stale":false},"progress":{"stages":[{"key":"proto","name":"Prototype","mark":"skip","fact":{"text":"none"}},{"key":"line","name":"In line","mark":"done","fact":{"text":""}},{"key":"plan","name":"Blueprint","mark":"done","fact":{"text":"skipped"}},{"key":"prod","name":"Production","mark":"wait","fact":{"text":"waits on a person"}},{"key":"review","name":"Review","mark":"todo","fact":{"text":""}},{"key":"ship","name":"Shipped","mark":"todo","fact":{"text":""}}],"detail":{"at":3,"tone":"review","ask":true,"rows":[[{"kind":"what","text":"Waiting on an answer."},{"kind":"text","text":"The factory asks a question, in the chat below."}]],"ticks":null}},"walk":{"may_withdraw":true,"may_change":true},"text":"What issue 434 asks for.","millwright":{"ask":null,"acts":[]},"preview":null}}"#;
/// Industry's answer to Reply to the planner: `act.reply.json` at
/// tehas-industry 7c1eadec, as one line.
const ACT_REPLY: &str = r#"{"status":200,"body":{"factory":"acme-web","issue":434,"title":"Issue 434","url":"https://github.com/acme/acme-web/issues/434","you":"janit","managed":true,"state":{"says":"Waiting on an answer","tone":"ask","kind":"question"},"lock":null,"waits":null,"question":{"choices":["Update this issue","End this planning session"],"why":"This factory reads no ticked box. Answer with the choice's word, as {issue, choice, by}."},"actions":[{"kind":"start","text":"Start","enabled":false,"why":"A question waits for an answer first."},{"kind":"hold","text":"Hold","enabled":true,"why":null},{"kind":"top","text":"To the top","enabled":true,"why":null},{"kind":"retry","text":"Retry","enabled":false,"why":"Only a stopped ticket can be tried again."},{"kind":"plan","text":"Blueprint","enabled":false,"why":"A question waits for an answer first."},{"kind":"reply","text":"Reply to the planner","enabled":true,"why":null},{"kind":"close","text":"Close","enabled":true,"why":null,"reasons":["completed","not_planned","duplicate"]}],"chat":[{"id":1,"at":0,"kind":"press","who":"janit","text":"janit replied to the planner","logged":"https://github.com/acme/acme-web/issues/434#issuecomment-1"}],"assistant":{"on":false,"thinking":false},"logbook":[{"id":"opened","at":1793781600,"who":"janit","kind":"opened","text":"Shaped with the ticket wizard.\n\nWhat issue 434 asks for.","url":"https://github.com/acme/acme-web/issues/434","more":0,"html":"<p>Shaped with the ticket wizard.</p><p>What issue 434 asks for.</p>"},{"id":"7","at":1793782800,"who":"acme-bot","kind":"question","text":"How should the ball be drawn?\n\n- [x] Update this issue\n- [ ] End this planning session\n\nTick one box, or reply in a comment. Only an answer from an account that may authorise work counts.","url":"https://github.com/acme/acme-web/issues/434#issuecomment-7","more":0,"html":"<p>How should the ball be drawn?</p><ul><li>[x] Update this issue</li><li>[ ] End this planning session</li></ul><p>Tick one box, or reply in a comment. Only an answer from an account that may authorise work counts.</p>"},{"id":"9","at":1793782800,"who":"acme-bot","kind":"question","text":"How should the ball be drawn?\n\n- [ ] Update this issue\n- [ ] End this planning session\n\nTick one box, or reply in a comment. Only an answer from an account that may authorise work counts.","url":"https://github.com/acme/acme-web/issues/434#issuecomment-9","more":0,"html":"<p>How should the ball be drawn?</p><ul><li>[ ] Update this issue</li><li>[ ] End this planning session</li></ul><p>Tick one box, or reply in a comment. Only an answer from an account that may authorise work counts.</p>"}],"pending":{"kind":"reply","choice":null,"by":"janit","at":0,"stale":false},"progress":{"stages":[{"key":"idea","name":"Idea","mark":"done","fact":{"text":""}},{"key":"line","name":"In line","mark":"done","fact":{"text":""}},{"key":"plan","name":"Blueprint","mark":"done","fact":{"text":"skipped"}},{"key":"prod","name":"Production","mark":"wait","fact":{"text":"waits on a person"}},{"key":"review","name":"Review","mark":"todo","fact":{"text":""}},{"key":"ship","name":"Shipped","mark":"todo","fact":{"text":""}}],"detail":{"at":3,"tone":"review","ask":true,"rows":[[{"kind":"what","text":"Waiting on an answer."},{"kind":"text","text":"The factory asks a question, in the chat below."}]],"ticks":null}},"walk":{"may_withdraw":true,"may_change":true},"text":"What issue 434 asks for.","millwright":{"ask":null,"acts":[]},"preview":null,"said":"Your reply is sent to the planner. It reads it on its next turn."}}"#;
const ACT_PENDING_REFUSED: &str = r#"{"status":409,"body":{"error":"That is sent already. The factory acts on it at its next look."}}"#;

fn sample(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}

/// #457's view with its blueprint's question waiting: tehas's two boxes,
/// Reply to the planner, and the drafted blueprint in the factory's newest
/// comment.
fn asking(pending: Value) -> Value {
    let mut v = crate::common::view(
        457,
        "question",
        "Waiting on an answer",
        json!([{"kind": "reply", "text": "Reply to the planner", "enabled": true, "why": null}]),
    );
    v["question"] = json!({"choices": [decide::UPDATE_ISSUE, decide::END_SESSION], "why": null});
    v["logbook"] = json!([{"who": "tehas", "kind": "question", "text": format!(
        "Blueprint, turn 1.\n\n1. Count per account.\n\n- [ ] {}\n- [ ] {}", decide::UPDATE_ISSUE, decide::END_SESSION)}]);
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
    w.industry
        .set(Method::GET, "/obeya/f/acme/tickets", 200, listed(kind));
    let c = w.sign_in("alice").await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(Method::GET, VIEW, 200, view.clone());
    w.industry.set(Method::POST, ACT, 200, view);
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
            Some(json!({"text": text, "version": v})),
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
    asked
        .iter()
        .rev()
        .find(|m| m.iter().any(|x| x["role"] == "tool"))
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str(m["content"].as_str().unwrap()).unwrap())
        .collect()
}

/// The system words of the last turn.
fn system_of_last(w: &World) -> String {
    let asked = w.model.asked.lock().unwrap().clone();
    asked.last().unwrap()[0]["content"]
        .as_str()
        .unwrap()
        .to_owned()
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
    let p = v.pending.expect("the answer waits");
    assert_eq!(
        (p.kind.as_str(), p.choice.as_deref(), p.stale),
        ("answer", Some(decide::END_SESSION), false)
    );
    // The tick took the question's boxes: none is offered again.
    assert!(v.question.unwrap().choices.is_empty());
    assert!(decide::waits_already(
        Some(&p),
        "answer",
        Some(decide::END_SESSION)
    ));
    assert!(!decide::waits_already(
        Some(&p),
        "answer",
        Some(decide::UPDATE_ISSUE)
    ));
    let r = sample(ACT_REPLY);
    let v: answers::View = answers::read(&r["body"]).expect("a reply's view");
    let p = v.pending.expect("the reply waits");
    assert_eq!((p.kind.as_str(), p.choice), ("reply", None));
    assert!(v.actions.iter().any(|a| a.kind == "reply" && a.enabled));
    assert_eq!(r["body"]["actions"][5]["text"], decide::REPLY);
    let x = sample(ACT_PENDING_REFUSED);
    assert_eq!(x["status"], 409);
    assert_eq!(x["body"]["error"], decide::SENT_ALREADY);
    // An industry before pending presses, and a pending that does not
    // read, are none: the view still reads.
    let mut old = a["body"].clone();
    old.as_object_mut().unwrap().remove("pending");
    assert!(
        answers::read::<answers::View>(&old)
            .unwrap()
            .pending
            .is_none()
    );
    old["pending"] = json!({"kind": 3});
    assert!(
        answers::read::<answers::View>(&old)
            .unwrap()
            .pending
            .is_none()
    );
}

#[test]
fn the_rules_of_a_press_that_waits_and_of_a_reply() {
    let p = |kind: &str, choice: Option<&str>, stale: bool| answers::Pending {
        kind: kind.to_owned(),
        choice: choice.map(str::to_owned),
        by: "alice".to_owned(),
        at: 0,
        stale,
    };
    let end = p("answer", Some(decide::END_SESSION), false);
    assert!(decide::waits_already(
        Some(&end),
        "answer",
        Some(decide::END_SESSION)
    ));
    assert!(!decide::waits_already(
        Some(&end),
        "answer",
        Some(decide::UPDATE_ISSUE)
    ));
    assert!(!decide::waits_already(Some(&end), "reply", None));
    assert!(!decide::waits_already(
        None,
        "answer",
        Some(decide::END_SESSION)
    ));
    // A stale press may be made again; a second reply is the same press.
    let stale = p("answer", Some(decide::END_SESSION), true);
    assert!(!decide::waits_already(
        Some(&stale),
        "answer",
        Some(decide::END_SESSION)
    ));
    assert!(decide::waits_already(
        Some(&p("reply", None, false)),
        "reply",
        None
    ));
    assert_eq!(
        decide::pending_said("answer", Some(decide::END_SESSION)),
        "The answer \u{201c}End this planning session\u{201d} is sent. The factory acts on it at its next look."
    );
    assert_eq!(
        decide::pending_said("reply", None),
        "Your reply to the planner is sent. The factory acts on it at its next look."
    );
    assert_eq!(
        decide::stale_said("reply", None),
        "The factory has not acted on your reply to the planner yet. It can be sent again."
    );
    assert_eq!(
        decide::reply_of("  Per account.  ").as_deref(),
        Some("Per account.")
    );
    assert_eq!(decide::reply_of(" \n "), None);
    assert!(decide::reply_of(&"a".repeat(4000)).is_some());
    assert_eq!(decide::reply_of(&"a".repeat(4001)), None);
    assert!(decide::own_words(
        "A look  and\nconfirm by eye, please.",
        &["Hm. A look and confirm by eye, please."]
    ));
    assert!(decide::own_words(
        "Hm. A look and confirm by eye, please.",
        &["Hm.  A look and\nconfirm by eye, please."]
    ));
    // A part of a sentence is not their words: it may say the opposite.
    assert!(!decide::own_words(
        "drop the cache layer",
        &["Do not drop the cache layer"]
    ));
    assert!(!decide::own_words(
        "A look and confirm by eye",
        &["Hm. A look and confirm by eye, please."]
    ));
    assert!(!decide::own_words(
        "A look and confirm",
        &["Count it by eye"]
    ));
    assert!(!decide::own_words(" ", &["anything"]));
    assert_eq!(
        decide::press_label("reply", Some("By eye")),
        "Reply to the planner: By eye"
    );
    assert_eq!(decide::press_label("reply", None), "Reply to the planner");
    assert_eq!(decide::press_words("reply"), "reply to the planner");
    assert!(decide::PRESS_KINDS.contains(&"reply"));
}

#[test]
fn a_session_is_open_while_the_blueprint_is_drawn_or_its_question_waits() {
    assert!(decide::blueprint_open("planning"));
    assert!(decide::blueprint_open("question"));
    for k in [
        "queued",
        "not_ready",
        "running",
        "in_review",
        "needs_person",
        "done",
    ] {
        assert!(!decide::blueprint_open(k), "{k}");
    }
    assert_eq!(
        decide::session_text(443),
        "#443's blueprint session is open, and the planner does not read the ticket's text again until it ends, so a change to the text reaches only a later refine or build. Reply to the planner sends it your words instead."
    );
}

#[test]
fn the_turn_the_persons_own_press_started_is_theirs() {
    let now = 1_793_781_600_000_i64;
    let s = Some(now / 1000 + 60);
    assert!(decide::own_turn(
        "planning",
        Some(("reply", None, now)),
        s,
        &[]
    ));
    assert!(decide::own_turn(
        "planning",
        Some(("answer", Some(decide::UPDATE_ISSUE), now)),
        s,
        &[]
    ));
    // When the turn began is not known, it is not said to be theirs.
    assert!(!decide::own_turn(
        "planning",
        Some(("reply", None, now)),
        None,
        &[]
    ));
    // The end of the session runs no turn, and a turn is only while planning.
    assert!(!decide::own_turn(
        "planning",
        Some(("answer", Some(decide::END_SESSION), now)),
        s,
        &[]
    ));
    assert!(!decide::own_turn(
        "question",
        Some(("reply", None, now)),
        s,
        &[]
    ));
    assert!(!decide::own_turn(
        "planning",
        Some(("retry", None, now)),
        s,
        &[]
    ));
    assert!(!decide::own_turn("planning", None, s, &[]));
    // A turn that began before the press, or long after it, is not its.
    assert!(!decide::own_turn(
        "planning",
        Some(("reply", None, now)),
        Some(now / 1000 - 300),
        &[]
    ));
    assert!(!decide::own_turn(
        "planning",
        Some(("reply", None, now)),
        Some(now / 1000 + 3600),
        &[]
    ));
    // Someone else pressed after the person and before the turn: it is
    // theirs to start, not the person's. A press before the person's, or
    // after the turn began, does not count.
    assert!(!decide::own_turn(
        "planning",
        Some(("reply", None, now)),
        s,
        &[now / 1000 + 30]
    ));
    assert!(decide::own_turn(
        "planning",
        Some(("reply", None, now)),
        s,
        &[now / 1000 - 600, now / 1000 + 600]
    ));
    let view = serde_json::json!({"chat": [
        {"kind": "press", "who": "bea", "at": 5},
        {"kind": "press", "who": "alice", "at": 6},
        {"kind": "say", "who": "carol", "at": 7}
    ]});
    assert_eq!(decide::others_pressed(&view, "alice"), [5]);
    assert!(decide::others_pressed(&serde_json::json!({}), "alice").is_empty());
}

#[test]
fn frozen_is_read_from_the_view_before_an_older_list() {
    // The person took the label off: the view says the question waits,
    // while a list read before still says planning.
    assert!(!decide::frozen_now("question", Some((true, "planning"))));
    assert!(decide::frozen_now("planning", Some((false, "question"))));
    // Frozen through its epic: the list says so, and the view cannot.
    assert!(decide::frozen_now("queued", Some((true, "queued"))));
    assert!(!decide::frozen_now("queued", None));
    assert_eq!(
        decide::own_names("Press Ask for a plan, or ask for a plan later."),
        "Press Ask for a blueprint, or ask for a blueprint later."
    );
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
    assert!(w.industry.calls(ACT).is_empty());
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
    let act = w.industry.calls(ACT);
    assert_eq!(act[0].body, Some(json!({"kind": "reply", "text": mine})));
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
    let end = json!({"kind": "answer", "choice": decide::END_SESSION, "by": "alice", "at": 0, "stale": false});
    let (w, c) = world("question", asking(end.clone())).await;
    w.model.push(calls(
        "",
        &[
            (
                "propose_press",
                json!({"number": 457, "kind": "answer", "choice": decide::END_SESSION}),
            ),
            (
                "propose_press",
                json!({"number": 457, "kind": "answer", "choice": decide::UPDATE_ISSUE}),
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
            .starts_with(decide::SENT_ALREADY),
        "{}",
        r[0]
    );
    assert_eq!(
        r[0]["say"],
        decide::pending_said("answer", Some(decide::END_SESSION))
    );
    assert_eq!(r[1]["proposed"], true);
    assert_eq!(
        labels(&last_helper(&got)),
        [decide::UPDATE_ISSUE, "Not now"]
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
            json!({"number": 457, "kind": "answer", "choice": decide::END_SESSION}),
        )],
    ));
    w.model.says("");
    say(&w, &c, "End the planning session").await;
    assert_eq!(results(&w)[0]["proposed"], true);
    assert!(system_of_last(&w).contains(&decide::stale_said("answer", Some(decide::END_SESSION))));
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
        assert_eq!(x["error"], decide::session_text(457), "{x}");
    }
    assert!(
        labels(&last_helper(&got))
            .iter()
            .all(|l| l != decide::ADD_TO_TICKET && l != decide::CHANGE_TICKET)
    );
    assert!(w.industry.calls("/obeya/f/acme/ticket/457/text").is_empty());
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
    assert_eq!(labels(&line)[0], decide::ADD_TO_TICKET);
    // Then the blueprint's question opened the session.
    w.industry.set(
        Method::GET,
        "/obeya/f/acme/tickets",
        200,
        listed("question"),
    );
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
        w.industry.calls("/obeya/f/acme/ticket/457/text").is_empty(),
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
    w.industry.set(Method::POST, ACT, 200, answered);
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
    assert!(w.industry.calls(ACT).is_empty());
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
        w.industry.calls(ACT)[0].body,
        Some(json!({"kind": "reply", "text": "By eye."}))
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
    w.industry.set(
        Method::POST,
        ACT,
        409,
        json!({"error": decide::SENT_ALREADY}),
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
    assert_eq!(r.body["error"], decide::SENT_ALREADY);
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
    w.industry.set(Method::GET, VIEW, 200, v);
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
        Some(json!({"text": "Why is it running?", "version": ver})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let system = system_of_last(&w);
    assert!(
        system.contains("\"started_by\":\"the person's own press\""),
        "{system}"
    );
    assert!(system.contains(decide::OWN_TURN));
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
