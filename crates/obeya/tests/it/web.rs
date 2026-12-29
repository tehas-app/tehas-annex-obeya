use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::Method;
use hyper::Request;
use obeya_core::asks::{
    ApplyAsk, AsCame, Close, CloseReason, CommentAsk, MoveAsk, Place, PressKind,
};
use obeya_core::decide::releases::Slot;
use obeya_core::outcomes::{Down, Refusal, Why};
use obeya_port::store::{Fail as StoreFail, Ledger, Line, LineData, Lines, Speaker};
use serde_json::{Value, json};
use std::sync::Arc;

use crate::common::{Ask, KEY, NOW, Sent, StorePlay, World, calls, own, results};

const F: &str = "/api/f/acme";

async fn signed_in() -> (World, String) {
    let w = World::new();
    let c = w.sign_in("alice").await;
    (w, c)
}

/// As [`signed_in`], over the real store: the tests that play what the
/// adapter cannot read or keep corrupt its files there (OB-77f), as the
/// contract tests do.
async fn signed_in_real() -> (World, String) {
    let w = World::over_real_store();
    let c = w.sign_in("alice").await;
    (w, c)
}

async fn new_chat(w: &World, c: &str) -> (String, u32) {
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(c),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let v = u32::try_from(r.body["chat"]["version"].as_u64().unwrap()).unwrap();
    (cid, v)
}

async fn chat(w: &World, c: &str, cid: &str) -> Value {
    w.call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(c))
        .await
        .body
}

fn version(v: &Value) -> u64 {
    v["chat"]["version"].as_u64().unwrap()
}

#[tokio::test]
async fn health_and_plain_answers() {
    // Obeya serves no pages of its own: the shell that shows the work is
    // industry's. What is left of its HTTP surface answers plain.
    let w = World::new();
    let r = w.call(Method::GET, "/health", None, None).await;
    assert_eq!((r.status, r.text.as_str()), (200, "ok"));
    assert_eq!(r.headers["cache-control"], "no-store");
    // An address that names nothing here, of any kind, is plain.
    for path in [
        "/elsewhere",
        "/f/nope/",
        "/f/acme/",
        "/f/acme/c/BAD",
        "/f/acme/t/0431",
        "/assets/nothing.js",
    ] {
        let r = w.call(Method::GET, path, None, None).await;
        assert_eq!(r.status, 404, "{path}");
        assert_eq!(r.text, "Not found.\n", "{path}");
    }
    assert_eq!(
        w.call(Method::POST, "/fixture/reset", None, None)
            .await
            .status,
        404
    );
}

#[tokio::test]
async fn sign_in_keeps_a_host_only_cookie() {
    let w = World::new();
    w.industry.set(Ask::Take, json!({"session": "frame-1"}));
    w.industry.set(Ask::Me, json!({"login": "Alice"}));
    let r = w
        .call(
            Method::POST,
            "/api/session",
            Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
            None,
        )
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["login"], "alice");
    let cookie = r.headers["set-cookie"].to_str().unwrap();
    assert!(
        cookie.starts_with("obeya_session=")
            && cookie.contains("HttpOnly")
            && cookie.contains("SameSite=Lax")
    );
    assert!(!cookie.contains("Domain"));
    let take = w.industry.calls(&Ask::Take);
    assert_eq!(
        take[0].sent,
        Sent::Code {
            code: "abc".to_owned(),
            verifier: "v".repeat(43)
        }
    );
    let c = cookie.split(';').next().unwrap();
    assert_eq!(
        w.call(Method::GET, "/api/me", None, Some(c)).await.body["login"],
        "alice"
    );
    let r = w
        .call(Method::POST, "/api/signout", Some(json!({})), Some(c))
        .await;
    assert_eq!(r.body["signed_out"], true);
    assert!(
        r.headers["set-cookie"]
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );
    assert_eq!(w.industry.calls(&Ask::SignOut).len(), 1);
    assert_eq!(
        w.call(Method::GET, "/api/me", None, Some(c)).await.status,
        401
    );
}

#[tokio::test]
async fn a_bad_code_or_verifier_is_sign_in_again() {
    let w = World::new();
    let short = w
        .call(
            Method::POST,
            "/api/session",
            Some(json!({"code": "abc", "verifier": "short"})),
            None,
        )
        .await;
    assert_eq!((short.status, &short.body["sign_in"]), (401, &json!(true)));
    assert!(w.industry.calls(&Ask::Take).is_empty());
    w.industry.fail(Ask::Take, Refusal::new(Why::Denied, None));
    let r = w
        .call(
            Method::POST,
            "/api/session",
            Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
            None,
        )
        .await;
    assert_eq!(r.status, 401);
    w.industry.fail(Ask::Take, Down::Unreachable);
    let r = w
        .call(
            Method::POST,
            "/api/session",
            Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
            None,
        )
        .await;
    assert_eq!(r.status, 502);
}

#[tokio::test]
async fn the_api_needs_a_session_and_writes_need_the_page() {
    let (w, c) = signed_in().await;
    let r = w.call(Method::GET, &format!("{F}/state"), None, None).await;
    assert_eq!(r.status, 401);
    assert_eq!(r.body["error"], "Sign in to carry on. Your chats are kept.");
    assert_eq!(r.body["sign_in"], true);
    let r = w
        .call(
            Method::GET,
            &format!("{F}/state"),
            None,
            Some("obeya_session=forged"),
        )
        .await;
    assert_eq!(r.status, 401);
    let r = w
        .call_with(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&c),
            None,
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str().unwrap()),
        (403, "This press must come from the page itself.")
    );
    let r = w
        .call_with(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&c),
            Some("http://evil.example"),
        )
        .await;
    assert_eq!(r.status, 403);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!([1])),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 400);
    assert_eq!(
        r.headers["content-security-policy"],
        "default-src 'none'; frame-ancestors 'none'"
    );
}

#[tokio::test]
async fn industry_decides_who_reads_a_factory() {
    let (w, c) = signed_in().await;
    let r = w
        .call(Method::GET, "/api/f/nope/state", None, Some(&c))
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str().unwrap()),
        (404, "There is no Obeya here.")
    );
    w.industry.set_on(
        "beta",
        Ask::Access,
        json!({"login": "alice", "can_read": false, "can_file": false,
               "visibility": "private", "allowed": false}),
    );
    let r = w
        .call(Method::GET, "/api/f/beta/state", None, Some(&c))
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str().unwrap()),
        (403, "You cannot read this factory's tickets.")
    );
    // Nor is any of its API theirs to read.
    for path in ["/api/f/beta/tickets", "/api/f/beta/releases"] {
        let r = w.call(Method::GET, path, None, Some(&c)).await;
        assert_eq!(r.status, 403, "{path}");
        assert!(r.text.contains("You cannot read this factory"), "{path}");
    }
}

#[tokio::test]
async fn an_answer_about_reading_that_cannot_be_read_lets_no_one_in() {
    let (w, c) = signed_in().await;
    for answer in [
        json!({"login": "alice", "can_read": true}),
        json!({"login": "alice", "can_read": "yes", "can_file": true,
               "visibility": "private", "allowed": true}),
        json!([]),
    ] {
        w.industry.set_on("beta", Ask::Access, answer.clone());
        let r = w
            .call(Method::GET, "/api/f/beta/state", None, Some(&c))
            .await;
        assert_eq!(r.status, 502, "{answer}");
    }
    // The tracker hides the repository from them: they may not read it.
    w.industry.hidden("beta");
    let r = w
        .call(Method::GET, "/api/f/beta/state", None, Some(&c))
        .await;
    assert_eq!(r.status, 403);
    assert!(!r.text.contains("GitHub"));
    // Before a sign-in the API is the sign-in alone, and asks nothing.
    let before = w.industry.asked();
    let r = w.call(Method::GET, "/api/f/beta/state", None, None).await;
    assert_eq!(r.status, 401);
    assert_eq!(r.body["sign_in"], true);
    assert_eq!(w.industry.asked(), before);
}

#[tokio::test]
async fn a_tracker_that_no_longer_takes_the_sign_in_ends_the_session_wherever_it_is_heard() {
    let (w, c) = signed_in().await;
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    // A read the page does not wait on: the tickets behind the state.
    w.industry.fail(Ask::Tickets, Down::SignIn);
    w.clock
        .fetch_add(20_000, std::sync::atomic::Ordering::SeqCst);
    let _ = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    let r = w.call(Method::GET, "/api/me", None, Some(&c)).await;
    assert_eq!(r.status, 401, "{}", r.text);
    assert_eq!(r.body["sign_in"], true);
}

#[tokio::test]
async fn a_factory_industry_will_not_let_the_person_read_is_not_theirs_to_read() {
    let (w, c) = signed_in().await;
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let asked = |w: &World| {
        w.industry
            .calls(&Ask::Access)
            .iter()
            .filter(|s| s.factory.as_deref() == Some("acme"))
            .count()
    };
    let before = asked(&w);
    // Industry refuses a read of the factory: the tracker hides it from the
    // person since Obeya last asked.
    w.industry.fail(Ask::Ticket(431), Down::NotReader);
    let r = w
        .call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    assert_eq!(r.status, 403, "{}", r.text);
    assert_eq!(r.body["error"], "You cannot read this factory's tickets.");
    // The person stays signed in, and what industry said of their standing
    // on the factory is asked again on the next read, not kept.
    assert_eq!(
        w.call(Method::GET, "/api/me", None, Some(&c)).await.status,
        200
    );
    let _ = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(asked(&w), before + 1);
}

#[tokio::test]
async fn industry_down_or_signed_out() {
    let (w, c) = signed_in().await;
    w.industry.fail(Ask::Access, Down::Unreachable);
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(r.status, 502);
    assert_eq!(
        r.body["error"],
        "Obeya cannot reach the factory's records just now. Try again soon."
    );
    w.industry.fail(Ask::Access, Down::SignIn);
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!((r.status, &r.body["sign_in"]), (401, &json!(true)));
    // The session ended with industry's.
    assert_eq!(
        w.call(Method::GET, "/api/me", None, Some(&c)).await.status,
        401
    );
}

/// The adapters do not retry (R6): a failed read of the tickets is said
/// as unreadable, never as an empty list, and asked once; a write that
/// went unheard is sent once, never again.
#[tokio::test]
async fn a_failed_tickets_read_is_unreadable_never_empty_and_nothing_is_retried() {
    let (w, c) = signed_in().await;
    let down = "Obeya cannot reach the factory's records just now. Try again soon.";
    for play in ["unreachable", "unheard", "not its shape"] {
        match play {
            "unreachable" => w.industry.fail(Ask::Tickets, Down::Unreachable),
            "unheard" => w.industry.fail(Ask::Tickets, Down::Unheard),
            _ => w.industry.set(Ask::Tickets, json!({"tickets": "none"})),
        }
        let before = w.industry.calls(&Ask::Tickets).len();
        let r = w
            .call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
            .await;
        assert_eq!((r.status, &r.body["error"]), (502, &json!(down)), "{play}");
        assert!(r.body.get("tickets").is_none(), "{play}: {}", r.text);
        assert_eq!(w.industry.calls(&Ask::Tickets).len(), before + 1, "{play}");
    }
    w.industry.fail(Ask::Comment(418), Down::Unheard);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/418/comment"),
            Some(json!({"text": "per account", "answers_ask": false})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 502, "{}", r.text);
    assert_eq!(w.industry.calls(&Ask::Comment(418)).len(), 1);
}

/// Tickets read beside releases that cannot be read are listed with their
/// places said unread, never in no release (OB-57, hard rule 4); read
/// again with the releases, their places come back.
#[tokio::test]
async fn tickets_whose_releases_cannot_be_read_say_their_places_are_unread() {
    let (w, c) = signed_in().await;
    let url = format!("{F}/tickets");
    let tickets = || w.call(Method::GET, &url, None, Some(&c));
    let r = tickets().await;
    assert_eq!((r.status, &r.body["places_unread"]), (200, &json!(false)));
    assert!(
        r.body["tickets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["release"].is_string()),
        "{}",
        r.text
    );
    for down in [Down::Unreachable, Down::Unheard] {
        w.industry.fail(Ask::Releases, down);
        let r = tickets().await;
        assert_eq!(r.status, 200, "{down:?}: {}", r.text);
        assert_eq!(r.body["places_unread"], json!(true), "{down:?}");
        let listed = r.body["tickets"].as_array().unwrap();
        assert!(!listed.is_empty(), "{down:?}");
        assert!(listed.iter().all(|t| t["release"].is_null()), "{down:?}");
    }
    w.industry.set(Ask::Releases, crate::common::releases());
    let r = tickets().await;
    assert_eq!(r.body["places_unread"], json!(false));
}

/// A refresh reads, then keeps its snapshot under the lock, whatever the
/// cache holds: two refreshes of one factory can finish in completion
/// order, and the read that started first must not replace a newer
/// snapshot or say its step backwards to the pages (issue #461).
#[tokio::test]
async fn a_slow_read_that_started_first_never_steps_the_cache_back() {
    let (w, c) = signed_in().await;
    let url = format!("{F}/tickets");
    let mut news = w.app.hub.listen_factory("acme");
    while news.try_recv().is_ok() {}
    // A starts first, and industry holds its read unanswered.
    w.industry.tickets_in_order([crate::common::tickets()]);
    w.industry.tickets_hold();
    let a = w.call(Method::GET, &url, None, Some(&c));
    tokio::pin!(a);
    let mut a_early = None;
    while w.industry.tickets_running() == 0 {
        tokio::select! {
            biased;
            r = a.as_mut() => { a_early = Some(r); break; }
            _ = tokio::time::sleep(std::time::Duration::from_millis(5)) => {}
        }
    }
    assert!(
        a_early.is_none(),
        "the held read finished before it was let go"
    );
    // B starts after A and answers first: ticket 431 has moved on.
    let moved_says = "Waiting on a review";
    let mut newer = crate::common::tickets();
    newer["tickets"][3]["state"]["says"] = json!(moved_says);
    w.industry.set(Ask::Tickets, newer);
    let b = w.call(Method::GET, &url, None, Some(&c)).await;
    assert_eq!(b.status, 200, "{}", b.text);
    assert_eq!(
        b.body["tickets"][3]["says"],
        json!(moved_says),
        "{}",
        b.text
    );
    // B said the change to the pages.
    let mut said_new = false;
    while let Ok(n) = news.try_recv() {
        if let obeya::live::News::TicketsChanged { tickets, .. } = &n {
            assert!(
                tickets.iter().any(|t| t.n == 431 && t.says == moved_says),
                "B said a list that is not the newer one"
            );
            said_new = true;
        }
    }
    assert!(said_new, "the refresh that finished said nothing");
    // A answers at last, with the list it read before B started.
    w.industry.tickets_answer();
    let a = a.await;
    assert_eq!(a.status, 200, "{}", a.text);
    assert_eq!(
        a.body["tickets"][3]["says"],
        json!(moved_says),
        "the late read must hand back the newer snapshot the cache keeps, not the stale one it read: {}",
        a.text
    );
    // And nothing stepped the pages back.
    while let Ok(n) = news.try_recv() {
        if let obeya::live::News::TicketsChanged { tickets, .. } = &n {
            assert!(
                tickets.iter().any(|t| t.n == 431 && t.says == moved_says),
                "a late read republished the older list"
            );
        }
    }
}

/// The search's ticket hits say when their releases could not be read, so
/// a hit's null release is never taken for no release (OB-57, hard rule 4).
#[tokio::test]
async fn a_search_whose_releases_cannot_be_read_says_so_beside_its_hits() {
    let (w, c) = signed_in().await;
    let tickets = format!("{F}/tickets");
    let r = w.call(Method::GET, &tickets, None, Some(&c)).await;
    let n = r.body["tickets"][0]["n"].as_u64().unwrap();
    let search = format!("{F}/search?q=%23{n}");
    let found = |b: &Value| {
        b["tickets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["n"] == json!(n))
            .cloned()
    };
    let r = w.call(Method::GET, &search, None, Some(&c)).await;
    assert_eq!((r.status, &r.body["places_unread"]), (200, &json!(false)));
    assert!(found(&r.body).is_some(), "{}", r.text);
    w.industry.fail(Ask::Releases, Down::Unreachable);
    w.call(Method::GET, &tickets, None, Some(&c)).await;
    let r = w.call(Method::GET, &search, None, Some(&c)).await;
    assert_eq!((r.status, &r.body["places_unread"]), (200, &json!(true)));
    let hit = found(&r.body).unwrap_or_else(|| panic!("{}", r.text));
    assert!(hit["release"].is_null(), "{}", r.text);
}

#[tokio::test]
async fn a_factory_that_plans_no_releases_is_told_so_not_that_it_is_down() {
    let (w, c) = signed_in().await;
    w.industry.not_planned();
    let r = w
        .call(Method::GET, &format!("{F}/releases"), None, Some(&c))
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(
        r.body,
        json!({"error": "This factory plans no releases.", "planned": false})
    );
    // Another 404 of the releases, such as Obeya not on for the factory, is
    // not an empty plan.
    w.industry.fail(
        Ask::Releases,
        Refusal::new(Why::Missing, Some("Obeya is not on for that factory")),
    );
    let r = w
        .call(Method::GET, &format!("{F}/releases"), None, Some(&c))
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(r.body, json!({"error": "There is no Obeya here."}));
    // A press on the releases that industry does not find is still not here.
    w.industry.fail(
        Ask::Plan,
        Refusal::new(Why::Missing, Some("This factory plans no releases.")),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/releases/plan"),
            Some(json!({})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(r.body["error"], "There is no Obeya here.");
    assert!(r.body.get("planned").is_none());
}

#[tokio::test]
async fn state_holds_chats_needs_and_commands() {
    let (w, c) = signed_in().await;
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["login"], "alice");
    assert_eq!(r.body["canFile"], true);
    assert_eq!(r.body["needs"][0]["n"], 418);
    let names: Vec<&str> = r.body["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(names.starts_with(&["new", "needs", "status", "find", "define", "commands"]));
    let tickets = w
        .call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    assert_eq!(tickets.body["tickets"].as_array().unwrap().len(), 6);
    assert_eq!(tickets.body["generatedAt"], "2026-11-18T12:00:00Z");
    assert_eq!(
        w.industry.calls(&Ask::Tickets)[0].session.as_deref(),
        Some("frame-alice")
    );
}

#[tokio::test]
async fn a_message_gets_a_helper_turn_and_versions_guard_writes() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    // The blank chat already there is the new one.
    assert_eq!(new_chat(&w, &c).await.0, cid);
    w.model.says("Write it up as a ticket?");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "Can tickets have due dates", "files": [], "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    assert_eq!(r.body["line"]["who"], "person");
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1]["who"], "helper");
    assert_eq!(lines[1]["text"], "Write it up as a ticket?");
    assert_eq!(got["chat"]["title"], "Can tickets have due dates");
    assert_eq!(got["chat"]["unread"], "a reply");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "again", "files": [], "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["stale"], true);
    assert_eq!(r.body["version"], version(&got));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/read"),
            Some(json!({})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200);
    assert!(chat(&w, &c, &cid).await["chat"]["unread"].is_null());
}

#[tokio::test]
async fn start_a_new_ticket_asks_idea_or_problem_and_a_choice_answers() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Start a new ticket", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let q = &got["lines"][1];
    assert_eq!(q["choices"]["offer"], false);
    assert_eq!(
        q["choices"]["items"][0]["label"],
        "An idea for something new or better"
    );
    assert!(q["choices"]["items"][0].get("action").is_none());
    assert_eq!(got["chat"]["waiting"], true);
    w.model.says("What should it do?");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": 2, "choice": "c1", "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["lines"][1]["choices"]["chosen"], "c1");
    assert_eq!(
        got["lines"][2]["text"],
        "An idea for something new or better"
    );
    assert_eq!(got["lines"][3]["text"], "What should it do?");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": 2, "choice": "c2", "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
}

