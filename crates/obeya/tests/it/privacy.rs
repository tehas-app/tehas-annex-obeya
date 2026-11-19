//! Chats are one-to-one (AGENTS rule 3): another person's chat is never
//! found, read, searched or hinted at, and what is removed is gone.

use hyper::Method;
use serde_json::json;

use crate::common::{KEY, World, calls};

const F: &str = "/api/f/acme";

async fn alices_chat(w: &World, c: &str, text: &str) -> String {
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(c),
        )
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.model.says("It is on track for 0.9.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": text, "version": v})),
        Some(c),
    )
    .await;
    w.app.settled().await;
    cid
}

#[tokio::test]
async fn another_persons_chat_is_not_here_on_every_route() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = alices_chat(&w, &alice, "Is dark mode ready").await;
    let bob = w.sign_in("bob").await;
    let routes = [
        (Method::GET, format!("{F}/chats/{cid}")),
        (Method::DELETE, format!("{F}/chats/{cid}")),
        (Method::POST, format!("{F}/chats/{cid}/say")),
        (Method::POST, format!("{F}/chats/{cid}/choose")),
        (Method::POST, format!("{F}/chats/{cid}/press")),
        (Method::PATCH, format!("{F}/chats/{cid}/draft")),
        (Method::POST, format!("{F}/chats/{cid}/draft/file")),
        (Method::POST, format!("{F}/chats/{cid}/draft/keep")),
        (Method::POST, format!("{F}/chats/{cid}/pin")),
        (Method::POST, format!("{F}/chats/{cid}/read")),
        (Method::POST, format!("{F}/chats/{cid}/files")),
    ];
    for (m, path) in routes {
        let r = w.call(m.clone(), &path, Some(json!({"version": 1, "seq": 1, "choice": "c1", "text": "x", "on": true, "name": "a.txt", "data": ""})), Some(&bob)).await;
        assert_eq!(r.status, 404, "{m} {path}: {}", r.text);
    }
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&bob))
        .await;
    assert!(state.body["chats"].as_array().unwrap().is_empty());
    let found = w
        .call(Method::GET, &format!("{F}/search?q=dark"), None, Some(&bob))
        .await;
    assert!(found.body["messages"].as_array().unwrap().is_empty());
    // Alice's chat is still there for her.
    assert_eq!(
        w.call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&alice))
            .await
            .status,
        200
    );
}

#[tokio::test]
async fn a_mention_of_another_persons_chat_says_nothing_of_it() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = alices_chat(&w, &alice, "Secret plans for the dashboard").await;
    let bob = w.sign_in("bob").await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&bob),
        )
        .await;
    let mine = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.call(
        Method::POST,
        &format!("{F}/chats/{mine}/say"),
        Some(json!({"text": format!("What is in #{cid}?"), "version": v})),
        Some(&bob),
    )
    .await;
    w.app.settled().await;
    let got = w
        .call(Method::GET, &format!("{F}/chats/{mine}"), None, Some(&bob))
        .await;
    let said = got.body["lines"][1]["text"].as_str().unwrap().to_owned();
    assert_eq!(
        said,
        "Chats are one-to-one, so that chat is not shared here."
    );
    assert!(!said.contains(&cid), "the id is not repeated back");
    // The same words as for an id nobody has.
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&bob),
        )
        .await;
    let other = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.call(
        Method::POST,
        &format!("{F}/chats/{other}/say"),
        Some(json!({"text": "What is in #zzzzzzzzz?", "version": v})),
        Some(&bob),
    )
    .await;
    w.app.settled().await;
    let got = w
        .call(Method::GET, &format!("{F}/chats/{other}"), None, Some(&bob))
        .await;
    assert_eq!(got.body["lines"][1]["text"].as_str().unwrap(), said);
    // No model was asked for either, so nothing of it went anywhere.
    assert!(w.model.asked.lock().unwrap().iter().all(|m| {
        !m.iter()
            .any(|x| x.to_string().contains("Secret plans") && x.to_string().contains("bob"))
    }));
}

#[tokio::test]
async fn a_removed_chat_is_gone_from_search_and_turns() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = alices_chat(&w, &alice, "Is dark mode on track").await;
    let found = w
        .call(
            Method::GET,
            &format!("{F}/search?q=track"),
            None,
            Some(&alice),
        )
        .await;
    assert_eq!(found.body["messages"].as_array().unwrap().len(), 2);
    let r = w
        .call(
            Method::DELETE,
            &format!("{F}/chats/{cid}"),
            Some(json!({})),
            Some(&alice),
        )
        .await;
    assert_eq!(r.body["removed"], true);
    let found = w
        .call(
            Method::GET,
            &format!("{F}/search?q=track"),
            None,
            Some(&alice),
        )
        .await;
    assert!(found.body["messages"].as_array().unwrap().is_empty());
    // A turn asked to read it is told it is not shared.
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&alice),
        )
        .await;
    let next = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.model.push(calls(
        "",
        &[
            ("read_chat", json!({"cid": cid})),
            ("search_memory", json!({"words": "track"})),
        ],
    ));
    w.model.says("Nothing found.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{next}/say"),
        Some(json!({"text": "what did I say", "version": v})),
        Some(&alice),
    )
    .await;
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap();
    let results: Vec<String> = asked
        .last()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| m["content"].as_str().unwrap().to_owned())
        .collect();
    assert!(results[0].contains("Chats are one-to-one"));
    assert!(!results[1].contains("on track"), "{}", results[1]);
}

#[tokio::test]
async fn clearing_history_removes_everything_personal() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    alices_chat(&w, &alice, "Is dark mode on track").await;
    let r = w
        .call(
            Method::POST,
            "/api/history/clear",
            Some(json!({})),
            Some(&alice),
        )
        .await;
    assert_eq!(r.status, 400);
    let r = w
        .call(
            Method::POST,
            "/api/history/clear",
            Some(json!({"confirm": "clear"})),
            Some(&alice),
        )
        .await;
    assert_eq!(r.body["removed"]["chats"], 1);
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&alice))
        .await;
    assert!(state.body["chats"].as_array().unwrap().is_empty());
    let found = w
        .call(
            Method::GET,
            &format!("{F}/search?q=track"),
            None,
            Some(&alice),
        )
        .await;
    assert!(found.body["messages"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn the_bridge_fragment_holds_no_login_and_no_chat_words() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    alices_chat(&w, &alice, "Our secret launch plan").await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&alice))
        .await;
    let req = hyper::Request::builder()
        .uri("/bridge/acme.json")
        .header("x-industry-obeya", KEY)
        .body(http_body_util::Full::new(bytes::Bytes::new()))
        .unwrap();
    let r = std::sync::Arc::clone(&w.app).handle(req).await;
    use http_body_util::BodyExt as _;
    let text =
        String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(text.contains("A question waits for an answer"));
    for word in ["alice", "bea", "secret", "launch", "track"] {
        assert!(!text.to_lowercase().contains(word), "{word} in {text}");
    }
}

#[tokio::test]
async fn a_turn_sees_only_the_persons_own_chats() {
    let w = World::new();
    let bob = w.sign_in("bob").await;
    alices_chat(&w, &bob, "Bob's private worry").await;
    let alice = w.sign_in("alice").await;
    alices_chat(&w, &alice, "Alice asks about limits").await;
    let asked = w.model.asked.lock().unwrap();
    let alices = asked.last().unwrap();
    let all: String = alices.iter().map(|m| m.to_string()).collect();
    assert!(all.contains("Alice asks about limits"));
    assert!(!all.contains("private worry"));
}
