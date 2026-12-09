//! Chats are one-to-one (AGENTS rule 3): another person's chat is never
//! found, read, searched or hinted at, and what is removed is gone.

use hyper::Method;
use serde_json::json;

use crate::common::{Ask, KEY, World, calls, results};
use crate::gateway_port::on_stand_in;
use crate::gateway_samples::Ear;

const F: &str = "/api/f/acme";

/// What each round the model was asked sends the gateway, as a stand-in
/// gateway hears it: the privacy checks search what leaves Obeya, not the
/// test's view of it.
async fn sent(w: &World) -> Vec<String> {
    let ear = Ear::default();
    let gateway = on_stand_in(&ear).await;
    let rounds: Vec<_> = {
        let asked = w.model.asked.lock().unwrap();
        let tools = w.model.tools.lock().unwrap();
        asked.iter().cloned().zip(tools.iter().cloned()).collect()
    };
    // The stand-in answers each 500; only what it heard is read.
    for (messages, tools) in &rounds {
        let _ = gateway.ask(messages, tools).await;
    }
    ear.heard()
        .into_iter()
        .map(|h| String::from_utf8(h.body).unwrap())
        .collect()
}

async fn alices_chat(w: &World, c: &str, text: &str) -> String {
    chat_in(w, c, "acme", text).await
}

/// A chat of the person of cookie `c` in factory `f`, with `text` said
/// and answered; its id.
async fn chat_in(w: &World, c: &str, f: &str, text: &str) -> String {
    let r = w
        .call(
            Method::POST,
            &format!("/api/f/{f}/chats"),
            Some(json!({})),
            Some(c),
        )
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = r.body["chat"]["version"].clone();
    w.model.says("It is on track for 0.9.");
    w.call(
        Method::POST,
        &format!("/api/f/{f}/chats/{cid}/say"),
        Some(json!({"text": text, "files": [], "version": v})),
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
        Some(json!({"text": format!("What is in #{cid}?"), "files": [], "version": v})),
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
        Some(json!({"text": "What is in #zzzzzzzzz?", "files": [], "version": v})),
        Some(&bob),
    )
    .await;
    w.app.settled().await;
    let got = w
        .call(Method::GET, &format!("{F}/chats/{other}"), None, Some(&bob))
        .await;
    assert_eq!(got.body["lines"][1]["text"].as_str().unwrap(), said);
    // No model was asked for either, so nothing of it went anywhere.
    assert!(
        sent(&w)
            .await
            .iter()
            .all(|r| !(r.contains("Secret plans") && r.contains("bob")))
    );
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
    let r = w.remove_chat(&alice, &cid, false).await;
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
        Some(json!({"text": "what did I say", "files": [], "version": v})),
        Some(&alice),
    )
    .await;
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap();
    let results = results(asked.last().unwrap());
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
    let r = w.clear_history(&alice).await;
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

/// The person's clearing of factory `f`, as the embedded room view asks it
/// through the host's relay, with `body`.
async fn clear_in(w: &World, c: &str, f: &str, body: serde_json::Value) -> crate::common::Got {
    w.call(
        Method::POST,
        &format!("/api/f/{f}/history/clear"),
        Some(body),
        Some(c),
    )
    .await
}