#[tokio::test]
async fn a_ticket_chat_is_made_on_first_open_and_presses_go_to_industry() {
    let (w, c) = signed_in().await;
    let retry = json!([{"kind": "retry", "text": "Try again", "enabled": true, "why": null}]);
    w.industry.set(
        Ask::Ticket(431),
        crate::common::view(431, "needs_person", "Stopped", retry.clone()),
    );
    w.industry.set(
        Ask::Press(431),
        crate::common::view(431, "needs_person", "Stopped", retry),
    );
    w.model.push(calls(
        "It paused on a check. Trying again is the usual fix.",
        &[("propose_press", json!({"number": 431, "kind": "retry"}))],
    ));
    w.model
        .says("It paused on a check. Trying again is the usual fix.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["chat"]["kind"], "ticket");
    assert_eq!(r.body["chat"]["ticket"], 431);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let again = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    assert_eq!(again.body["chat"]["cid"], cid.as_str());
    let got = chat(&w, &c, &cid).await;
    let line = &got["lines"][0];
    assert_eq!(line["press"]["action"], json!({"kind": "retry"}));
    assert_eq!(line["choices"]["offer"], true);
    assert_eq!(line["choices"]["items"][0]["label"], "Try again");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/press"),
            Some(json!({"seq": 1, "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["said"], "@alice pressed try again on #431");
    let act = w.industry.calls(&Ask::Press(431));
    assert_eq!(
        act[0].sent,
        Sent::as_came(PressKind::Retry, json!({"kind": "retry"}))
    );
    assert_eq!(act[0].session.as_deref(), Some("frame-alice"));
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(state.body["recent"][0]["n"], 431);
    let view = w
        .call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    assert_eq!(view.body["stage"], "stop");
    assert_eq!(view.body["frozen"], false);
}

/// D53: a line kept from before Refine left still opens and reads. Its
/// button is closed and says why, a press on it from an older page is
/// refused by its name on every way in, nothing goes to industry, and the
/// line's other choice stays open.
#[tokio::test]
async fn a_kept_offer_of_refine_reads_and_is_refused_by_its_name() {
    const GONE: &str =
        "Refine is no longer offered. Ask for a blueprint, or change the ticket's text.";
    let (w, c) = signed_in().await;
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let kept = json!({
        "choices": {"offer": true, "chosen": null, "items": [
            {"id": "c1", "label": "Refine", "enabled": true, "why": null,
             "action": {"kind": "press", "n": 431, "act": {"kind": "refine"}}},
            {"id": "c2", "label": "Not now", "enabled": true, "why": null,
             "action": {"kind": "reply"}},
        ]},
        "press": {"action": {"kind": "refine"}, "label": "Refine", "n": 431},
    })
    .to_string();
    let words = "Press Refine to have #431 rewritten.";
    let (line, _) = w
        .app
        .stores
        .append(
            &own("alice"),
            &cid,
            NOW,
            Speaker::Helper,
            words,
            LineData::of(Some(&kept)),
        )
        .unwrap();
    let past = LineData::of(Some(
        r#"{"pressed":{"n":431,"kind":"refine","choice":null,"at":1}}"#,
    ));
    let note = "@alice pressed refine on #431";
    w.app
        .stores
        .append(&own("alice"), &cid, NOW, Speaker::Note, note, past)
        .unwrap();

    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    let shown = lines.iter().find(|l| l["seq"] == line.seq).unwrap();
    assert_eq!(shown["text"], words);
    assert_eq!(shown["choices"]["items"][0]["label"], "Refine");
    assert_eq!(shown["choices"]["items"][0]["enabled"], false);
    assert_eq!(shown["choices"]["items"][0]["why"], GONE);
    assert_eq!(shown["choices"]["items"][1]["enabled"], true);
    assert!(shown.get("press").is_none(), "{shown}");
    assert_eq!(lines.last().unwrap()["text"], note);

    // As a page opened before the change still sends them.
    let v = version(&got);
    for (path, body) in [
        (
            format!("{F}/chats/{cid}/choose"),
            json!({"seq": line.seq, "choice": "c1", "version": v}),
        ),
        (
            format!("{F}/chats/{cid}/press"),
            json!({"seq": line.seq, "version": v}),
        ),
        (format!("{F}/t/431/act"), json!({"kind": "refine"})),
    ] {
        let r = w.call(Method::POST, &path, Some(body), Some(&c)).await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (409, Some(GONE)),
            "{path}"
        );
    }
    assert!(w.industry.calls(&Ask::Press(431)).is_empty());
    // Kept as it was stored, and no choice taken.
    let stored = w.app.stores.line(&own("alice"), &cid, line.seq).unwrap();
    assert_eq!(stored.unwrap().data, line.data);

    // The helper is told the line's words and its open choice, and not the
    // press that left, which it would offer again.
    w.model.says("It waits.");
    let v = version(&chat(&w, &c, &cid).await);
    let say = json!({"text": "What now?", "files": [], "version": v});
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(say),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.body);
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap().clone();
    let told: Vec<_> = asked.last().unwrap().iter().map(|m| m.text()).collect();
    let told = told.iter().find(|t| t.starts_with(words)).unwrap();
    assert!(told.ends_with("(Choices offered: Not now)"), "{told}");
}

#[tokio::test]
async fn a_state_that_does_not_read_makes_the_ticket_view_unreadable() {
    // The page is never given a stage the server guessed: a state that
    // does not read makes the ticket's view unreadable (rule 4, A6,
    // OB-46), and the page is told so. A whole view whose state reads
    // gets the stage, the kind and the frozen added, as the test above
    // this one shows.
    let (w, c) = signed_in().await;
    let mut v = crate::common::view(431, "needs_person", "Stopped, needs a person", json!([]));
    v["state"]["says"] = json!(7);
    w.industry.set(Ask::Ticket(431), v);
    let view = w
        .call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    assert_eq!(
        (view.status, view.body["error"].as_str()),
        (
            502,
            Some("Obeya cannot reach the factory's records just now. Try again soon.")
        ),
        "{}",
        view.text
    );
}

#[tokio::test]
async fn a_frozen_ticket_is_not_held_and_its_comments_wait() {
    let (w, c) = signed_in().await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/440/act"),
            Some(json!({"kind": "hold", "reason": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    assert!(r.body["error"].as_str().unwrap().contains("frozen"));
    assert!(w.industry.calls(&Ask::Press(440)).is_empty());
    // Its place is still the person's to choose (D5): the move goes to industry.
    w.call(
        Method::POST,
        &format!("{F}/releases/move"),
        Some(json!({"pin": {"issue": 440}, "to": "next", "at": 0})),
        Some(&c),
    )
    .await;
    assert_eq!(
        w.industry.calls(&Ask::Move)[0].sent,
        Sent::Move(MoveAsk {
            pin: AsCame::of(json!({"issue": 440})),
            to: Place::Slot(Slot::Next),
            at: Some(0),
            basis: None,
        })
    );
    w.model.says("It is being built.");
    let r = w
        .call(Method::GET, &format!("{F}/t/440"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    w.model.push(calls("", &[("keep_for_later", json!({}))]));
    w.model
        .says(&obeya_core::decide::frozen::kept_said(440, "running"));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "Keep the footer small", "files": [], "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202);
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    // A turn runs at once (D6): the helper keeps the change for later.
    assert_eq!(lines[1]["queued"], "waiting");
    assert_eq!(lines[2]["who"], "helper");
    assert!(
        lines[2]["text"]
            .as_str()
            .unwrap()
            .starts_with("Kept. #440 is being built")
    );
    assert!(
        !lines.iter().any(|l| l["who"] == "note"),
        "no note says it was saved"
    );
    assert_eq!(lines.len(), 3);
    // The work is done: one turn answers the kept comments.
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 440 {
            row["state"]["kind"] = json!("in_review");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.model
        .says("What you asked while it was frozen: the footer stays small.");
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    assert_eq!(lines[1]["queued"], "answered");
    let status = lines.iter().find(|l| l["who"] == "status").unwrap();
    assert_eq!(status["status"]["toName"], "Review");
    assert!(
        lines.last().unwrap()["text"]
            .as_str()
            .unwrap()
            .starts_with("What you asked while it was frozen")
    );
    let asked = w.model.asked.lock().unwrap();
    let last = asked.last().unwrap().last().unwrap().text().to_owned();
    assert!(last.contains("Keep the footer small"));
}

#[tokio::test]
async fn a_draft_is_filed_with_the_ticked_sub_tickets() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.push(calls(
        "It is split into three.",
        &[(
            "draft_ticket",
            json!({
        "kind": "idea", "title": "Search box", "body": "Find tickets.",
        "subs": [{"title": "Box", "body": "## What\n\nIt.\n\n## Done when\n\n- It works."}, {"title": "Index", "body": "## What\n\nIt.\n\n## Done when\n\n- It works."}, {"title": "Rank", "body": "## What\n\nIt.\n\n## Done when\n\n- It works."}]}),
        )],
    ));
    w.model.says("It is split into three.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "A search box", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "open");
    let card = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["draft"].is_object())
        .unwrap()
        .clone();
    assert_eq!(card["draft"]["subs"].as_array().unwrap().len(), 3);
    let r = w
        .call(
            Method::PATCH,
            &format!("{F}/chats/{cid}/draft"),
            Some(json!({"subs": [true, false, true], "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["draft"]["subs"][1]["on"], false);
    w.industry.set(Ask::File, json!({"number": 442, "url": "u",
        "subs": [{"number": 443, "url": "u"}, {"number": 444, "url": "u"}], "epic": null, "release": {"slot": "backlog", "title": "0.11 Kirkas Kettu"}}));
    let v = r.body["version"].as_u64().unwrap();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["number"], 442);
    assert_eq!(r.body["subs"], json!([443, 444]));
    let filed = w.industry.calls(&Ask::File);
    let Sent::File(f) = &filed[0].sent else {
        panic!("a filing: {:?}", filed[0].sent)
    };
    assert_eq!(f.subs.len(), 2);
    assert_eq!(f.kind, "idea");
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let texts: Vec<&str> = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap())
        .collect();
    assert!(
        texts.contains(&"@alice filed #442 and 2 sub-tickets (#443, #444)"),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("in the backlog, **0.11 Kirkas Kettu**"))
    );
    assert_eq!(got["chat"]["draft"], "filed");
    assert_eq!(got["chat"]["filed"], 442);
    let again = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(again.status, 409);
}

/// Rule 4, the charter's O1: a kept draft whose row does not parse is kept
/// and says it is unreadable, never a silent empty draft. Its presses and
/// its change answer as they do with no draft; the broken text is never
/// sent; and a draft asked for again replaces the row (OB-73).
#[tokio::test]
async fn a_damaged_draft_is_unreadable_and_answers_as_none() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.push(calls(
        "Here is the draft.",
        &[(
            "draft_ticket",
            json!({"kind": "idea", "title": "Search box", "body": "Find tickets.", "subs": []}),
        )],
    ));
    w.model.says("Here is the draft.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "A search box", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "open");
    let broken = "{ not json";
    w.store.corrupt_draft(&own("alice"), &cid, broken);
    let got = chat(&w, &c, &cid).await;
    assert_eq!(
        got["chat"]["draft"], "unreadable",
        "a damaged draft is never a silent none"
    );
    assert!(
        !got.to_string().contains(broken),
        "the broken text is never sent to the page"
    );
    let v = version(&got);
    let r = w
        .call(
            Method::PATCH,
            &format!("{F}/chats/{cid}/draft"),
            Some(json!({"split": false, "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(r.body["error"], "There is no draft to change in this chat.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(r.body["error"], "There is nothing to file in this chat.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/keep"),
            Some(json!({"version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(r.body["error"], "There is no draft to keep in this chat.");
    // The person asks again: the turn runs without the draft it cannot
    // read, and a draft kept again replaces the unreadable row.
    w.model.push(calls(
        "Here is a new draft.",
        &[(
            "draft_ticket",
            json!({"kind": "idea", "title": "Print button", "body": "Print.", "subs": []}),
        )],
    ));
    w.model.says("Here is a new draft.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Draft it again", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let again = chat(&w, &c, &cid).await;
    assert_eq!(again["chat"]["draft"], "open", "the new draft replaced it");
    let cards: Vec<&Value> = again["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["draft"].is_object())
        .collect();
    assert_eq!(cards.last().unwrap()["draft"]["title"], "Print button");
}

/// Industry filed it, so the person is answered as filed even when Obeya
/// cannot keep the filed mark, the draft line or the note. Each write not
/// kept is said in the log. The draft then shows as unfiled, and a second
/// press sends the same draft id, which industry files once.
#[tokio::test]
async fn a_draft_filed_whose_mark_cannot_be_kept_is_answered_as_filed() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.push(calls(
        "Here is the draft.",
        &[(
            "draft_ticket",
            json!({"kind": "idea", "title": "Search box", "body": "Find tickets."}),
        )],
    ));
    w.model.says("Here is the draft.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "A search box", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "open");
    crate::store::refuse_filed(w.real(), "alice");
    crate::store::refuse_line_data(w.real(), "alice");
    crate::store::refuse_notes(w.real(), "alice");
    w.industry.set(
        Ask::File,
        json!({"number": 442, "url": "u", "subs": [], "epic": null,
               "release": {"slot": "backlog", "title": "0.11 Kirkas Kettu"}}),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["number"], 442);
    w.app.settled().await;
    for what in [
        "filed, but the filed mark was not kept",
        "filed, but the ticket's number was not kept",
        "a change to a line was not kept",
        "filed, but the note that says so was not kept",
    ] {
        let said = w.logged(&format!("chat {cid}: {what}"));
        assert_eq!(said.len(), 1, "{what}: {:?}", w.logged.lock().unwrap());
    }
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "open", "the mark was not kept");
    let again = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(again.status, 200, "{}", again.text);
    let filed = w.industry.calls(&Ask::File);
    assert_eq!(filed.len(), 2);
    let drafts: Vec<&str> = filed
        .iter()
        .map(|f| match &f.sent {
            Sent::File(f) => f.draft.as_str(),
            other => panic!("a filing: {other:?}"),
        })
        .collect();
    assert_eq!(drafts[0], drafts[1], "the same draft id, filed once");
}

/// Presses file and keeps the caller: the request is on its way and the
/// test may cut it off, as a closed connection would.
fn press_file(w: &World, c: &str, cid: &str, version: u64) -> tokio::task::JoinHandle<u16> {
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("{F}/chats/{cid}/draft/file"))
        .header("host", "obeya.example.org")
        .header("origin", crate::common::URL)
        .header("content-type", "application/json")
        .header("cookie", c)
        .body(Full::new(Bytes::from(
            json!({"version": version}).to_string(),
        )))
        .unwrap();
    let app = Arc::clone(&w.app);
    tokio::spawn(async move {
        let r = app.handle(req).await;
        let status = r.status().as_u16();
        let _ = r.into_body().collect().await;
        status
    })
}

/// A draft, open, and Industry set to file it as #442: the shared start of
/// the two #460 tests.
async fn draft_to_file() -> (World, String, String, u64) {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.push(calls(
        "Here is the draft.",
        &[(
            "draft_ticket",
            json!({"kind": "idea", "title": "Search box", "body": "Find tickets."}),
        )],
    ));
    w.model.says("Here is the draft.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "A search box", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "open");
    w.industry.set(
        Ask::File,
        json!({"number": 442, "url": "u", "subs": [], "epic": null,
               "release": {"slot": "backlog", "title": "0.11 Kirkas Kettu"}}),
    );
    let version = version(&got);
    (w, c, cid, version)
}

/// #460: the client goes away after Industry answered. The filing ends
/// whole: the draft reads as filed, and a second press files nothing.
#[tokio::test]
async fn a_filing_cut_off_after_industry_answered_files_the_draft_whole() {
    let (w, c, cid, ver) = draft_to_file().await;
    let held = w.industry.hold_file();
    let press = press_file(&w, &c, &cid, ver);
    crate::gate::until("industry heard the filing", || {
        !w.industry.calls(&Ask::File).is_empty()
    })
    .await;
    press.abort();
    assert!(
        press.await.unwrap_err().is_cancelled(),
        "cut off, not answered"
    );
    held.add_permits(1);
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "filed", "the filing ended whole");
    assert_eq!(got["chat"]["filed"], 442);
    let again = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(again.status, 409, "{}", again.text);
    assert!(again.text.contains("nothing to file"), "{}", again.text);
    assert_eq!(w.industry.calls(&Ask::File).len(), 1, "industry filed once");
}

/// #460: the key is held while a filing runs, with its words, and released
/// when the filing ends, even when the caller went away.
#[tokio::test]
async fn a_filing_key_is_released_when_its_caller_goes_away() {
    let (w, c, cid, ver) = draft_to_file().await;
    let held = w.industry.hold_file();
    let press = press_file(&w, &c, &cid, ver);
    crate::gate::until("industry heard the filing", || {
        !w.industry.calls(&Ask::File).is_empty()
    })
    .await;
    let second = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": ver})),
            Some(&c),
        )
        .await;
    assert_eq!(second.status, 409, "{}", second.text);
    assert!(
        second.text.contains("This draft is being filed."),
        "the words of a filing in flight: {}",
        second.text
    );
    press.abort();
    assert!(
        press.await.unwrap_err().is_cancelled(),
        "cut off, not answered"
    );
    held.add_permits(1);
    w.app.settled().await;
    let third = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": version(&chat(&w, &c, &cid).await)})),
            Some(&c),
        )
        .await;
    assert!(
        !third.text.contains("being filed"),
        "the key was released: {}",
        third.text
    );
    assert_eq!(w.industry.calls(&Ask::File).len(), 1, "industry filed once");
}

/// The window between Industry's answer and the writes. A filing that
/// dies there leaves the draft unfilled and the key guard released:
/// the next press asks Industry again with the same draft id, and the
/// dedup by draft id keeps one filed item. The test drives the fake's
/// semaphore and its window knob: it blocks on neither a clock nor a
/// sleep.
#[tokio::test]
async fn a_filing_that_dies_after_industrys_answer_leaves_the_draft_unfiled() {
    let (w, c, cid, ver) = draft_to_file().await;
    let held = w.industry.hold_file();
    w.industry.file_dies_in_the_window();
    let press = press_file(&w, &c, &cid, ver);
    crate::gate::until("industry heard the filing", || {
        !w.industry.calls(&Ask::File).is_empty()
    })
    .await;
    held.add_permits(1);
    let status = press.await.unwrap();
    assert_eq!(status, 502, "the caller reads the dead filing as down");
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "open", "the draft reads unfilled");
    let again = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": version(&got)})),
            Some(&c),
        )
        .await;
    assert!(
        !again.text.contains("being filed"),
        "the key guard was released: {}",
        again.text
    );
    assert_eq!(again.status, 200, "{}", again.text);
    w.app.settled().await;
    let filed = w.industry.calls(&Ask::File);
    assert_eq!(filed.len(), 2, "the next press asked industry again");
    let drafts: Vec<&str> = filed
        .iter()
        .map(|f| match &f.sent {
            Sent::File(f) => f.draft.as_str(),
            other => panic!("not a filing: {other:?}"),
        })
        .collect();
    assert_eq!(drafts[0], drafts[1], "the same draft id, filed once");
    assert_eq!(
        w.industry.filed_drafts().len(),
        1,
        "the dedup by draft id kept one filed item"
    );
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "filed", "the next press filed it");
    assert_eq!(got["chat"]["filed"], 442);
}

/// A command is said to be shared only once it is: a team's file that
/// takes no command answers the press as failed, with no note.
#[tokio::test]
async fn a_command_the_team_file_cannot_take_is_never_said_shared() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/define standup: Sum up the day.", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    let offer = lines
        .iter()
        .find(|l| l["choices"]["items"][0]["label"] == "Share it with the team")
        .expect("the offer to share");
    crate::store::break_shared_commands(&w.dir.path().join("state"));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": offer["seq"], "choice": "c1", "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 500, "{}", r.text);
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert!(
        !got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["text"] == "@alice shared /standup"),
        "{}",
        got["lines"]
    );
    let mine = w.real().commands(&own("alice"), "acme").unwrap();
    assert!(mine.iter().any(|c| c.name == "standup" && !c.shared));
}

/// A press's debug record (D17) that is not kept is said in the log, and
/// the press is still answered: industry acted on it.
#[tokio::test]
async fn a_press_whose_record_cannot_be_kept_is_logged() {
    let mut debug = crate::common::site();
    debug.obeya.experimental = true;
    let w = World::with_site(debug);
    let c = w.sign_in("alice").await;
    let retry = json!([{"kind": "retry", "text": "Try again", "enabled": true, "why": null}]);
    w.industry.set(
        Ask::Ticket(431),
        crate::common::view(431, "needs_person", "Stopped", retry.clone()),
    );
    w.industry.set(
        Ask::Press(431),
        crate::common::view(431, "needs_person", "Stopped", retry),
    );
    w.model.push(calls(
        "It paused on a check. Trying again is the usual fix.",
        &[("propose_press", json!({"number": 431, "kind": "retry"}))],
    ));
    w.model
        .says("It paused on a check. Trying again is the usual fix.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    w.store.play(StorePlay::Records(StoreFail::Unwritable));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/press"),
            Some(json!({"seq": 1, "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let said = w.logged(&format!(
        "chat {cid}: the record of a press sent was not kept"
    ));
    assert_eq!(said.len(), 1, "{:?}", w.logged.lock().unwrap());
}

#[tokio::test]
async fn sub_tickets_filed_into_an_epic_join_it_with_no_parent() {
    let (w, c) = signed_in().await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.push(calls(
        "It is split into two.",
        &[(
            "draft_ticket",
            json!({
        "kind": "idea", "title": "Limits per key", "body": "Limit each key.", "epic": 415,
        "subs": [{"title": "Count", "body": "## What\n\nIt.\n\n## Done when\n\n- It works."}, {"title": "Answer", "body": "## What\n\nIt.\n\n## Done when\n\n- It works."}]}),
        )],
    ));
    w.model.says("It is split into two.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Limits per key", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    w.industry.set(
        Ask::File,
        json!({"number": 415, "url": "u",
        "subs": [{"number": 446, "url": "u"}, {"number": 447, "url": "u"}], "epic": 415,
        "release": {"slot": "current", "title": "0.9 Ripeä Ilves"}}),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["epic"], 415);
    let filed = w.industry.calls(&Ask::File);
    let Sent::File(f) = &filed[0].sent else {
        panic!("a filing: {:?}", filed[0].sent)
    };
    assert_eq!(f.epic, Some(415));
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let lines = got["lines"].as_array().unwrap();
    let texts: Vec<&str> = lines.iter().map(|l| l["text"].as_str().unwrap()).collect();
    assert!(
        texts.contains(&"@alice filed 2 sub-tickets of epic #415 (#446, #447)"),
        "{texts:?}"
    );
    assert!(texts.contains(
        &"Filed as **#446** and **#447**. They are taken in order. Ask for a blueprint?"
    ));
    assert!(texts.iter().any(|t| t.starts_with(
        "They are part of epic **#415 Rate limits on the ticket API**, in **0.9 Ripeä Ilves**."
    )));
    assert!(!got.to_string().contains("in the backlog"));
    // The chat is about the epic now: its `filed` is the epic, joined.
    assert_eq!(got["chat"]["filed"], 415);
    assert_eq!(got["chat"]["joined"], true);
    // The plan is asked for on the first new sub-ticket, not on the epic.
    let at = lines.iter().position(|l| !l["choices"].is_null()).unwrap();
    w.industry.set(Ask::Press(446), json!({}));
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/choose"),
        Some(json!({"seq": lines[at]["seq"], "choice": "c1", "version": version(&got)})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    assert_eq!(w.industry.calls(&Ask::Press(446)).len(), 1);
    assert!(w.industry.calls(&Ask::Press(415)).is_empty());
}

#[tokio::test]
async fn five_pins_at_most() {
    let (w, c) = signed_in().await;
    let mut cids = Vec::new();
    for _ in 0..6 {
        let (cid, v) = new_chat(&w, &c).await;
        w.model.says("ok");
        w.call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "words here", "files": [], "version": v})),
            Some(&c),
        )
        .await;
        w.app.settled().await;
        cids.push(cid);
    }
    for cid in &cids[..5] {
        let r = w
            .call(
                Method::POST,
                &format!("{F}/chats/{cid}/pin"),
                Some(json!({"on": true})),
                Some(&c),
            )
            .await;
        assert_eq!(r.status, 200);
    }
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{}/pin", cids[5]),
            Some(json!({"on": true})),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str().unwrap()),
        (409, "Five chats are pinned. Unpin one first.")
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{}/pin", cids[0]),
            Some(json!({"on": false})),
            Some(&c),
        )
        .await;
    assert_eq!(r.body["pins"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn the_message_limit_says_which() {
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    for i in 0..31 {
        let v = chat(&w, &c, &cid).await["chat"]["version"].clone();
        w.model.says("ok");
        let r = w
            .call(
                Method::POST,
                &format!("{F}/chats/{cid}/say"),
                Some(json!({"text": format!("m{i}"), "files": [], "version": v})),
                Some(&c),
            )
            .await;
        w.app.settled().await;
        if i < 30 {
            assert_eq!(r.status, 202, "{i}: {}", r.text);
        } else {
            assert_eq!(r.status, 429);
            assert_eq!(r.body["limit"], "messages_per_10_minutes");
        }
    }
}

#[tokio::test]
async fn a_message_that_cannot_be_counted_is_not_sent() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    // The person's store takes everything but a use.
    crate::store::refuse_uses(w.real(), "alice");
    w.model.says("It should not be asked.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "uncounted words", "files": [], "version": v})),
            Some(&c),
        )
        .await;
    w.app.settled().await;
    assert_eq!(r.status, 500, "{}", r.text);
    assert_eq!(
        r.body["error"],
        "Something went wrong on Obeya's side. Try again soon."
    );
    let got = chat(&w, &c, &cid).await;
    assert!(!got.to_string().contains("uncounted words"), "{got}");
    assert!(!got.to_string().contains("should not be asked"), "{got}");
}

#[tokio::test]
async fn a_shared_command_that_cannot_be_read_is_not_called_missing() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    crate::store::break_shared_commands(&w.dir.path().join("state"));
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/weekly", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert!(
        got.to_string()
            .contains("The shared commands cannot be read just now. Try again soon."),
        "{got}"
    );
    assert!(!got.to_string().contains("There is no command"), "{got}");
}

/// A shared command list the store fails to read, by `fail`, is said so.
async fn shared_commands_fail_as(fail: StoreFail) {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.store.play(StorePlay::Shared(fail));
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/weekly", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert!(
        got.to_string()
            .contains("The shared commands cannot be read just now. Try again soon."),
        "{got}"
    );
    assert!(!got.to_string().contains("There is no command"), "{got}");
}

#[tokio::test]
async fn a_busy_shared_store_is_said_so() {
    shared_commands_fail_as(StoreFail::Busy).await;
}

#[tokio::test]
async fn a_corrupt_shared_store_is_said_so() {
    shared_commands_fail_as(StoreFail::Corrupt).await;
}

#[tokio::test]
async fn an_unreadable_shared_store_is_said_so() {
    shared_commands_fail_as(StoreFail::Unreadable).await;
}

#[tokio::test]
async fn a_person_store_that_cannot_be_opened_is_never_an_empty_chat() {
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    w.store.play(StorePlay::Person(StoreFail::Corrupt));
    let r = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&c))
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
}

#[tokio::test]
async fn a_line_asked_by_seq_zero_answers_none_never_the_first_line() {
    // The file numbers lines from 1 (`WHERE seq = ?2`), so seq 0 is no
    // line at all; the fake answers it the same, over the same port
    // (OB-77f review). The press-line route takes seq from the body.
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    w.store
        .append(
            &own("alice"),
            &cid,
            1,
            Speaker::Person,
            "Hello",
            LineData::default(),
        )
        .unwrap();
    assert!(w.store.line(&own("alice"), &cid, 1).unwrap().is_some());
    assert_eq!(w.store.line(&own("alice"), &cid, 0).unwrap(), None);
}

#[tokio::test]
async fn the_state_with_the_store_unopenable_is_refused_not_empty() {
    // Fail closed (hard rule 4), the ledger parts: with the person's
    // store unopenable the state is refused as it always was, never
    // answered with empty anchors, empty recents and the tour offered.
    let (w, c) = signed_in().await;
    w.store.play(StorePlay::Person(StoreFail::Corrupt));
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
}

#[tokio::test]
async fn anchors_kept_in_an_unopenable_store_are_said_so() {
    // Fail closed (hard rule 4): anchors that cannot be kept are refused,
    // never answered as kept.
    let (w, c) = signed_in().await;
    w.store.play(StorePlay::Person(StoreFail::Corrupt));
    let r = w
        .call(
            Method::PUT,
            &format!("{F}/anchors"),
            Some(json!({"tasks": true, "milestones": true})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
}

#[tokio::test]
async fn a_tour_mark_kept_in_an_unopenable_store_is_said_so() {
    // Fail closed (hard rule 4): the tour mark that cannot be kept is
    // refused, so a person is never told it was offered when it was not.
    let (w, c) = signed_in().await;
    w.store.play(StorePlay::Person(StoreFail::Corrupt));
    let r = w
        .call(Method::POST, &format!("{F}/toured"), None, Some(&c))
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
}

#[tokio::test]
async fn a_command_read_from_an_unopenable_store_is_refused_not_none() {
    // Fail closed (hard rule 4): making a command reads the person's own
    // ones first. An unopenable store refuses the press; it never reads
    // as no command of that name, which would save a duplicate.
    let (w, c) = signed_in().await;
    w.store.play(StorePlay::Person(StoreFail::Corrupt));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/commands"),
            Some(json!({"name": "weekly", "text": "Sum it up"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
}

#[tokio::test]
async fn a_debug_output_from_an_unopenable_store_is_refused_not_empty() {
    // Fail closed (hard rule 4), the lines path: the debug output (D17)
    // reads the viewer's chats, their lines and their records. With the
    // person's store unopenable the output is refused, never drawn as a
    // chat log that only holds what the flow gives.
    let mut debug = crate::common::site();
    debug.obeya.experimental = true;
    let w = World::with_site(debug);
    let c = w.sign_in("alice").await;
    w.model.says("It waits for a person.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    w.industry.set(
        Ask::Flow(431),
        json!({"api": 1, "issue": 431, "events": [], "capped": false, "unread": []}),
    );
    let got = chat(&w, &c, &cid).await;
    assert!(
        got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["who"] == "helper"),
        "{got}"
    );
    w.store.play(StorePlay::Person(StoreFail::Corrupt));
    let r = w
        .call(Method::GET, &format!("{F}/t/431/debug"), None, Some(&c))
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
}

#[tokio::test]
async fn a_debug_output_longer_than_one_answer_is_cut_to_fit_and_can_be_filed() {
    // The relay passes on at most 1 MiB of an answer, and an answer past
    // it ends as a failed call. A debug output may be longer than that:
    // each form is its own answer, cut at a line to fit, and says so.
    // What the room is shown of it can be filed whole.
    let mut debug = crate::common::site();
    debug.obeya.experimental = true;
    let w = World::with_site(debug);
    let c = w.sign_in("alice").await;
    let events: Vec<Value> = (0..400)
        .map(|i| {
            let body: Vec<String> = (0..80).map(|l| format!("{i}.{l} {}", "y".repeat(90))).collect();
            json!({"at": "2026-11-20T10:02:00Z", "who": "jules", "kind": "comment", "id": 1000 + i,
                   "url": format!("https://github.example/acme/acme-web/issues/431#issuecomment-{i}"),
                   "body": body.join("\n"), "by_bot": false})
        })
        .collect();
    w.industry.set(
        Ask::Flow(431),
        json!({"api": 1, "issue": 431, "events": events, "capped": false, "unread": []}),
    );
    let max = obeya_core::decide::limits::ANSWER_BYTES;
    let mut shown = String::new();
    for form in ["text", "flow", "markdown", "jsonl"] {
        let r = w
            .call(
                Method::GET,
                &format!("{F}/t/431/debug?form={form}"),
                None,
                Some(&c),
            )
            .await;
        assert_eq!(
            r.status,
            200,
            "{form}: {}",
            &r.text[..r.text.len().min(300)]
        );
        assert!(r.text.len() <= max, "{form}: {} bytes", r.text.len());
        assert!(
            r.text.len() > max - (64 << 10),
            "{form} keeps what fits: {}",
            r.text.len()
        );
        assert_eq!(r.body["capped"], json!(true), "{form}");
        let out = r.body[form].as_str().unwrap();
        for other in ["text", "flow", "markdown", "jsonl"]
            .iter()
            .filter(|o| **o != form)
        {
            assert!(r.body.get(*other).is_none(), "{form} answers {other} too");
        }
        if form == "jsonl" {
            assert!(out.ends_with('\n'));
            for line in out.lines() {
                serde_json::from_str::<Value>(line).expect("each line kept whole");
            }
        } else {
            assert!(
                out.ends_with(
                    "\n[The rest is left out: the output is longer than one answer holds.]\n"
                ),
                "{form}"
            );
        }
        if form == "text" {
            assert!(out.starts_with("Debug output of "), "{}", &out[..80]);
            shown = out.to_owned();
        }
    }
    // The form named by none is the text, and a form not known is refused.
    let r = w
        .call(Method::GET, &format!("{F}/t/431/debug"), None, Some(&c))
        .await;
    assert_eq!(r.body["text"].as_str(), Some(shown.as_str()));
    let r = w
        .call(
            Method::GET,
            &format!("{F}/t/431/debug?form=html"),
            None,
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 400, "{}", r.body);
    // An output that fits is whole, and not capped.
    w.industry.set(
        Ask::Flow(431),
        json!({"api": 1, "issue": 431, "events": [], "capped": false, "unread": []}),
    );
    let r = w
        .call(
            Method::GET,
            &format!("{F}/t/431/debug?form=flow"),
            None,
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, &r.body["capped"]),
        (200, &json!(false)),
        "{}",
        r.body
    );
    // What the room was shown is not too long to file.
    let ask = json!({"title": "T", "expected": "E", "instead": "", "body": shown});
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/431/report"),
            Some(ask),
            Some(&c),
        )
        .await;
    assert_eq!(
        w.industry.calls(&Ask::Report).len(),
        1,
        "{} {}",
        r.status,
        r.body
    );
}

#[tokio::test]
async fn a_search_with_the_store_unopenable_is_never_nothing_found() {
    // Fail closed (hard rule 4): with the person's store unopenable and a
    // words search that finds nothing in memory, the search says it cannot
    // be read, it does not answer an empty list as if nothing matched.
    let (w, _c) = signed_in().await;
    w.store.play(StorePlay::Person(StoreFail::Corrupt));
    assert!(
        w.app
            .search_messages(&own("alice"), "acme", "purple marmalade Tuesday", 10)
            .is_none()
    );
}

#[tokio::test]
async fn a_chat_that_cannot_be_read_is_never_a_chat_not_here() {
    let (w, c) = signed_in_real().await;
    let (cid, _) = new_chat(&w, &c).await;
    w.app.settled().await;
    crate::store::garble_chat(w.real(), "alice", &cid);
    let r = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&c))
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
}

#[tokio::test]
async fn lines_that_cannot_be_read_are_never_an_empty_chat() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.says("It is on track.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Is dark mode on track", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    crate::store::garble_lines(w.real(), "alice", &cid);
    let r = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&c))
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
}

