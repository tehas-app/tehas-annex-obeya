//! A choice in a chat whose press or move is refused: the person reads why,
//! and the chat keeps that, as its line shows it chosen.

use hyper::Method;
use obeya_core::decide::presses::SENT_ALREADY;
use obeya_core::outcomes::{Down, Fail, Refusal, Why};
use serde_json::{Value, json};

use crate::common::{Ask, Got, World, calls, view};

const F: &str = "/api/f/acme";

async fn chat(w: &World, c: &str, cid: &str) -> Value {
    let path = format!("{F}/chats/{cid}");
    w.call(Method::GET, &path, None, Some(c)).await.body
}

/// A chat whose last line offers `label`, and the answer to choosing it.
async fn chosen(w: &World, c: &str, tool: (&str, Value), label: &str) -> (Got, String) {
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(c))
        .await;
    w.model.push(calls("", &[tool]));
    w.model.says("That would help.");
    let new = format!("{F}/chats");
    let r = w.call(Method::POST, &new, Some(json!({})), Some(c)).await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let say = json!({"text": "What now", "files": [], "version": r.body["chat"]["version"]});
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(say),
        Some(c),
    )
    .await;
    w.app.settled().await;
    let got = chat(w, c, &cid).await;
    let last = got["lines"].as_array().unwrap().last().unwrap().clone();
    let items = last["choices"]["items"].as_array().unwrap();
    let item = items.iter().find(|i| i["label"] == label).unwrap();
    let body = json!({
        "seq": last["seq"], "choice": item["id"], "version": got["chat"]["version"],
    });
    let path = format!("{F}/chats/{cid}/choose");
    let r = w.call(Method::POST, &path, Some(body), Some(c)).await;
    (r, cid)
}

/// The notes in the chat.
async fn notes(w: &World, c: &str, cid: &str) -> Vec<String> {
    let got = chat(w, c, cid).await;
    let lines = got["lines"].as_array().unwrap().iter();
    lines
        .filter(|l| l["who"] == "note")
        .map(|l| l["text"].as_str().unwrap().to_owned())
        .collect()
}

fn a_move() -> (&'static str, Value) {
    ("propose_move", json!({"number": 457, "to": "next"}))
}

const MOVE: &str = "Move it to the next release";

#[tokio::test]
async fn a_refused_move_says_why_here_and_in_the_chat() {
    for why in [Why::Forbidden, Why::Invalid, Why::Conflict, Why::Missing] {
        for said in [Some("The next release is being made."), None] {
            let w = World::new();
            let c = w.sign_in("alice").await;
            w.industry.fail(Ask::Move, Refusal::new(why, said));
            let (r, cid) = chosen(&w, &c, a_move(), MOVE).await;
            let told = said.unwrap_or("That move is not allowed now.");
            assert_eq!(r.status, 409, "{}", r.text);
            assert_eq!(r.body["error"], told);
            let kept = format!("That press was refused. {told}");
            assert_eq!(notes(&w, &c, &cid).await, [kept]);
        }
    }
}

/// What came of a move that nobody answered is not known, so nothing is
/// written of it.
#[tokio::test]
async fn a_move_with_no_answer_is_not_said_to_be_refused() {
    for fail in [
        Fail::from(Refusal::new(Why::Failed, None)),
        Fail::Down(Down::Unheard),
    ] {
        let w = World::new();
        let c = w.sign_in("alice").await;
        w.industry.fail(Ask::Move, fail);
        let (r, cid) = chosen(&w, &c, a_move(), MOVE).await;
        assert_eq!(r.status, 502, "{}", r.text);
        assert_eq!(notes(&w, &c, &cid).await, Vec::<String>::new());
    }
}

/// The answer to pressing "Try again" in a chat when industry answers `f`,
/// and the notes the chat has then.
async fn try_again(f: impl Into<Fail>) -> (Got, Vec<String>) {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let retry = json!([{"kind": "retry", "enabled": true, "why": null}]);
    let stopped = view(431, "needs_person", "Stopped, needs a person", retry);
    w.industry.set(Ask::Ticket(431), stopped);
    w.industry.fail(Ask::Press(431), f);
    let press = ("propose_press", json!({"number": 431, "kind": "retry"}));
    let (r, cid) = chosen(&w, &c, press, "Try again").await;
    let kept = notes(&w, &c, &cid).await;
    (r, kept)
}

/// The chat says that the press was refused, and never that nothing was
/// done: the same press may be sent already.
#[tokio::test]
async fn a_refused_press_is_kept_in_the_chat_with_its_reason() {
    for (why, status, said) in [
        (Why::Forbidden, 409, "That press is not yours to make."),
        (Why::Conflict, 409, SENT_ALREADY),
    ] {
        let (r, kept) = try_again(Refusal::new(why, Some(said))).await;
        assert_eq!(r.status, status, "{}", r.text);
        assert_eq!(r.body["error"], said);
        assert_eq!(kept, [format!("That press was refused. {said}")]);
    }
    let (r, kept) = try_again(Refusal::new(Why::Missing, None)).await;
    assert_eq!(r.status, 404, "{}", r.text);
    let said = r.body["error"].as_str().unwrap();
    assert_eq!(kept, [format!("That press was refused. {said}")]);
}

#[tokio::test]
async fn a_long_reason_is_kept_in_short_and_on_one_line() {
    let long = format!("one\u{7}two {}", "x".repeat(5000));
    let (r, kept) = try_again(Refusal::new(Why::Conflict, Some(&long))).await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        kept,
        [format!(
            "That press was refused. one two {}",
            "x".repeat(292)
        )]
    );
}

#[tokio::test]
async fn a_press_with_no_answer_is_not_said_to_be_refused() {
    for fail in [
        Fail::from(Refusal::new(Why::Failed, None)),
        Fail::Down(Down::Unheard),
    ] {
        let (r, kept) = try_again(fail).await;
        assert_eq!(r.status, 502, "{}", r.text);
        assert_eq!(kept, Vec::<String>::new());
    }
}