/// The ids of the chats the person of cookie `c` has in factory `f`.
async fn chats_in(w: &World, c: &str, f: &str) -> Vec<String> {
    let state = w
        .call(Method::GET, &format!("/api/f/{f}/state"), None, Some(c))
        .await;
    assert_eq!(state.status, 200, "{}", state.text);
    state.body["chats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["cid"].as_str().unwrap().to_owned())
        .collect()
}

/// The factories of the memory lines `login` keeps, as the store has them.
fn remembered(w: &World, login: &str) -> Vec<String> {
    use obeya_port::memory::Index as _;
    let mut kept: Vec<String> = w
        .real()
        .kept(login)
        .unwrap()
        .into_iter()
        .map(|d| d.factory)
        .collect();
    kept.sort();
    kept.dedup();
    kept
}

#[tokio::test]
async fn clearing_one_factorys_history_leaves_every_other_and_every_other_persons() {
    let w = World::over_real_store();
    let bob = w.sign_in("bob").await;
    let bobs = chat_in(&w, &bob, "acme", "Bob asks if dark mode is on track").await;
    let alice = w.sign_in("alice").await;
    let gone = chat_in(&w, &alice, "acme", "Is dark mode on track").await;
    let kept = chat_in(&w, &alice, "beta", "Is the beta on track").await;
    assert_eq!(remembered(&w, "alice"), ["acme", "beta"]);
    let r = clear_in(&w, &alice, "acme", json!({"confirm": "clear"})).await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(
        r.body["removed"],
        json!({"chats": 1, "drafts": 0, "pins": 0, "recent": 0})
    );
    assert!(chats_in(&w, &alice, "acme").await.is_empty());
    let gone_read = w
        .call(
            Method::GET,
            &format!("{F}/chats/{gone}"),
            None,
            Some(&alice),
        )
        .await;
    assert_eq!(gone_read.status, 404, "{}", gone_read.text);
    // Her history in beta, and bob's in acme, are as they were.
    assert_eq!(chats_in(&w, &alice, "beta").await, [kept]);
    assert_eq!(remembered(&w, "alice"), ["beta"]);
    let found = w
        .call(Method::GET, "/api/f/beta/search?q=beta", None, Some(&alice))
        .await;
    assert!(!found.body["messages"].as_array().unwrap().is_empty());
    assert_eq!(chats_in(&w, &bob, "acme").await, [bobs]);
    assert_eq!(remembered(&w, "bob"), ["acme"]);
}

#[tokio::test]
async fn a_factorys_clearing_needs_its_confirmation_as_the_whole_one_does() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = alices_chat(&w, &alice, "Is dark mode on track").await;
    for body in [json!({}), json!({"confirm": "yes"})] {
        let r = clear_in(&w, &alice, "acme", body.clone()).await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (400, Some("Clearing needs its confirmation.")),
            "{body}"
        );
    }
    assert_eq!(chats_in(&w, &alice, "acme").await, [cid]);
}

#[tokio::test]
async fn a_factorys_clearing_answers_an_unknown_factory_and_no_standing_as_its_routes_do() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = chat_in(&w, &alice, "beta", "Is the beta on track").await;
    let confirmed = json!({"confirm": "clear"});
    // Where the person stands, the route is there and clears.
    let r = clear_in(&w, &alice, "acme", confirmed.clone()).await;
    assert_eq!(r.status, 200, "{}", r.text);
    let r = clear_in(&w, &alice, "nope", confirmed.clone()).await;
    let state = w
        .call(Method::GET, "/api/f/nope/state", None, Some(&alice))
        .await;
    assert_eq!((r.status, &r.body), (404, &state.body));
    w.industry.set_on(
        "beta",
        Ask::Access,
        json!({"login": "alice", "can_read": false, "can_file": false,
               "visibility": "private", "allowed": false}),
    );
    // A new sign-in, so industry is asked again, as a minute later.
    let again = w.sign_in("alice").await;
    let r = clear_in(&w, &again, "beta", confirmed.clone()).await;
    let tickets = w
        .call(Method::GET, "/api/f/beta/tickets", None, Some(&again))
        .await;
    assert_eq!((r.status, &r.body), (403, &tickets.body));
    let r = w
        .call(
            Method::POST,
            "/api/f/beta/history/clear",
            Some(confirmed.clone()),
            None,
        )
        .await;
    assert_eq!((r.status, r.body["sign_in"].as_bool()), (401, Some(true)));
    // Nothing of beta was cleared.
    use obeya_port::store::Chats as _;
    let kept = w.store.chats("alice", "beta").unwrap();
    assert_eq!(
        kept.iter().map(|c| c.cid.as_str()).collect::<Vec<_>>(),
        [cid]
    );
}