#[tokio::test]
async fn a_ticket_chat_that_cannot_be_read_is_not_made_again() {
    let (w, c) = signed_in_real().await;
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let stores = w.real();
    let kept = crate::store::chats_kept(stores, "alice");
    crate::store::garble_chat(stores, "alice", &cid);
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    assert_eq!(r.status, 500, "{}", r.body);
    w.app.settled().await;
    assert_eq!(crate::store::chats_kept(stores, "alice"), kept);
}

#[tokio::test]
async fn commands_are_made_shared_and_removed() {
    let (w, c) = signed_in().await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/commands"),
            Some(json!({"name": "new", "text": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/commands"),
            Some(json!({"name": "weekly", "text": "Sum it up", "shared": true})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 201);
    assert_eq!(r.body["command"]["by"], "alice");
    let bob = w.sign_in("bob").await;
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&bob))
        .await;
    let shared: Vec<&Value> = state.body["commands"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["name"] == "weekly")
        .collect();
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0]["by"], "alice");
    let r = w
        .call(
            Method::PATCH,
            &format!("{F}/commands/weekly"),
            Some(json!({"shared": false})),
            Some(&c),
        )
        .await;
    assert_eq!(r.body["command"]["shared"], false);
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&bob))
        .await;
    assert!(
        !state.body["commands"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == "weekly")
    );
    assert_eq!(
        w.call(
            Method::DELETE,
            &format!("{F}/commands/weekly"),
            None,
            Some(&c)
        )
        .await
        .body["removed"],
        true
    );
    assert_eq!(
        w.call(
            Method::DELETE,
            &format!("{F}/commands/weekly"),
            None,
            Some(&c)
        )
        .await
        .status,
        404
    );
}

#[tokio::test]
async fn define_in_a_chat_saves_a_command() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/define weekly: Summarise the week", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert!(
        got["lines"][1]["text"]
            .as_str()
            .unwrap()
            .contains("Saved **/weekly**")
    );
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    let cmd = state.body["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "weekly")
        .unwrap()
        .clone();
    assert_eq!(cmd["cid"], cid.as_str());
    assert!(got["chat"]["title"].is_null());
}

#[tokio::test]
async fn status_tells_how_the_next_release_stands() {
    // Next is the release worked toward; current only takes patches.
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    let got = status_said(&w, &c, &cid, u64::from(v)).await;
    assert_eq!(
        got["lines"][1]["text"],
        "**0.10 Utelias Saukko**: 0 of 1 tickets finished. Urgent: #431."
    );
}

/// A ticket industry could not read is neither finished nor urgent as it
/// was last read: status says it cannot be read, with those the answer left
/// out (OB-66).
#[tokio::test]
async fn status_counts_no_ticket_industry_could_not_read() {
    let (w, c) = signed_in().await;
    let mut r = crate::common::releases();
    let t = &mut r["slots"][1]["units"][0]["tickets"][0];
    t["stage"] = json!("finished");
    t["unread"] = json!(true);
    r["left_out"] = json!([{"issue": 455, "why": "more than the read takes"}]);
    w.industry.set(Ask::Releases, r);
    let (cid, v) = new_chat(&w, &c).await;
    let got = status_said(&w, &c, &cid, u64::from(v)).await;
    assert_eq!(
        got["lines"][1]["text"],
        "**0.10 Utelias Saukko**: 0 of 1 tickets finished. 2 tickets cannot be read now."
    );
}

/// `/status` said in chat `cid` at `version`; the chat after it.
async fn status_said(w: &World, c: &str, cid: &str, version: u64) -> Value {
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/status", "files": [], "version": version})),
        Some(c),
    )
    .await;
    w.app.settled().await;
    chat(w, c, cid).await
}

/// A refused read of the releases is said as unread: the board the status
/// line told before is not told again, and no board is guessed from the
/// refusal (the owner's answer A10, hard rule 4).
#[tokio::test]
async fn status_reads_no_board_from_a_refusal() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    let got = status_said(&w, &c, &cid, u64::from(v)).await;
    assert_eq!(
        got["lines"][1]["text"],
        "**0.10 Utelias Saukko**: 0 of 1 tickets finished. Urgent: #431."
    );
    w.industry.fail(
        Ask::Releases,
        Refusal::new(Why::Conflict, Some("The releases changed.")),
    );
    let got = status_said(&w, &c, &cid, version(&got)).await;
    let lines = got["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 4, "{got}");
    assert_eq!(
        lines[3]["text"],
        "How the next release stands could not be read just now."
    );
}

#[tokio::test]
async fn a_comment_on_an_open_ask_is_held_back() {
    let (w, c) = signed_in().await;
    w.industry.ask_waits(418,
        json!({"title": "The millwright waits for an answer here. This comment will be taken as your answer.", "ask": {"question": "Per account?", "options": ["Yes", "No"]}}));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/418/comment"),
            Some(json!({"text": "per account", "answers_ask": false})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["ask"]["options"], json!(["Yes", "No"]));
    assert!(
        r.body["error"]
            .as_str()
            .unwrap()
            .starts_with("The millwright waits for an answer here.")
    );
    w.industry
        .set(Ask::Comment(418), json!({"url": "https://t/418#c"}));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/418/comment"),
            Some(json!({"text": "per account", "answers_ask": true})),
            Some(&c),
        )
        .await;
    assert_eq!(r.body["url"], "https://t/418#c");
    let sent = w.industry.calls(&Ask::Comment(418));
    assert_eq!(
        sent[1].sent,
        Sent::Comment(CommentAsk {
            text: "per account".to_owned(),
            answers_ask: true,
            key: None,
        })
    );
}

#[tokio::test]
async fn a_comment_industry_does_not_take_says_why_and_is_not_industry_down() {
    let (w, c) = signed_in().await;
    w.industry.fail(
        Ask::Comment(418),
        Refusal::new(Why::Invalid, Some("That is too long for one comment.")),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/418/comment"),
            Some(json!({"text": "per account", "answers_ask": false})),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str().unwrap()),
        (409, "That is too long for one comment.")
    );
    w.industry.fail(
        Ask::Comment(418),
        Refusal::new(Why::Missing, Some("There is nothing here by that name.")),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/418/comment"),
            Some(json!({"text": "per account", "answers_ask": false})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 404);
    // Too big for industry's request is refused here, before it is sent.
    let calls = w.industry.calls(&Ask::Comment(418)).len();
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/418/comment"),
            Some(json!({"text": "\"".repeat(31_000), "answers_ask": false})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 400);
    assert_eq!(w.industry.calls(&Ask::Comment(418)).len(), calls);
}