#[tokio::test]
async fn the_persons_clearing_still_clears_every_factory() {
    let w = World::over_real_store();
    let alice = w.sign_in("alice").await;
    chat_in(&w, &alice, "acme", "Is dark mode on track").await;
    chat_in(&w, &alice, "beta", "Is the beta on track").await;
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["removed"]["chats"], 2);
    assert!(chats_in(&w, &alice, "acme").await.is_empty());
    assert!(chats_in(&w, &alice, "beta").await.is_empty());
    assert!(remembered(&w, "alice").is_empty());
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
        .header("x-industry-annex-key", KEY)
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
    let all = sent(&w).await.pop().unwrap();
    assert!(all.contains("Alice asks about limits"));
    assert!(!all.contains("private worry"));
}

/// Says `text` in chat `cid` of the person of cookie `c`, at its current
/// version, and waits for what follows.
async fn say(w: &World, c: &str, cid: &str, text: &str) {
    let got = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(c))
        .await;
    let v = got.body["chat"]["version"].clone();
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
}

/// Alice defines /check in a chat of hers and shares it; the chat's id.
async fn alices_shared_command(w: &World, alice: &str) -> String {
    let cid = alices_chat(w, alice, "What merged lately").await;
    say(
        w,
        alice,
        &cid,
        "/define check: Check what merged since the release.",
    )
    .await;
    let r = w
        .call(
            Method::PATCH,
            &format!("{F}/commands/check"),
            Some(json!({"shared": true})),
            Some(alice),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    cid
}

fn own_check(state: &serde_json::Value) -> serde_json::Value {
    state["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "check" && c["by"] == "alice")
        .cloned()
        .unwrap()
}

#[tokio::test]
async fn a_shared_command_says_nothing_of_its_authors_chat() {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = alices_shared_command(&w, &alice).await;
    let bob = w.sign_in("bob").await;
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&bob))
        .await;
    let check = own_check(&state.body);
    assert!(check["cid"].is_null(), "{check}");
    assert!(!state.text.contains(&cid), "{}", state.text);
    // Run in bob's own chat, the note names who made it, not where.
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&bob),
        )
        .await;
    let mine = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.model.says("Nothing that could break merged.");
    say(&w, &bob, &mine, "/check").await;
    let got = w
        .call(Method::GET, &format!("{F}/chats/{mine}"), None, Some(&bob))
        .await;
    assert!(
        got.text
            .contains("Ran /check (from @alice): Check what merged since the release."),
        "{}",
        got.text
    );
    assert!(!got.text.contains(&cid), "{}", got.text);
}

fn shared_cid(w: &World) -> Option<String> {
    crate::store::shared_cid(&w.dir.path().join("state"))
}

#[tokio::test]
async fn clearing_history_forgets_the_chats_commands_were_made_in() {
    let w = World::over_real_store();
    let alice = w.sign_in("alice").await;
    let cid = alices_shared_command(&w, &alice).await;
    assert_eq!(shared_cid(&w), None);
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&alice))
        .await;
    assert_eq!(own_check(&state.body)["cid"], json!(cid));
    let r = w.clear_history(&alice).await;
    assert_eq!(r.status, 200, "{}", r.text);
    // The command stays, shared, and nothing of the chat is left with it.
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&alice))
        .await;
    let check = own_check(&state.body);
    assert!(check["cid"].is_null() && check["shared"] == true, "{check}");
    assert_eq!(shared_cid(&w), None);
}

#[tokio::test]
async fn removing_a_chat_forgets_it_as_where_a_command_was_made() {
    let w = World::over_real_store();
    let alice = w.sign_in("alice").await;
    let cid = alices_shared_command(&w, &alice).await;
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&alice))
        .await;
    assert_eq!(own_check(&state.body)["cid"], json!(cid));
    let r = w.remove_chat(&alice, &cid, false).await;
    assert_eq!(r.status, 200, "{}", r.text);
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&alice))
        .await;
    let check = own_check(&state.body);
    assert!(check["cid"].is_null() && check["shared"] == true, "{check}");
    assert_eq!(shared_cid(&w), None);
}