#[tokio::test]
async fn releases_pass_through_with_industrys_reasons() {
    let (w, c) = signed_in().await;
    w.industry.set(
        Ask::Releases,
        json!({"error": "The releases are not made yet."}),
    );
    let r = w
        .call(Method::GET, &format!("{F}/releases"), None, Some(&c))
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str().unwrap()),
        (200, "The releases are not made yet.")
    );
    w.industry.fail(
        Ask::Apply,
        Refusal::new(
            Why::Conflict,
            Some("The releases changed since the plan. Propose it again."),
        ),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/releases/apply"),
            Some(json!({"basis": "x"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["stale"], true);
    assert_eq!(
        w.industry.calls(&Ask::Apply)[0].sent,
        Sent::Apply(ApplyAsk {
            basis: AsCame::of(json!("x"))
        })
    );
}

#[tokio::test]
async fn the_bridge_needs_industrys_key() {
    let w = World::new();
    let r = w.call(Method::GET, "/bridge/acme.json", None, None).await;
    assert_eq!(r.status, 401);
    let get = |key: &'static str, f: &'static str| {
        let app = std::sync::Arc::clone(&w.app);
        async move {
            let req = hyper::Request::builder()
                .uri(format!("/bridge/{f}.json"))
                .header("x-industry-annex-key", key)
                .body(http_body_util::Full::new(bytes::Bytes::new()))
                .unwrap();
            app.handle(req).await
        }
    };
    assert_eq!(get("wrong", "acme").await.status(), 401);
    assert_eq!(get(KEY, "nope").await.status(), 404);
    // The key in industry 2.0's header is no key: industry asks with the
    // annex key header alone.
    let old = hyper::Request::builder()
        .uri("/bridge/acme.json")
        .header("x-industry-obeya", KEY)
        .body(http_body_util::Full::new(bytes::Bytes::new()))
        .unwrap();
    assert_eq!(
        std::sync::Arc::clone(&w.app).handle(old).await.status(),
        401
    );
    let r = get(KEY, "acme").await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["cache-control"], "no-store");
}

#[tokio::test]
async fn the_bridge_leaves_out_notes_nobody_has_read_lately() {
    use http_body_util::BodyExt as _;
    let (w, c) = signed_in().await;
    let notes = || {
        let app = std::sync::Arc::clone(&w.app);
        async move {
            let req = hyper::Request::builder()
                .uri("/bridge/acme.json")
                .header("x-industry-annex-key", KEY)
                .body(http_body_util::Full::new(bytes::Bytes::new()))
                .unwrap();
            let r = app.handle(req).await;
            let b = r.into_body().collect().await.unwrap().to_bytes();
            let v: Value = serde_json::from_slice(&b).unwrap();
            v["ticketNotes"].as_array().unwrap().len()
        }
    };
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    assert_eq!(notes().await, 2);
    // Nobody has the factory open and nothing read it again: the notes
    // could be out of date, so none is shown.
    w.clock.fetch_add(
        obeya_core::bridge::NOTES_FRESH_MS + 1,
        std::sync::atomic::Ordering::SeqCst,
    );
    assert_eq!(notes().await, 0);
    // A page open on the factory keeps them read on every change.
    let _page = w.app.hub.listen_factory("acme");
    assert_eq!(notes().await, 2);
}

#[test]
fn notes_are_fresh_while_watched_or_lately_read() {
    use obeya_core::bridge::{NOTES_FRESH_MS, notes_fresh};
    assert!(notes_fresh(0, false));
    assert!(notes_fresh(NOTES_FRESH_MS, false));
    assert!(!notes_fresh(NOTES_FRESH_MS + 1, false));
    assert!(!notes_fresh(-1, false));
    assert!(notes_fresh(NOTES_FRESH_MS * 100, true));
}

#[tokio::test]
async fn the_live_stream_says_hello_first() {
    use http_body_util::BodyExt as _;
    let (w, c) = signed_in().await;
    let req = hyper::Request::builder()
        .uri(format!("{F}/live"))
        .header("cookie", &c)
        .body(http_body_util::Full::new(bytes::Bytes::new()))
        .unwrap();
    let r = std::sync::Arc::clone(&w.app).handle(req).await;
    assert_eq!(r.headers()["content-type"], "text/event-stream");
    let mut body = r.into_body();
    let mut frames = crate::common::Frames::default();
    let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
    let hello = frames.read(&first);
    assert_eq!(hello.len(), 1, "{hello:?}");
    assert_eq!(hello[0].event, "hello");
    assert_eq!(hello[0].data["kind"], "hello");
    // A line in one of the person's chats comes over it.
    let (cid, v) = new_chat(&w, &c).await;
    w.model.says("Hello there.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "hi", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    let mut kinds = Vec::new();
    while kinds.len() < 12 {
        let Ok(Some(Ok(frame))) =
            tokio::time::timeout(std::time::Duration::from_secs(2), body.frame()).await
        else {
            break;
        };
        if let Ok(d) = frame.into_data() {
            for e in frames.read(&d) {
                // The data keeps its kind, the event's name.
                assert_eq!(e.data["kind"], e.event.as_str(), "{e:?}");
                kinds.push(e.event);
            }
        }
        if kinds.iter().any(|k| k == "done") {
            break;
        }
    }
    assert!(
        kinds.contains(&"line".to_owned()) && kinds.contains(&"done".to_owned()),
        "{kinds:?}"
    );
}

#[tokio::test]
async fn a_status_line_reaches_the_chats_about_a_ticket() {
    let (w, c) = signed_in().await;
    w.model.says("It waits for a person.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/read"),
        Some(json!({})),
        Some(&c),
    )
    .await;
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 431 {
            row["state"]["kind"] = json!("running");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let got = chat(&w, &c, &cid).await;
    let line = got["lines"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(line["who"], "status");
    assert_eq!(
        line["text"],
        "The blueprint for #431 is agreed, and building has started."
    );
    assert_eq!(line["status"]["by"], "factory");
    assert_eq!(line["status"]["from"], "stop");
    assert_eq!(got["chat"]["unread"], "Production");
}

#[test]
fn who_is_asking_prints_no_session() {
    let who = obeya::web::Who {
        owner: own("alice"),
        id: "cookie-session-id".into(),
        industry: "industry-session-id".into(),
    };
    let shown = format!("{who:?}");
    assert!(shown.contains("alice"), "{shown}");
    assert!(!shown.contains("session-id"), "{shown}");
}

#[test]
fn an_open_stream_does_not_keep_a_session_alive() {
    use obeya::session::{IDLE_MS, Sessions};
    let s = Sessions::default();
    let id = s
        .start(&obeya::random::System, &own("alice"), "frame", 0)
        .unwrap();
    assert!(s.alive(&id, IDLE_MS - 1));
    // Asking whether it is alive did not move its idle clock on.
    assert!(!s.alive(&id, IDLE_MS));
    assert!(s.get(&id, IDLE_MS - 1).is_none());
}

#[tokio::test]
async fn a_stream_says_nothing_more_once_its_session_ends() {
    use http_body_util::BodyExt as _;
    let (w, c) = signed_in().await;
    let req = hyper::Request::builder()
        .uri(format!("{F}/live"))
        .header("cookie", &c)
        .body(http_body_util::Full::new(bytes::Bytes::new()))
        .unwrap();
    let mut body = std::sync::Arc::clone(&w.app).handle(req).await.into_body();
    let mut frames = crate::common::Frames::default();
    let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
    assert_eq!(frames.read(&first)[0].event, "hello");
    let r = w
        .call(Method::POST, "/api/signout", Some(json!({})), Some(&c))
        .await;
    assert_eq!(r.status, 200);
    w.app.hub.to_person(
        &own("alice"),
        "acme",
        obeya::live::News::LineAdded {
            cid: "k7m2q9x4a".to_owned(),
            line: Box::new(Line {
                seq: 1,
                at: 0,
                who: Speaker::Helper,
                text: "private words".to_owned(),
                data: LineData::default(),
            }),
        },
    );
    let mut said = String::new();
    let mut events = Vec::new();
    while let Ok(Some(Ok(frame))) =
        tokio::time::timeout(std::time::Duration::from_secs(2), body.frame()).await
    {
        if let Ok(d) = frame.into_data() {
            said.push_str(&String::from_utf8_lossy(&d));
            events.extend(frames.read(&d).into_iter().map(|e| e.event));
        }
    }
    assert!(!said.contains("private words"), "{said}");
    assert_eq!(events, ["signed_out"], "{said}");
}

/// A live stream of `w`'s factory acme, and the one reader of its events,
/// so what one chunk leaves unfinished the next one ends.
pub(crate) struct Live {
    body: obeya::web::Out,
    frames: crate::common::Frames,
}

/// A live stream of `w`'s factory acme for cookie `c`, past its hello.
pub(crate) async fn stream(w: &World, c: &str) -> Live {
    let mut live = connect(w, c).await;
    hello(&mut live).await;
    live
}

/// A live stream of `w`'s factory acme for cookie `c`, its hello not read.
pub(crate) async fn connect(w: &World, c: &str) -> Live {
    let req = hyper::Request::builder()
        .uri(format!("{F}/live"))
        .header("cookie", c)
        .body(http_body_util::Full::new(bytes::Bytes::new()))
        .unwrap();
    let r = std::sync::Arc::clone(&w.app).handle(req).await;
    assert_eq!(r.status(), 200);
    Live {
        body: r.into_body(),
        frames: crate::common::Frames::default(),
    }
}

/// Reads the hello, which a live stream says first.
pub(crate) async fn hello(live: &mut Live) {
    use http_body_util::BodyExt as _;
    let first = live
        .body
        .frame()
        .await
        .unwrap()
        .unwrap()
        .into_data()
        .unwrap();
    let hello = live.frames.read(&first);
    assert_eq!(hello.len(), 1, "{hello:?}");
    assert_eq!(hello[0].event, "hello");
}

/// The events the stream says until it ends or is quiet for a second; and
/// whether it ended.
pub(crate) async fn heard(live: &mut Live) -> (Vec<crate::common::Heard>, bool) {
    use http_body_util::BodyExt as _;
    let mut said = Vec::new();
    loop {
        match tokio::time::timeout(std::time::Duration::from_secs(1), live.body.frame()).await {
            Ok(Some(Ok(frame))) => {
                if let Ok(d) = frame.into_data() {
                    said.extend(live.frames.read(&d));
                }
            }
            Ok(_) => return (said, true),
            Err(_) => return (said, false),
        }
    }
}

/// Whether `said` has the event `event` about ticket `n`.
fn about(said: &[crate::common::Heard], event: &str, n: u64) -> bool {
    said.iter().any(|e| e.event == event && e.data["n"] == n)
}

#[tokio::test]
async fn a_stream_says_nothing_more_of_a_factory_once_industry_refuses_a_read() {
    let (w, c) = signed_in().await;
    let mut body = stream(&w, &c).await;
    w.app
        .hub
        .to_factory("acme", obeya::live::News::TicketChanged { n: 901 });
    let (said, ended) = heard(&mut body).await;
    assert!(about(&said, "ticket", 901) && !ended, "{said:?}");
    // The tracker hides the repository from alice now: industry refuses
    // her a read of the factory on the next thing she opens.
    w.industry.fail(Ask::Ticket(431), Down::NotReader);
    let r = w
        .call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    assert_ne!(r.status, 200, "{}", r.text);
    w.app
        .hub
        .to_factory("acme", obeya::live::News::TicketChanged { n: 902 });
    let (said, ended) = heard(&mut body).await;
    assert!(!said.iter().any(|e| e.data["n"] == 902), "{said:?}");
    assert!(ended, "{said:?}");
}

#[tokio::test]
async fn a_stream_ends_once_industry_says_the_person_may_not_read() {
    let (w, c) = signed_in().await;
    let mut body = stream(&w, &c).await;
    // A minute on, what industry said is asked again, and it says no.
    w.clock.fetch_add(
        obeya::session::WHO_MS + 1,
        std::sync::atomic::Ordering::SeqCst,
    );
    w.industry.hidden("acme");
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(r.status, 403, "{}", r.text);
    w.app
        .hub
        .to_factory("acme", obeya::live::News::TicketChanged { n: 902 });
    let (said, ended) = heard(&mut body).await;
    assert!(!said.iter().any(|e| e.data["n"] == 902), "{said:?}");
    assert!(ended, "{said:?}");
    // Industry out of reach after does not let the old answer back in.
    w.industry.fail(Ask::Me, Down::Unreachable);
    w.industry.fail(Ask::Access, Down::Unreachable);
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_ne!(r.status, 200, "{}", r.text);
}

/// Industry's sync pass sends the hints of the queue, the tickets and the
/// releases, never one of a ticket. The tickets hint alone must tell an
/// open view that its ticket changed.
#[tokio::test]
async fn a_tickets_hint_tells_the_view_of_a_ticket_whose_row_changed() {
    use obeya_core::answers::Hint;
    let (w, c) = signed_in().await;
    let mut body = stream(&w, &c).await;
    while w.industry.streams.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    // The first read keeps the list; nothing has changed yet.
    w.industry.hint(Hint::Tickets).await;
    let (said, _) = heard(&mut body).await;
    assert!(!said.iter().any(|e| e.event == "ticket"), "{said:?}");
    // #440 moves, #457 only gets a new title, which its view shows too.
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 440 {
            row["state"]["kind"] = json!("in_review");
            row["state"]["says"] = json!("Ready to merge");
        }
        if row["issue"] == 457 {
            row["title"] = json!("Faster first load");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.industry.hint(Hint::Tickets).await;
    let (said, _) = heard(&mut body).await;
    assert!(said.iter().any(|e| e.event == "tickets"), "{said:?}");
    assert!(about(&said, "ticket", 440), "{said:?}");
    assert!(about(&said, "ticket", 457), "{said:?}");
    // The same list read again moves nothing.
    w.industry.hint(Hint::Tickets).await;
    let (said, _) = heard(&mut body).await;
    assert!(!said.iter().any(|e| e.event == "ticket"), "{said:?}");
}

#[tokio::test]
async fn industrys_hints_reach_the_page_each_by_its_kind() {
    use obeya_core::answers::{Hint, RefillHint};
    let (w, c) = signed_in().await;
    // Alice has a chat about #431, so a refill that moves it is told there.
    w.model.says("It waits for a person.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let mut body = stream(&w, &c).await;
    while w.industry.streams.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    w.industry.hint(Hint::Releases).await;
    w.industry.hint(Hint::Ticket(431)).await;
    // A kind Obeya does not act on is passed over; an event whose data
    // does not read never became a hint at all (the adapter's own test).
    w.industry.hint(Hint::Other).await;
    let envelope = r#"{"api":1,"source":"acme","when":"after","key":"2026-11-18T11:50:00Z","at":"2026-11-18T11:50:00Z","event":"factory.limit-changed","data":{"state":"none"}}"#;
    w.industry
        .hint(Hint::Factory {
            name: "factory.limit-changed",
            envelope: envelope.to_owned(),
        })
        .await;
    w.industry
        .hint(Hint::Refill(RefillHint {
            release: "0.11 Next".to_owned(),
            tickets: vec![431],
        }))
        .await;
    let (said, _) = heard(&mut body).await;
    assert!(said.iter().any(|e| e.event == "releases"), "{said:?}");
    assert!(about(&said, "ticket", 431), "{said:?}");
    // A factory event reaches the person's page once, under its name, its
    // data the envelope as industry sent it.
    let limits: Vec<_> = said
        .iter()
        .filter(|e| e.event == "factory.limit-changed")
        .collect();
    assert_eq!(limits.len(), 1, "{said:?}");
    assert_eq!(limits[0].data.to_string(), envelope);
    // A refill is told in the chats about the tickets it moved, and is no
    // event of its own: no page reads one (D27).
    assert!(!said.iter().any(|e| e.event == "refill"), "{said:?}");
    let refilled = |e: &&crate::common::Heard| {
        e.event == "line"
            && e.data["line"]["text"].as_str().is_some_and(|t| {
                t.starts_with("The next release, 0.11 Next, was filled from the backlog with #431")
            })
    };
    assert_eq!(said.iter().filter(refilled).count(), 1, "{said:?}");
    // Industry says the session is over: the page is told to sign in.
    w.industry.hint(Hint::SignedOut).await;
    let (said, _) = heard(&mut body).await;
    let last = said.last().map(|e| e.event.as_str());
    assert_eq!(last, Some("signed_out"), "{said:?}");
}

/// Alice with a chat about #431, and bob, each signed in: their cookies
/// and alice's chat.
async fn alice_with_431_and_bob() -> (World, String, String, String) {
    let (w, c) = signed_in().await;
    w.model.says("It waits for a person.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let bob = w.sign_in("bob").await;
    (w, c, bob, cid)
}

/// Waits until industry's stream has been opened `n` times.
async fn streams_open(w: &World, n: usize) {
    while w.industry.streams.load(std::sync::atomic::Ordering::SeqCst) < n {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// The notes in chat `cid` of cookie `c` that start with `text`.
async fn notes_saying(w: &World, c: &str, cid: &str, text: &str) -> usize {
    let got = chat(w, c, cid).await;
    got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["who"] == "note" && l["text"].as_str().is_some_and(|t| t.starts_with(text)))
        .count()
}

const REFILLED: &str = "The next release, 0.11 Next, was filled from the backlog with #431";

/// Industry sends a factory's refill on every person's stream: with two
/// people's pages open, a chat about a moved ticket is told it once, not
/// once a person (the blind review's finding A), also when the upstreams
/// run on threads of their own, as they do when served.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refill_is_told_once_in_a_chat_however_many_pages_are_open() {
    use obeya_core::answers::{Hint, RefillHint};
    let (w, c, bob, cid) = alice_with_431_and_bob().await;
    let mut alices = stream(&w, &c).await;
    let _bobs = stream(&w, &bob).await;
    streams_open(&w, 2).await;
    w.industry
        .hint(Hint::Refill(RefillHint {
            release: "0.11 Next".to_owned(),
            tickets: vec![431],
        }))
        .await;
    let (said, _) = heard(&mut alices).await;
    w.app.settled().await;
    let lines = said
        .iter()
        .filter(|e| {
            e.event == "line"
                && e.data["line"]["text"]
                    .as_str()
                    .is_some_and(|t| t.starts_with(REFILLED))
        })
        .count();
    assert_eq!(lines, 1, "{said:?}");
    assert_eq!(notes_saying(&w, &c, &cid, REFILLED).await, 1);
}

/// A chat whose person has no page open is still told a refill another
/// person's stream carries: who is told is the chats about the tickets
/// it moved (A10), not the people who happen to be looking.
#[tokio::test]
async fn a_refill_reaches_the_chat_of_a_person_with_no_page_open() {
    use obeya_core::answers::{Hint, RefillHint};
    let (w, c, bob, cid) = alice_with_431_and_bob().await;
    let mut bobs = stream(&w, &bob).await;
    streams_open(&w, 1).await;
    w.industry
        .hint(Hint::Refill(RefillHint {
            release: "0.11 Next".to_owned(),
            tickets: vec![431],
        }))
        .await;
    let _ = heard(&mut bobs).await;
    w.app.settled().await;
    assert_eq!(notes_saying(&w, &c, &cid, REFILLED).await, 1);
}

/// The millwright's act on a ticket is read and told by every person's
/// upstream that hears the ticket's hint: in a chat it is told once, also
/// when the upstreams run on threads of their own, as they do when served.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_millwrights_act_is_told_once_however_many_pages_are_open() {
    use obeya_core::answers::Hint;
    let (w, c, bob, cid) = alice_with_431_and_bob().await;
    let said = "The millwright asked the factory to try again.";
    let mut v = crate::common::view(431, "running", "Being built", json!([]));
    v["millwright"]["acts"] = json!([{"what": said, "at": 1_799_999_000}]);
    w.industry.set(Ask::Ticket(431), v);
    let mut alices = stream(&w, &c).await;
    let _bobs = stream(&w, &bob).await;
    streams_open(&w, 2).await;
    w.industry.hint(Hint::Ticket(431)).await;
    let _ = heard(&mut alices).await;
    w.app.settled().await;
    assert_eq!(notes_saying(&w, &c, &cid, said).await, 1);
}

#[tokio::test]
async fn the_millwrights_action_reaches_the_chat_without_opening_the_ticket() {
    let (w, c) = signed_in().await;
    w.model.says("It waits for a person.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    // The millwright tries it again, with no press here: the ticket moves
    // on, and industry's view of it says what the millwright did.
    let mut v = crate::common::view(431, "running", "Being built", json!([]));
    v["millwright"]["acts"] =
        json!([{"what": "The millwright asked the factory to try again.", "at": 1_799_999_000}]);
    w.industry.set(Ask::Ticket(431), v);
    let mut t = crate::common::tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 431 {
            row["state"]["kind"] = json!("running");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let notes: Vec<&str> = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["who"] == "note")
        .filter_map(|l| l["text"].as_str())
        .collect();
    assert_eq!(
        notes
            .iter()
            .filter(|t| **t == "The millwright asked the factory to try again.")
            .count(),
        1,
        "{notes:?}"
    );
    // Told once: opening the ticket after does not tell it again.
    w.call(Method::GET, &format!("{F}/t/431/view"), None, Some(&c))
        .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let told = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["text"] == "The millwright asked the factory to try again.")
        .count();
    assert_eq!(told, 1);
}

/// A22: a ticket ready to merge says so in its chats, with where to try it
/// once its preview serves: each address once while it stays ready.
#[tokio::test]
async fn a_ticket_ready_to_merge_says_where_to_try_it() {
    let (w, c) = signed_in().await;
    w.model.says("It is being built.");
    let r = w
        .call(Method::GET, &format!("{F}/t/440"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let read = |kind: &str, preview: Value| {
        let mut t = crate::common::tickets();
        for row in t["tickets"].as_array_mut().unwrap() {
            if row["issue"] == 440 {
                row["state"]["kind"] = json!(kind);
                row["preview"] = preview.clone();
            }
        }
        w.industry.set(Ask::Tickets, t);
    };
    let statuses = |got: &Value| -> Vec<Value> {
        got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["who"] == "status")
            .cloned()
            .collect()
    };
    let serving = |url: &str| json!({"url": url, "state": "serving"});
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/read"),
        Some(json!({})),
        Some(&c),
    )
    .await;

    // Ready to merge, the preview still building: the line has no link.
    read("in_review", json!({"url": null, "state": "building"}));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    let s = statuses(&got);
    assert_eq!(s.len(), 1);
    assert_eq!(s[0]["text"], "#440 is ready to merge.");
    assert!(s[0]["status"]["try"].is_null());
    assert_eq!(got["chat"]["unread"], "Review");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/read"),
        Some(json!({})),
        Some(&c),
    )
    .await;

    // The preview comes up: one line with the link, the chat unread again.
    read("in_review", serving("https://uat-470.acme.tehas/"));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let got = chat(&w, &c, &cid).await;
    let s = statuses(&got);
    assert_eq!(s.len(), 2);
    assert_eq!(
        s[1]["text"],
        "#440 is ready to merge. Try it: uat-470.acme.tehas"
    );
    assert_eq!(
        s[1]["status"]["try"],
        json!({"url": "https://uat-470.acme.tehas/", "host": "uat-470.acme.tehas"})
    );
    assert_eq!(got["chat"]["unread"], "Review");

    // Refreshed at the same address: not told again.
    read("in_review", json!({"url": null, "state": "building"}));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    read("in_review", serving("https://uat-470.acme.tehas/"));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    assert_eq!(statuses(&chat(&w, &c, &cid).await).len(), 2);

    // An address that is not a web address is no link, and nothing is told.
    read("in_review", serving("javascript:alert(1)"));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    assert_eq!(statuses(&chat(&w, &c, &cid).await).len(), 2);

    // A new pull request at a new address is told.
    read("in_review", serving("http://uat-471.acme.tehas:8080/"));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let s = statuses(&chat(&w, &c, &cid).await);
    assert_eq!(s.len(), 3);
    assert_eq!(
        s[2]["text"],
        "#440 is ready to merge. Try it: uat-471.acme.tehas:8080"
    );

    // The ticket view says where to try it while it is ready.
    let mut v = crate::common::view(440, "in_review", "Waiting for a merge", json!([]));
    v["preview"] = serving("https://uat-471.acme.tehas/");
    w.industry.set(Ask::Ticket(440), v);
    let r = w
        .call(Method::GET, &format!("{F}/t/440/view"), None, Some(&c))
        .await;
    assert_eq!(r.body["tryIt"]["url"], "https://uat-471.acme.tehas/");
    assert!(r.body.get("preview").is_none());

    // Back to building and ready again with the preview up: the stage line
    // carries the link, even at an address told before.
    read("running", Value::Null);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    read("in_review", serving("http://uat-471.acme.tehas:8080/"));
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.app.settled().await;
    let s = statuses(&chat(&w, &c, &cid).await);
    assert_eq!(s.len(), 5);
    assert_eq!(
        s[4]["text"],
        "#440 is ready to merge. Try it: uat-471.acme.tehas:8080"
    );
    assert_eq!(s[4]["status"]["toName"], "Review");
}

/// A chat asked to start a new ticket, settled: its choice line and the
/// chat's version as a page reloading it would see them.
async fn asked_idea_or_problem(w: &World, c: &str) -> (String, u64, u64) {
    let (cid, v) = new_chat(w, c).await;
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Start a new ticket", "files": [], "version": v})),
        Some(c),
    )
    .await;
    w.app.settled().await;
    let got = chat(w, c, &cid).await;
    let seq = got["lines"][1]["seq"].as_u64().unwrap();
    assert!(got["lines"][1]["choices"].is_object());
    (cid, seq, version(&got))
}

#[tokio::test]
async fn a_choice_pressed_the_moment_its_line_lands_is_taken() {
    use http_body_util::BodyExt as _;
    let (w, c) = signed_in().await;
    let req = hyper::Request::builder()
        .uri(format!("{F}/live"))
        .header("cookie", &c)
        .body(http_body_util::Full::new(bytes::Bytes::new()))
        .unwrap();
    let mut body = std::sync::Arc::clone(&w.app).handle(req).await.into_body();
    let mut frames = crate::common::Frames::default();
    frames.read(&body.frame().await.unwrap().unwrap().into_data().unwrap());
    let (cid, v) = new_chat(&w, &c).await;
    w.model.says("What should it do?");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Start a new ticket", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    // As the page does: the version is the last one a `chat` event said,
    // and the choice is pressed as soon as its `line` event is heard,
    // before whatever follows it on the stream.
    let mut known = u64::from(v);
    let mut pressed = None;
    'stream: while let Ok(Some(Ok(frame))) =
        tokio::time::timeout(std::time::Duration::from_secs(5), body.frame()).await
    {
        let Ok(d) = frame.into_data() else { continue };
        for crate::common::Heard { event, data: e } in frames.read(&d) {
            if event == "chat" && e["chat"]["cid"] == json!(cid) {
                known = e["chat"]["version"].as_u64().unwrap();
            }
            if event == "line" && e["line"]["choices"].is_object() {
                let seq = e["line"]["seq"].as_u64().unwrap();
                let r = w
                    .call(
                        Method::POST,
                        &format!("{F}/chats/{cid}/choose"),
                        Some(json!({"seq": seq, "choice": "c1", "version": known})),
                        Some(&c),
                    )
                    .await;
                pressed = Some((r, known));
                break 'stream;
            }
        }
    }
    let (r, known) = pressed.expect("the choice line came over the stream");
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    // The page's version was behind the chat's, and nothing it pressed on
    // had changed.
    assert!(known < version(&got));
    assert_eq!(got["lines"][1]["choices"]["chosen"], "c1");
    assert_eq!(got["lines"][3]["text"], "What should it do?");
}

#[tokio::test]
async fn a_choice_still_open_is_taken_after_the_chat_was_read() {
    let (w, c) = signed_in().await;
    let (cid, seq, v) = asked_idea_or_problem(&w, &c).await;
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/read"),
        Some(json!({})),
        Some(&c),
    )
    .await;
    assert!(version(&chat(&w, &c, &cid).await) > v);
    w.model.says("What should it do?");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": seq, "choice": "c2", "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
}

#[tokio::test]
async fn a_choice_answered_in_another_window_is_refused_as_stale() {
    let (w, c) = signed_in().await;
    let (cid, seq, v) = asked_idea_or_problem(&w, &c).await;
    w.model.says("What should it do?");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": seq, "choice": "c1", "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    // The other window still shows the choice open, at the old version.
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": seq, "choice": "c2", "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["stale"], true);
    assert_eq!(r.body["error"], obeya::web::STALE);
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["lines"][1]["choices"]["chosen"], "c1");
}

#[tokio::test]
async fn a_choice_a_newer_turn_replaced_is_refused_as_stale() {
    let (w, c) = signed_in().await;
    let (cid, seq, v) = asked_idea_or_problem(&w, &c).await;
    // Another window answers in words instead.
    w.model.says("Tell me more.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "It is about due dates", "files": [], "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": seq, "choice": "c1", "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["stale"], true);
    assert_eq!(r.body["error"], obeya::web::STALE);
    assert!(chat(&w, &c, &cid).await["lines"][1]["choices"]["chosen"].is_null());
}

#[tokio::test]
async fn two_windows_pressing_one_choice_at_once_take_it_once() {
    let (w, c) = signed_in().await;
    let (cid, seq, v) = asked_idea_or_problem(&w, &c).await;
    w.model.says("What should it do?");
    let press = |choice: &'static str| {
        let (w, c, cid) = (&w, c.clone(), cid.clone());
        async move {
            w.call(
                Method::POST,
                &format!("{F}/chats/{cid}/choose"),
                Some(json!({"seq": seq, "choice": choice, "version": v})),
                Some(&c),
            )
            .await
        }
    };
    let (a, b) = tokio::join!(press("c1"), press("c2"));
    let mut got = [a.status, b.status];
    got.sort_unstable();
    assert_eq!(got, [202, 409], "{} / {}", a.text, b.text);
}

/// A ticket chat about `n` whose intro offers "Add to the ticket" with
/// `point`: its id and the chat.
async fn offered_text(w: &World, c: &str, n: u64, point: &str) -> (String, Value) {
    w.model.push(calls(
        "That is not in the ticket's text yet. Adding it changes the ticket's text, which ends any earlier go-ahead.",
        &[("propose_text", json!({"number": n, "point": point}))],
    ));
    w.model.says(
        "That is not in the ticket's text yet. Adding it changes the ticket's text, which ends any earlier go-ahead.",
    );
    let r = w
        .call(Method::GET, &format!("{F}/t/{n}"), None, Some(c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let got = chat(w, c, &cid).await;
    (cid, got)
}

#[tokio::test]
async fn a_point_agreed_in_the_chat_goes_into_the_text_only_by_the_press() {
    let (w, c) = signed_in().await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.set(
        Ask::AddPoint(457),
        json!({"ok": true, "url": "https://tracker.example/acme/issues/457"}),
    );
    let (cid, got) = offered_text(&w, &c, 457, "  Keep the first load\n under one second.  ").await;
    let line = &got["lines"][0];
    // The words it adds show before the press, as one line.
    assert_eq!(
        line["adds"],
        json!({"n": 457, "point": "Keep the first load under one second."})
    );
    let labels: Vec<&str> = line["choices"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["Add to the ticket", "Not now"]);
    assert_eq!(line["choices"]["offer"], true);
    assert!(line["choices"]["items"][0].get("action").is_none());
    // The helper's turn was told what to say of a go-ahead.
    let asked = w.model.asked.lock().unwrap().clone();
    assert!(results(&asked[1])[0].contains("ends any earlier go-ahead"));
    // Nothing is written before the press.
    assert!(w.industry.calls(&Ask::AddPoint(457)).is_empty());
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": line["seq"], "choice": "c1", "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    let sent = w.industry.calls(&Ask::AddPoint(457));
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].sent,
        Sent::Point("Keep the first load under one second.".to_owned())
    );
    assert_eq!(sent[0].session.as_deref(), Some("frame-alice"));
    let got = chat(&w, &c, &cid).await;
    let notes: Vec<&str> = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["who"] == "note")
        .map(|l| l["text"].as_str().unwrap())
        .collect();
    assert_eq!(notes, ["@alice added a point to #457's text"]);
}

#[tokio::test]
async fn industrys_refusal_of_a_point_is_said_in_plain_words() {
    let (w, c) = signed_in().await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.industry.fail(
        Ask::AddPoint(431),
        Refusal::new(Why::Conflict, Some("#431 is closed on GitHub.")),
    );
    let (cid, got) = offered_text(&w, &c, 431, "Index the comments too.").await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": got["lines"][0]["seq"], "choice": "c1", "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    let why = r.body["error"].as_str().unwrap();
    assert!(!why.contains("GitHub"), "{why}");
    let got = chat(&w, &c, &cid).await;
    assert!(
        !got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["who"] == "note")
    );
}

#[tokio::test]
async fn a_frozen_ticket_keeps_its_text() {
    let (w, c) = signed_in().await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    // #418's epic has a ticket being built: the helper is refused, and says so.
    w.model.push(calls(
        "",
        &[(
            "propose_text",
            json!({"number": 418, "point": "Count per account."}),
        )],
    ));
    w.model.says("It is frozen.");
    let r = w
        .call(Method::GET, &format!("{F}/t/418"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap().clone();
    let v: Value = serde_json::from_str(results(&asked[1])[0]).unwrap();
    assert_eq!(
        v["error"],
        "#418 is frozen while its epic is being worked on, so its text stays as it is until that ends."
    );
    let got = chat(&w, &c, &cid).await;
    assert!(got["lines"][0].get("adds").is_none());
    assert!(got["lines"][0].get("choices").is_none());

    // Offered while it was not frozen, pressed once it is: refused before
    // industry is asked.
    let (cid, got) = offered_text(&w, &c, 457, "Keep it fast.").await;
    let mut t = crate::common::tickets();
    for x in t["tickets"].as_array_mut().unwrap() {
        if x["issue"] == 457 {
            x["state"]["kind"] = json!("planning");
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": got["lines"][0]["seq"], "choice": "c1", "version": version(&got)})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        r.body["error"],
        "#457 is frozen while its blueprint is drawn, so its text stays as it is until that ends."
    );
    assert!(w.industry.calls(&Ask::AddPoint(457)).is_empty());
}

#[tokio::test]
async fn a_point_goes_only_to_the_chats_own_ticket_and_once_an_answer() {
    let (w, c) = signed_in().await;
    w.call(Method::GET, &format!("{F}/tickets"), None, Some(&c))
        .await;
    w.model.push(calls(
        "",
        &[
            (
                "propose_text",
                json!({"number": 431, "point": "Elsewhere."}),
            ),
            ("propose_text", json!({"number": 457, "point": ""})),
            (
                "propose_text",
                json!({"number": 457, "point": "x".repeat(501)}),
            ),
        ],
    ));
    w.model.push(calls(
        "",
        &[
            ("propose_text", json!({"number": 457, "point": "First."})),
            ("propose_text", json!({"number": 457, "point": "Second."})),
        ],
    ));
    w.model.says("One point.");
    let r = w
        .call(Method::GET, &format!("{F}/t/457"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap().clone();
    let results = |round: usize| -> Vec<Value> {
        results(&asked[round])
            .into_iter()
            .map(|r| serde_json::from_str(r).unwrap())
            .collect()
    };
    let first = results(1);
    assert!(first.iter().all(|v| v["error"].is_string()), "{first:?}");
    let second: Vec<Value> = results(2).into_iter().skip(3).collect();
    assert_eq!(second[0]["proposed"], true);
    assert!(second[1]["error"].is_string());
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["lines"][0]["adds"]["point"], "First.");
    // The model did not say it: the line says a go-ahead ends all the same.
    assert_eq!(
        got["lines"][0]["text"],
        "One point. Adding it changes the ticket's text, which ends any earlier go-ahead."
    );
}

#[tokio::test]
async fn a_close_goes_to_industry_held_to_its_shape_and_says_industrys_sentence() {
    let (w, c) = signed_in().await;
    let closed = crate::common::view(457, "done", "Done", json!([]));
    // Industry's answer: the view, with its sentence beside it.
    let mut said = closed.clone();
    said["said"] = json!("#457 is closed as not planned.");
    w.industry.set(Ask::Close(457), said);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/457/act"),
            Some(json!({"kind": "close", "reason": "not_planned", "note": " Not needed now. ", "of": null, "extra": true})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["said"], "#457 is closed as not planned.");
    assert_eq!(r.body["view"]["issue"], 457);
    assert_eq!(r.body["view"]["stage"], "ship");
    assert!(r.body["view"].get("said").is_none());
    let sent = w.industry.calls(&Ask::Close(457));
    assert_eq!(
        sent[0].sent,
        Sent::Close(Close {
            reason: CloseReason::NotPlanned,
            of: None,
            note: Some("Not needed now.".to_owned())
        })
    );
    assert_eq!(sent[0].session.as_deref(), Some("frame-alice"));
    // The view without industry's sentence is unreadable, never Obeya's
    // own sentence in its place.
    w.industry.set(Ask::Close(457), closed.clone());
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/457/act"),
            Some(json!({"kind": "close", "reason": "duplicate", "of": 431})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 502, "{}", r.text);
    // A request that does not hold is refused here, and never sent.
    for (bad, why) in [
        (
            json!({"kind": "close", "reason": "duplicate", "of": 457}),
            "#457 cannot duplicate itself.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate"}),
            "Name the ticket it duplicates.",
        ),
        (
            json!({"kind": "close", "reason": "completed", "note": "x".repeat(2001)}),
            "A note is at most 2000 characters.",
        ),
    ] {
        let r = w
            .call(Method::POST, &format!("{F}/t/457/act"), Some(bad), Some(&c))
            .await;
        assert_eq!((r.status, r.body["error"].as_str()), (400, Some(why)));
    }
    assert_eq!(w.industry.calls(&Ask::Close(457)).len(), 2);
    assert!(w.industry.calls(&Ask::Press(457)).is_empty());
    // Industry's refusal, in its words.
    w.industry.fail(
        Ask::Close(457),
        Refusal::new(
            Why::Conflict,
            Some("Epic #415 has 3 open tickets. Close them first."),
        ),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/457/act"),
            Some(json!({"kind": "close", "reason": "completed"})),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (409, Some("Epic #415 has 3 open tickets. Close them first."))
    );
    // An answer whose view does not read is unreadable, never guessed.
    for junk in [
        json!({"said": "Closed.", "view": {"issue": 457}}),
        json!({"ok": true}),
        {
            let mut v = crate::common::view(457, "done", "Done", json!([]));
            v["said"] = json!(5);
            v
        },
        {
            let mut v = closed.clone();
            v["said"] = Value::Null;
            v
        },
    ] {
        w.industry.set(Ask::Close(457), junk.clone());
        let r = w
            .call(
                Method::POST,
                &format!("{F}/t/457/act"),
                Some(json!({"kind": "close", "reason": "completed"})),
                Some(&c),
            )
            .await;
        assert_eq!(r.status, 502, "{junk}");
    }
}

/// Every close the page asks that does not hold, refused here in the
/// person's words and never sent: the checks run reason, note, then the
/// ticket it duplicates, and the first that fails is said.
#[tokio::test]
async fn each_close_that_does_not_hold_is_refused_with_its_own_sentence() {
    let (w, c) = signed_in().await;
    let reason = "Choose how it is closed: done, not planned or a duplicate.";
    let name = "Name the ticket it duplicates.";
    for (bad, why) in [
        (json!({"kind": "close"}), reason),
        (json!({"kind": "close", "reason": "wontfix"}), reason),
        (json!({"kind": "close", "reason": null, "note": 5}), reason),
        (
            json!({"kind": "close", "reason": "completed", "note": 5}),
            "A note is text.",
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "note": ["x"], "of": 0}),
            "A note is text.",
        ),
        (
            json!({"kind": "close", "reason": "not_planned", "note": "x".repeat(2001)}),
            "A note is at most 2000 characters.",
        ),
        (json!({"kind": "close", "reason": "duplicate"}), name),
        (
            json!({"kind": "close", "reason": "duplicate", "of": null}),
            name,
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": 0}),
            name,
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": 431.0}),
            name,
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": 431.5}),
            name,
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": -431}),
            name,
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": "431"}),
            name,
        ),
        (
            json!({"kind": "close", "reason": "duplicate", "of": 457}),
            "#457 cannot duplicate itself.",
        ),
        (
            json!({"kind": "close", "reason": "completed", "of": 431}),
            "Only a duplicate names another ticket.",
        ),
        (
            json!({"kind": "close", "reason": "not_planned", "of": "431"}),
            "Only a duplicate names another ticket.",
        ),
    ] {
        let r = w
            .call(
                Method::POST,
                &format!("{F}/t/457/act"),
                Some(bad.clone()),
                Some(&c),
            )
            .await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (400, Some(why)),
            "{bad}"
        );
    }
    assert!(w.industry.calls(&Ask::Close(457)).is_empty());
    assert!(w.industry.calls(&Ask::Press(457)).is_empty());
}

/// The console of a ticket's work as the page reads it, as bytes: nothing
/// to show, and a piece checked and cleaned. A piece's size is never less
/// than where the next piece starts. A size that does not read makes the
/// console unreadable, not a silent none (A6, OB-46).
#[tokio::test]
async fn the_console_the_page_reads_is_written_key_by_key_in_order() {
    let (w, c) = signed_in().await;
    w.industry.set(Ask::Console(440), json!({"run": null}));
    let r = w
        .call(Method::GET, &format!("{F}/t/440/session"), None, Some(&c))
        .await;
    assert_eq!((r.status, r.text.as_str()), (200, r#"{"run":null}"#));
    w.industry.set(
        Ask::Console(440),
        json!({"text": "ok\u{1b}[31m red\tx\n", "size": 15, "next": 20, "offset": 10,
            "live": true, "run": "work-440-2"}),
    );
    let r = w
        .call(
            Method::GET,
            &format!("{F}/t/440/session?offset=10"),
            None,
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.text.as_str()),
        (
            200,
            r#"{"run":"work-440-2","live":true,"offset":10,"next":20,"size":20,"text":"ok[31m red\tx\n"}"#
        )
    );
    w.industry.set(
        Ask::Console(440),
        json!({"run": "work-440-2", "live": false, "offset": 20, "next": 32, "size": 32,
            "text": "test result: ok"}),
    );
    let r = w
        .call(
            Method::GET,
            &format!("{F}/t/440/session?offset=20"),
            None,
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.text.as_str()),
        (
            200,
            r#"{"run":"work-440-2","live":false,"offset":20,"next":32,"size":32,"text":"test result: ok"}"#
        )
    );
    // A size that does not read is no piece: the console is unreadable,
    // and the page is told so, never given a piece with a size of the
    // server's making (A6, OB-46).
    w.industry.set(
        Ask::Console(440),
        json!({"run": "work-440-2", "live": false, "offset": 20, "next": 32, "size": "32",
            "text": "test result: ok"}),
    );
    let r = w
        .call(
            Method::GET,
            &format!("{F}/t/440/session?offset=20"),
            None,
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (
            502,
            Some("Obeya cannot reach the factory's records just now. Try again soon.")
        )
    );
    let sent: Vec<Sent> = w
        .industry
        .calls(&Ask::Console(440))
        .into_iter()
        .map(|s| s.sent)
        .collect();
    assert_eq!(
        sent,
        [
            Sent::Offset(None),
            Sent::Offset(Some(10)),
            Sent::Offset(Some(20)),
            Sent::Offset(Some(20))
        ]
    );
}

#[tokio::test]
async fn the_helper_cannot_offer_a_close() {
    let (w, c) = signed_in().await;
    w.industry.set(
        Ask::Ticket(431),
        crate::common::view(431, "needs_person", "Stopped", json!([])),
    );
    w.model.push(calls(
        "Closing it is one way.",
        &[("propose_press", json!({"number": 431, "kind": "close"}))],
    ));
    w.model.says("Closing it is one way.");
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert!(
        got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["press"].is_null() && l["choices"].is_null()),
        "{got}"
    );
}

#[tokio::test]
async fn own_commands_that_cannot_be_read_are_never_no_such_command() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    crate::store::garble_commands(w.real(), "alice", "acme");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/weekly", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await.to_string();
    assert!(got.contains("Your chats cannot be read just now."), "{got}");
    assert!(!got.contains("There is no command"), "{got}");
}

#[tokio::test]
async fn no_own_command_is_still_no_such_command() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/weekly", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await.to_string();
    assert!(got.contains("There is no command"), "{got}");
    assert!(!got.contains("cannot be read just now"), "{got}");
}

/// The helper's `read_chat` of a chat, its lines garbled first or not:
/// what the tool answered.
async fn read_chat_with(garbled: bool) -> String {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.says("It is on track.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Is dark mode on track", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    if garbled {
        crate::store::garble_lines(w.real(), "alice", &cid);
    }
    let (next, v) = new_chat(&w, &c).await;
    w.model
        .push(calls("", &[("read_chat", json!({"cid": cid}))]));
    w.model.says("Read.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{next}/say"),
        Some(json!({"text": "what did I say", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap();
    results(asked.last().unwrap())[0].to_owned()
}

#[tokio::test]
async fn a_helper_reading_a_chat_that_cannot_be_read_is_told_so() {
    let got = read_chat_with(true).await;
    assert!(
        got.contains("the person's chats cannot be read just now"),
        "{got}"
    );
    assert!(!got.contains("\"lines\""), "{got}");
    assert!(!got.contains("Chats are one-to-one"), "{got}");
}

#[tokio::test]
async fn a_helper_reading_a_chat_that_reads_gets_its_lines() {
    let got = read_chat_with(false).await;
    assert!(got.contains("on track"), "{got}");
    assert!(!got.contains("cannot be read"), "{got}");
}

/// A message in chat `cid` that names another chat goes straight to a
/// turn; with the chat's lines garbled first or not. Whether the model was
/// asked.
async fn turn_with(garbled: bool) -> bool {
    let (w, c) = signed_in_real().await;
    let (other, _) = new_chat(&w, &c).await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.says("It is on track.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Is dark mode on track", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let v = chat(&w, &c, &cid).await["chat"]["version"].clone();
    assert!(v.is_u64(), "{v}");
    if garbled {
        crate::store::garble_lines(w.real(), "alice", &cid);
    }
    let before = w.model.asked.lock().unwrap().len();
    w.model.says("Noted.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": format!("as in #{other}"), "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let after = w.model.asked.lock().unwrap().len();
    after > before
}

#[tokio::test]
async fn a_turn_whose_lines_cannot_be_read_stops_before_the_model() {
    assert!(!turn_with(true).await);
}

#[tokio::test]
async fn a_turn_whose_lines_read_asks_the_model() {
    assert!(turn_with(false).await);
}

/// The status of the person's state, and its body.
async fn state(w: &World, c: &str) -> (u16, Value) {
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(c))
        .await;
    (r.status, r.body)
}

#[tokio::test]
async fn a_state_with_nothing_kept_is_empty_lists() {
    let (w, c) = signed_in().await;
    let (status, body) = state(&w, &c).await;
    assert_eq!(status, 200, "{body}");
    for k in ["chats", "pins", "recent"] {
        assert_eq!(body[k], json!([]), "{k}");
    }
}

#[tokio::test]
async fn chats_that_cannot_be_read_fail_the_state_never_an_empty_list() {
    let (w, c) = signed_in_real().await;
    let (cid, _) = new_chat(&w, &c).await;
    w.app.settled().await;
    crate::store::garble_chat(w.real(), "alice", &cid);
    let (status, body) = state(&w, &c).await;
    assert_eq!(status, 500, "{body}");
}

#[tokio::test]
async fn lines_that_cannot_be_read_fail_the_state_never_a_chat_with_no_question() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.says("It is on track.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Is dark mode on track", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    crate::store::garble_lines(w.real(), "alice", &cid);
    let (status, body) = state(&w, &c).await;
    assert_eq!(status, 500, "{body}");
}

#[tokio::test]
async fn recent_tickets_that_cannot_be_read_fail_the_state() {
    let (w, c) = signed_in_real().await;
    crate::store::garble_recent(w.real(), "alice", "acme");
    let (status, body) = state(&w, &c).await;
    assert_eq!(status, 500, "{body}");
}

#[tokio::test]
async fn shared_commands_that_cannot_be_read_fail_the_state() {
    let (w, c) = signed_in_real().await;
    crate::store::break_shared_commands(&w.dir.path().join("state"));
    let (status, body) = state(&w, &c).await;
    assert_eq!(status, 500, "{body}");
}

#[tokio::test]
async fn own_commands_that_cannot_be_read_fail_the_state_and_are_never_missing() {
    let (w, c) = signed_in_real().await;
    crate::store::garble_commands(w.real(), "alice", "acme");
    let (status, body) = state(&w, &c).await;
    assert_eq!(status, 500, "{body}");
    let made = w
        .call(
            Method::POST,
            &format!("{F}/commands"),
            Some(json!({"name": "weekly", "text": "Sum up the week."})),
            Some(&c),
        )
        .await;
    assert_eq!(made.status, 500, "{}", made.text);
    let shared = w
        .call(
            Method::PATCH,
            &format!("{F}/commands/weekly"),
            Some(json!({"shared": true})),
            Some(&c),
        )
        .await;
    assert_eq!(shared.status, 500, "{}", shared.text);
}

#[tokio::test]
async fn a_command_not_kept_is_not_there() {
    let (w, c) = signed_in().await;
    let r = w
        .call(
            Method::PATCH,
            &format!("{F}/commands/weekly"),
            Some(json!({"shared": true})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 404, "{}", r.text);
}

#[tokio::test]
async fn needs_that_cannot_be_read_fail_the_state_and_are_said_so() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.store.play(StorePlay::Shared(StoreFail::Busy));
    let (status, body) = state(&w, &c).await;
    assert_eq!(status, 500, "{body}");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/needs", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await.to_string();
    assert!(
        got.contains("What needs you cannot be read just now. Try again soon."),
        "{got}"
    );
    assert!(!got.contains("Nothing needs you"), "{got}");
}

#[tokio::test]
async fn clearing_chats_that_cannot_be_read_removes_nothing() {
    let (w, c) = signed_in_real().await;
    let empty = w.clear_history(&c).await;
    assert_eq!(empty.status, 200, "{}", empty.text);
    assert_eq!(empty.body["removed"]["chats"], 0);
    let (cid, _) = new_chat(&w, &c).await;
    w.app.settled().await;
    let stores = w.real();
    crate::store::garble_chat(stores, "alice", &cid);
    let r = w.clear_history(&c).await;
    assert_eq!(r.status, 500, "{}", r.text);
    assert_eq!(crate::store::chats_kept(stores, "alice"), 1);
}

/// A factory's clearing reads that factory's chats first, as the whole
/// one reads every factory's: one that cannot be read removes nothing.
#[tokio::test]
async fn a_factorys_clearing_of_chats_that_cannot_be_read_removes_nothing() {
    let (w, c) = signed_in_real().await;
    let (cid, _) = new_chat(&w, &c).await;
    w.app.settled().await;
    let stores = w.real();
    crate::store::garble_chat(stores, "alice", &cid);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/history/clear"),
            Some(json!({"confirm": "clear"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 500, "{}", r.text);
    assert_eq!(crate::store::chats_kept(stores, "alice"), 1);
}

#[tokio::test]
async fn a_new_chat_beside_chats_that_cannot_be_read_is_not_made() {
    let (w, c) = signed_in_real().await;
    // An untitled chat with lines: a command leaves it untitled.
    let (cid, v) = new_chat(&w, &c).await;
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "/needs", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let stores = w.real();
    assert_eq!(chat(&w, &c, &cid).await["chat"]["title"], Value::Null);
    crate::store::garble_lines(stores, "alice", &cid);
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 500, "{}", r.text);
    assert_eq!(crate::store::chats_kept(stores, "alice"), 1);
}

#[tokio::test]
async fn a_file_that_cannot_be_read_is_never_a_file_not_here() {
    let (w, c) = signed_in_real().await;
    let (cid, _) = new_chat(&w, &c).await;
    crate::store::garble_file(w.real(), "alice", &cid, "f1");
    for (id, want) in [("f2", 404), ("f1", 500)] {
        let v = chat(&w, &c, &cid).await["chat"]["version"].clone();
        let r = w
            .call(
                Method::POST,
                &format!("{F}/chats/{cid}/say"),
                Some(json!({"text": "see this", "files": [id], "version": v})),
                Some(&c),
            )
            .await;
        assert_eq!(r.status, want, "{id}: {}", r.text);
    }
}

#[tokio::test]
async fn a_line_that_cannot_be_read_is_never_a_line_not_here() {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.says("ok");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "words here", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let v = chat(&w, &c, &cid).await["chat"]["version"].clone();
    let press = format!("{F}/chats/{cid}/press");
    let at = |seq: u64| Some(json!({"seq": seq, "version": v}));
    let r = w.call(Method::POST, &press, at(99), Some(&c)).await;
    assert_eq!(r.status, 404, "{}", r.text);
    crate::store::garble_lines(w.real(), "alice", &cid);
    let r = w.call(Method::POST, &press, at(1), Some(&c)).await;
    assert_eq!(r.status, 500, "{}", r.text);
}

#[tokio::test]
async fn pins_that_cannot_be_read_are_never_none() {
    let (w, c) = signed_in_real().await;
    let mut cids = Vec::new();
    for _ in 0..2 {
        let (cid, v) = new_chat(&w, &c).await;
        w.model.says("ok");
        w.call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "words here", "files": [], "version": v})),
            Some(&c),
        )
        .await;
        w.app.settled().await;
        cids.push(cid);
    }
    let pin = format!("{F}/chats/{}/pin", cids[0]);
    let none = w
        .call(Method::POST, &pin, Some(json!({"on": false})), Some(&c))
        .await;
    assert_eq!((none.status, none.body["pins"].clone()), (200, json!([])));
    crate::store::garble_pin(w.real(), "alice", &cids[1]);
    let r = w
        .call(Method::POST, &pin, Some(json!({"on": true})), Some(&c))
        .await;
    assert_eq!(r.status, 500, "{}", r.text);
}

/// A pin and an unpin held, then the same presses on a file that takes
/// no pin: each failed write is said, never answered as if it held.
#[tokio::test]
async fn a_pin_that_cannot_be_kept_is_never_answered_as_held() {
    let (w, c) = signed_in_real().await;
    let mut cids = Vec::new();
    for _ in 0..2 {
        let (cid, v) = new_chat(&w, &c).await;
        w.model.says("ok");
        w.call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "words here", "files": [], "version": v})),
            Some(&c),
        )
        .await;
        w.app.settled().await;
        cids.push(cid);
    }
    let (a, b) = (&cids[0], &cids[1]);
    let press = |cid: &str, on: bool| {
        let path = format!("{F}/chats/{cid}/pin");
        let w = &w;
        let c = &c;
        async move {
            w.call(Method::POST, &path, Some(json!({"on": on})), Some(c))
                .await
        }
    };
    let held = press(a, true).await;
    assert_eq!((held.status, held.body["pins"].clone()), (200, json!([a])));
    crate::store::refuse_marks(w.real(), "alice");
    let unpin = press(a, false).await;
    let pin = press(b, true).await;
    for r in [unpin, pin] {
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (
                500,
                Some("Something went wrong on Obeya's side. Try again soon.")
            ),
            "{}",
            r.text
        );
    }
}

/// Keeping a chat's draft on a file that takes it, or that refuses `play`;
/// the press's status and whether the chat says it was kept.
async fn keep_with(play: Option<fn(&obeya_store::SqliteStore, &str)>) -> (u16, bool) {
    let (w, c) = signed_in_real().await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.push(calls(
        "A draft.",
        &[(
            "draft_ticket",
            json!({"kind": "idea", "title": "Search box", "body": "## What\n\nIt.\n\n## Done when\n\n- It works."}),
        )],
    ));
    w.model.says("A draft.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "A search box", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = chat(&w, &c, &cid).await;
    assert_eq!(got["chat"]["draft"], "open", "{got}");
    if let Some(play) = play {
        play(w.real(), "alice");
    }
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/keep"),
            Some(json!({"version": version(&got)})),
            Some(&c),
        )
        .await;
    w.app.settled().await;
    let said = chat(&w, &c, &cid)
        .await
        .to_string()
        .contains("Kept as a draft.");
    (r.status, said)
}

#[tokio::test]
async fn a_draft_that_cannot_be_kept_is_never_answered_as_kept() {
    assert_eq!(keep_with(None).await, (200, true));
    assert_eq!(
        keep_with(Some(crate::store::refuse_marks)).await,
        (500, false)
    );
    assert_eq!(
        keep_with(Some(crate::store::refuse_notes)).await,
        (500, false)
    );
}

#[tokio::test]
async fn a_logbook_entry_of_lines_that_cannot_be_read_is_not_posted() {
    let (w, c) = signed_in_real().await;
    let r = w
        .call(Method::GET, &format!("{F}/t/431"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    w.app.settled().await;
    let stores = w.real();
    crate::store::garble_lines(stores, "alice", &cid);
    let r = w.remove_chat(&c, &cid, true).await;
    assert_eq!(r.status, 500, "{}", r.text);
    assert!(w.industry.calls(&Ask::Comment(431)).is_empty());
    assert_eq!(crate::store::chats_kept(stores, "alice"), 1);
}

/// Industry's stream is not opened, as the session is over: the page is
/// told to sign in, and its stream ends.
#[tokio::test]
async fn industrys_stream_that_ends_the_session_tells_the_page_to_sign_in() {
    let (w, c) = signed_in().await;
    w.industry.hints_answer(Some(Down::SignIn));
    let mut body = stream(&w, &c).await;
    let (said, ended) = heard(&mut body).await;
    let last = said.last().map(|e| e.event.as_str());
    assert_eq!(last, Some("signed_out"), "{said:?}");
    assert!(ended, "{said:?}");
}

/// What a page shows while industry's stream cannot be reached.
const UNREACHABLE: &str = "Live updates cannot be reached; trying again.";

/// How `read_to` stopped.
#[derive(Debug, PartialEq)]
enum Stop {
    Told,
    Ended,
    Quiet,
}

/// The events the stream says, read as they come, until `end`, up to and
/// with the first that `until` holds for, or until the stream ends.
async fn read_to(
    live: &mut Live,
    end: tokio::time::Instant,
    until: impl Fn(&crate::common::Heard) -> bool,
) -> (Vec<crate::common::Heard>, Stop) {
    use http_body_util::BodyExt as _;
    let mut said = Vec::new();
    loop {
        match tokio::time::timeout_at(end, live.body.frame()).await {
            Ok(Some(Ok(frame))) => {
                if let Ok(d) = frame.into_data() {
                    let new = live.frames.read(&d);
                    let done = new.iter().any(&until);
                    said.extend(new);
                    if done {
                        return (said, Stop::Told);
                    }
                }
            }
            Ok(_) => return (said, Stop::Ended),
            Err(_) => return (said, Stop::Quiet),
        }
    }
}

/// The events the stream says up to and with the first that `until` holds
/// for. Not told within thirty seconds is a failure.
pub(crate) async fn told(
    live: &mut Live,
    until: impl Fn(&crate::common::Heard) -> bool,
) -> Vec<crate::common::Heard> {
    let end = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
    let (said, stop) = read_to(live, end, until).await;
    assert_eq!(stop, Stop::Told, "not told: {said:?}");
    said
}

/// What the stream says in `span`, as it comes.
pub(crate) async fn said_in(
    live: &mut Live,
    span: std::time::Duration,
) -> Vec<crate::common::Heard> {
    read_to(live, tokio::time::Instant::now() + span, |_| false)
        .await
        .0
}

/// What the stream said of industry's reach, in order.
pub(crate) fn reaches(said: &[crate::common::Heard]) -> Vec<String> {
    said.iter()
        .filter(|e| e.event == "reach")
        .map(|e| e.data["error"].as_str().unwrap_or("?").to_owned())
        .collect()
}

/// Waits until industry has been asked for its stream `n` times.
async fn asked(w: &World, n: usize) {
    while w.industry.streams.load(std::sync::atomic::Ordering::SeqCst) < n {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// Industry's stream out of reach (OB-68): the page is told before the
/// first wait, not again on each retry, and once more when it is back; its
/// stream stays open throughout.
#[tokio::test(start_paused = true)]
async fn industrys_stream_out_of_reach_tells_the_page_once_and_again_once_back() {
    let (w, c) = signed_in().await;
    w.industry.hints_answer(Some(Down::Unreachable));
    let mut live = stream(&w, &c).await;
    let start = tokio::time::Instant::now();
    let mut said = told(&mut live, |e| e.event == "reach").await;
    assert!(
        start.elapsed() < std::time::Duration::from_secs(1),
        "{said:?}"
    );
    // The third ask comes once the second was refused.
    asked(&w, 3).await;
    w.industry.hints_answer(None);
    said.extend(told(&mut live, |e| e.event == "reach" && e.data["error"] == "").await);
    assert_eq!(reaches(&said), [UNREACHABLE, ""], "{said:?}");
}

/// A stream industry cannot answer is told as one it cannot reach.
#[tokio::test(start_paused = true)]
async fn industrys_stream_unheard_tells_the_page_as_out_of_reach() {
    let (w, c) = signed_in().await;
    w.industry.hints_answer(Some(Down::Unheard));
    let mut live = stream(&w, &c).await;
    let mut said = told(&mut live, |e| e.event == "reach").await;
    w.industry.hints_answer(None);
    said.extend(told(&mut live, |e| e.event == "reach" && e.data["error"] == "").await);
    assert_eq!(reaches(&said), [UNREACHABLE, ""], "{said:?}");
}

/// An ask for industry's stream that goes unanswered is told as out of
/// reach once the hang has passed (4 s, not the first wait of 1 s), not after the ask's own minute,
/// and as back once it opens.
#[tokio::test(start_paused = true)]
async fn industrys_stream_unanswered_tells_the_page_once_the_hang_has_passed() {
    let (w, c) = signed_in().await;
    w.industry.hints_hold(true);
    let mut live = stream(&w, &c).await;
    let start = tokio::time::Instant::now();
    let mut said = told(&mut live, |e| e.event == "reach").await;
    assert!(
        start.elapsed() >= std::time::Duration::from_secs(3)
            && start.elapsed() < std::time::Duration::from_secs(5),
        "{said:?}"
    );
    w.industry.hints_hold(false);
    said.extend(told(&mut live, |e| e.event == "reach" && e.data["error"] == "").await);
    assert_eq!(reaches(&said), [UNREACHABLE, ""], "{said:?}");
}

/// Once the stream is no longer asked for, as when the person may no
/// longer read the factory, nothing tries again: the upstream's end ends
/// the page's own stream at once, well before its next keep-alive, with
/// no word of industry's reach, and the page opened again is told nothing
/// of it, neither that it is still being tried nor that it is back.
#[tokio::test(start_paused = true)]
async fn industrys_stream_given_up_after_an_outage_takes_the_reason_away() {
    let (w, c) = signed_in().await;
    w.industry.hints_answer(Some(Down::Unreachable));
    let mut live = stream(&w, &c).await;
    let mut said = told(&mut live, |e| e.event == "reach").await;
    let before = w.industry.streams.load(std::sync::atomic::Ordering::SeqCst);
    w.industry.hints_answer(Some(Down::NotReader));
    asked(&w, before + 1).await;
    // From industry's no, a second: far short of the keep-alive's 15.
    let end = tokio::time::Instant::now() + std::time::Duration::from_secs(1);
    let (more, stop) = read_to(&mut live, end, |_| false).await;
    said.extend(more);
    assert_eq!(stop, Stop::Ended, "{said:?}");
    assert_eq!(reaches(&said), [UNREACHABLE], "{said:?}");
    let mut again = stream(&w, &c).await;
    let after = said_in(&mut again, std::time::Duration::from_secs(10)).await;
    assert!(reaches(&after).is_empty(), "{after:?}");
}

/// No longer a reader, the person's pages from every session are refused
/// on their next connect, not let in from a kept standing, so no upstream
/// starts again and industry's stream is not asked again.
#[tokio::test(start_paused = true)]
async fn a_person_no_longer_a_reader_is_refused_on_every_session_and_industry_is_not_asked_again() {
    let (w, one) = signed_in().await;
    // A second sign-in, with an industry session of its own.
    w.industry
        .set(Ask::Take, json!({"session": "frame-alice-two"}));
    let r = w
        .call(
            Method::POST,
            "/api/session",
            Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let two = r.headers["set-cookie"].to_str().unwrap();
    let two = two.split(';').next().unwrap().to_owned();
    w.industry.hints_answer(Some(Down::Unreachable));
    let mut first = stream(&w, &one).await;
    let mut second = stream(&w, &two).await;
    told(&mut first, |e| e.event == "reach").await;
    told(&mut second, |e| e.event == "reach").await;
    let before = w.industry.streams.load(std::sync::atomic::Ordering::SeqCst);
    w.industry.hidden("acme");
    w.industry.hints_answer(Some(Down::NotReader));
    asked(&w, before + 1).await;
    let end = tokio::time::Instant::now() + std::time::Duration::from_secs(1);
    assert_eq!(read_to(&mut first, end, |_| false).await.1, Stop::Ended);
    assert_eq!(read_to(&mut second, end, |_| false).await.1, Stop::Ended);
    for c in [&one, &two] {
        let r = w
            .call(Method::GET, &format!("{F}/live"), None, Some(c))
            .await;
        assert_eq!(r.status, 403, "{}", r.text);
    }
    let asks = w.industry.streams.load(std::sync::atomic::Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    assert_eq!(
        w.industry.streams.load(std::sync::atomic::Ordering::SeqCst),
        asks,
        "industry's stream was asked again"
    );
}

/// An upstream that ends never tells "back": nothing has reached industry.
/// It ends with no page open, and a page opened after it, while industry
/// is still out of reach, is told so after its hello, not that it is back,
/// and the next upstream is asked for.
#[tokio::test(start_paused = true)]
async fn an_upstream_that_ends_never_tells_the_page_it_is_back() {
    let (w, c) = signed_in().await;
    w.industry.hints_answer(Some(Down::Unreachable));
    let mut live = stream(&w, &c).await;
    told(&mut live, |e| e.event == "reach").await;
    drop(live);
    let before = w.industry.streams.load(std::sync::atomic::Ordering::SeqCst);
    // Past the longest wait, so the upstream sees no page and ends.
    tokio::time::sleep(std::time::Duration::from_secs(70)).await;
    let ended = w.industry.streams.load(std::sync::atomic::Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_secs(70)).await;
    assert_eq!(
        w.industry.streams.load(std::sync::atomic::Ordering::SeqCst),
        ended,
        "the upstream ended, asked {} times after the page went",
        ended - before
    );
    let mut again = stream(&w, &c).await;
    let after = said_in(&mut again, std::time::Duration::from_secs(20)).await;
    assert_eq!(reaches(&after), [UNREACHABLE], "{after:?}");
    asked(&w, ended + 1).await;
}

/// A page opened while industry's stream is out of reach is told so right
/// after its hello, as its stream was told before it opened; one opened
/// once it is back is told that, so a page that missed the change while it
/// reconnected shows the truth. Each open page is told the change once.
#[tokio::test(start_paused = true)]
async fn a_page_opened_after_industrys_stream_went_out_of_reach_is_told_after_its_hello() {
    let (w, c) = signed_in().await;
    w.industry.hints_answer(Some(Down::Unreachable));
    let mut first = stream(&w, &c).await;
    let one = told(&mut first, |e| e.event == "reach").await;
    let mut second = stream(&w, &c).await;
    let mut two = told(&mut second, |e| e.event == "reach").await;
    assert_eq!(two.len(), 1, "the first after hello: {two:?}");
    w.industry.hints_answer(None);
    let mut one = one;
    one.extend(told(&mut first, |e| e.event == "reach" && e.data["error"] == "").await);
    two.extend(told(&mut second, |e| e.event == "reach" && e.data["error"] == "").await);
    assert_eq!(reaches(&one), [UNREACHABLE, ""], "{one:?}");
    assert_eq!(reaches(&two), [UNREACHABLE, ""], "{two:?}");
    let mut third = stream(&w, &c).await;
    let three = told(&mut third, |e| e.event == "reach").await;
    assert_eq!(reaches(&three), [""], "{three:?}");
    assert_eq!(three.len(), 1, "the first after hello: {three:?}");
}

/// A stream that opens and drops at once is not told as back, and is asked
/// again after the waits, not at once; one that stays open is told as back
/// after `STEADY`.
#[tokio::test(start_paused = true)]
async fn industrys_stream_that_opens_and_drops_is_not_told_as_back() {
    let (w, c) = signed_in().await;
    w.industry.hints_answer(Some(Down::Unreachable));
    let mut live = stream(&w, &c).await;
    let mut said = told(&mut live, |e| e.event == "reach").await;
    w.industry.hints_answer(None);
    let before = w.industry.streams.load(std::sync::atomic::Ordering::SeqCst);
    let end = tokio::time::Instant::now() + std::time::Duration::from_secs(9);
    while tokio::time::Instant::now() < end {
        w.industry.hints_end();
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    said.extend(said_in(&mut live, std::time::Duration::from_millis(10)).await);
    let asks = w.industry.streams.load(std::sync::atomic::Ordering::SeqCst) - before;
    assert!(asks <= 5, "asked {asks} times in nine seconds");
    assert_eq!(reaches(&said), [UNREACHABLE], "{said:?}");
    asked(&w, before + asks + 1).await;
    let steady = tokio::time::Instant::now();
    said.extend(told(&mut live, |e| e.event == "reach" && e.data["error"] == "").await);
    assert!(
        steady.elapsed() >= std::time::Duration::from_secs(9),
        "{said:?}"
    );
    assert_eq!(reaches(&said), [UNREACHABLE, ""], "{said:?}");
}

/// A steady stream that then opens and drops at once, again and again, is
/// told as out of reach once the run has gone on for the hang (4 s), as an
/// unanswered ask is, though each ask opens it and hears the queue; and as
/// back once one stays open for `STEADY` (OB-98).
#[tokio::test(start_paused = true)]
async fn industrys_stream_that_was_steady_and_then_opens_and_drops_is_told() {
    let (w, c) = signed_in().await;
    let mut live = stream(&w, &c).await;
    asked(&w, 1).await;
    let mut said = said_in(&mut live, std::time::Duration::from_secs(11)).await;
    assert!(reaches(&said).is_empty(), "{said:?}");
    w.industry.hints_flap(true);
    w.industry.hints_end();
    let start = tokio::time::Instant::now();
    said.extend(told(&mut live, |e| e.event == "reach").await);
    assert!(
        start.elapsed() >= std::time::Duration::from_secs(4)
            && start.elapsed() < std::time::Duration::from_secs(5),
        "after {:?}: {said:?}",
        start.elapsed()
    );
    assert!(w.industry.streams.load(std::sync::atomic::Ordering::SeqCst) >= 4);
    w.industry.hints_flap(false);
    said.extend(told(&mut live, |e| e.event == "reach" && e.data["error"] == "").await);
    assert_eq!(reaches(&said), [UNREACHABLE, ""], "{said:?}");
}

/// Opens that drop at once, each after a slow read of the tickets, are
/// told as out of reach all the same: the time open is counted from when
/// the steady time starts, after the read, not from before it (OB-98).
#[tokio::test(start_paused = true)]
async fn industrys_stream_that_opens_and_drops_after_a_slow_read_is_told() {
    let (w, c) = signed_in().await;
    let mut live = stream(&w, &c).await;
    asked(&w, 1).await;
    let mut said = said_in(&mut live, std::time::Duration::from_secs(11)).await;
    assert!(reaches(&said).is_empty(), "{said:?}");
    // Each read takes 6 s: the one as the stream opens and the one for the
    // queue it sends, 12 s in all, more than `STEADY`, while the time from
    // the steady time's start to the drop is 6 s, less than it.
    w.industry.tickets_take(std::time::Duration::from_secs(6));
    w.industry.hints_flap(true);
    w.industry.hints_end();
    said.extend(told(&mut live, |e| e.event == "reach").await);
    w.industry.tickets_take(std::time::Duration::ZERO);
    w.industry.hints_flap(false);
    said.extend(told(&mut live, |e| e.event == "reach" && e.data["error"] == "").await);
    assert_eq!(reaches(&said), [UNREACHABLE, ""], "{said:?}");
}

/// One open that drops at once, then a stream that stays, is not told.
#[tokio::test(start_paused = true)]
async fn one_drop_of_industrys_stream_then_a_steady_one_is_not_told() {
    let (w, c) = signed_in().await;
    let mut live = stream(&w, &c).await;
    asked(&w, 1).await;
    let mut said = said_in(&mut live, std::time::Duration::from_secs(11)).await;
    w.industry.hints_flap(true);
    w.industry.hints_end();
    asked(&w, 2).await;
    w.industry.hints_flap(false);
    said.extend(said_in(&mut live, std::time::Duration::from_secs(30)).await);
    assert_eq!(
        w.industry.streams.load(std::sync::atomic::Ordering::SeqCst),
        3,
        "{said:?}"
    );
    assert!(reaches(&said).is_empty(), "{said:?}");
}

/// A page whose stream missed events, as it was slow to read, is told how
/// industry's stream stands now, not left with what it last heard.
#[tokio::test(start_paused = true)]
async fn a_page_that_lagged_is_told_how_industrys_stream_stands() {
    let (w, c) = signed_in().await;
    w.industry.hints_answer(Some(Down::Unreachable));
    let mut live = stream(&w, &c).await;
    let mut said = told(&mut live, |e| e.event == "reach").await;
    // The page reads nothing while a flood of events passes it by.
    for _ in 0..600 {
        w.app
            .hub
            .to_person(&own("alice"), "acme", obeya::live::News::Opened { at: 0 });
    }
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    said.extend(said_in(&mut live, std::time::Duration::from_secs(1)).await);
    assert_eq!(
        reaches(&said),
        [UNREACHABLE, UNREACHABLE],
        "after the flood"
    );
}
