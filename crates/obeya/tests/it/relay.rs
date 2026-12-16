//! A call of the room's view, relayed by industry's shell to Obeya's API
//! over industry's door: it carries the annex key and a frame session of
//! the person, and Obeya reads who is calling from that session alone,
//! trusting the door, never the view. A framed version Obeya does not
//! serve is answered with industry's relay word `reload`.

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::{Method, Request};
use serde_json::{Value, json};

use crate::common::{Ask, KEY, World};
use obeya_core::outcomes::Down;

const SESSION: &str = "x-industry-session";
const FRAMED: &str = "x-industry-framed";
const RELAY: &str = "x-industry-relay";

struct Answer {
    status: u16,
    headers: hyper::HeaderMap,
    body: Value,
}

/// A call as industry's door makes it: the method, the path under the
/// API root, and the headers given, with no cookie and no origin.
async fn door(
    w: &World,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> Answer {
    let mut req = Request::builder()
        .method(method)
        .uri(format!("/api/{path}"))
        .header("host", "obeya.example.org");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let b = body.map(|b| b.to_string()).unwrap_or_default();
    let r = std::sync::Arc::clone(&w.app)
        .handle(req.body(Full::new(Bytes::from(b))).unwrap())
        .await;
    let status = r.status().as_u16();
    let headers = r.headers().clone();
    let bytes = r.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Answer {
        status,
        headers,
        body,
    }
}

/// The headers of a call through the door, as `who`.
fn through(who: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![("x-industry-annex-key", KEY), (SESSION, who)]
}

#[tokio::test]
async fn a_call_through_the_door_is_the_person_its_frame_session_names() {
    let w = World::new();
    w.industry.set(Ask::Me, json!({"login": "Alice"}));
    let r = door(
        &w,
        Method::GET,
        "f/acme/state",
        &through("frame-relay-alice"),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.body["login"], "alice");
    let me = w.industry.calls(&Ask::Me);
    assert_eq!(me.len(), 1);
    assert_eq!(me[0].session.as_deref(), Some("frame-relay-alice"));
    // The factory's standing is asked as that session too.
    let access = w.industry.calls(&Ask::Access);
    assert_eq!(
        access.last().unwrap().session.as_deref(),
        Some("frame-relay-alice")
    );
}

#[tokio::test]
async fn the_person_is_asked_of_industry_once_while_the_session_lives() {
    let w = World::new();
    for _ in 0..3 {
        let r = door(
            &w,
            Method::GET,
            "f/acme/state",
            &through("frame-relay-alice"),
            None,
        )
        .await;
        assert_eq!(r.status, 200, "{}", r.body);
    }
    assert_eq!(w.industry.calls(&Ask::Me).len(), 1);
}

#[tokio::test]
async fn a_write_through_the_door_needs_no_page_origin() {
    let w = World::new();
    let r = door(
        &w,
        Method::PUT,
        "f/acme/anchors",
        &through("frame-relay-alice"),
        Some(json!({"tasks": true, "milestones": false})),
    )
    .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let state = door(
        &w,
        Method::GET,
        "f/acme/state",
        &through("frame-relay-alice"),
        None,
    )
    .await;
    assert_eq!(state.body["anchors"]["tasks"], true);
}

#[tokio::test]
async fn a_frame_session_without_the_key_is_no_one() {
    let w = World::new();
    for headers in [
        vec![(SESSION, "frame-relay-alice")],
        vec![
            ("x-industry-annex-key", "wrong"),
            (SESSION, "frame-relay-alice"),
        ],
        vec![("x-industry-annex-key", ""), (SESSION, "frame-relay-alice")],
    ] {
        let r = door(&w, Method::GET, "f/acme/state", &headers, None).await;
        assert_eq!(r.status, 401, "{headers:?}");
        let r = door(
            &w,
            Method::PUT,
            "f/acme/anchors",
            &headers,
            Some(json!({"tasks": true, "milestones": false})),
        )
        .await;
        assert_eq!(r.status, 403, "{headers:?}");
    }
    assert!(
        w.industry.calls(&Ask::Me).is_empty(),
        "nobody asked who it is"
    );
}

#[tokio::test]
async fn the_key_without_a_frame_session_is_no_one() {
    let w = World::new();
    for headers in [
        vec![("x-industry-annex-key", KEY)],
        vec![("x-industry-annex-key", KEY), (SESSION, "")],
    ] {
        let r = door(&w, Method::GET, "f/acme/state", &headers, None).await;
        assert_eq!(r.status, 401, "{headers:?}");
    }
}

#[tokio::test]
async fn a_frame_session_industry_does_not_know_is_asked_to_sign_in() {
    let w = World::new();
    w.industry.fail(Ask::Me, Down::SignIn);
    let r = door(
        &w,
        Method::GET,
        "f/acme/state",
        &through("frame-gone"),
        None,
    )
    .await;
    assert_eq!(r.status, 401, "{}", r.body);
}

#[tokio::test]
async fn a_frame_session_industry_ended_is_asked_to_sign_in_again() {
    let w = World::new();
    let r = door(
        &w,
        Method::GET,
        "f/acme/state",
        &through("frame-relay-alice"),
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    w.industry.reads_end("frame-relay-alice");
    w.clock.fetch_add(
        obeya::session::WHO_MS + 1,
        std::sync::atomic::Ordering::SeqCst,
    );
    let r = door(
        &w,
        Method::GET,
        "f/acme/state",
        &through("frame-relay-alice"),
        None,
    )
    .await;
    assert_eq!(r.status, 401, "{}", r.body);
}

#[tokio::test]
async fn a_cookie_cannot_stand_for_a_frame_session() {
    let w = World::new();
    let r = door(
        &w,
        Method::GET,
        "f/acme/state",
        &through("frame-relay-alice"),
        None,
    )
    .await;
    assert_eq!(r.status, 200);
    // Whatever the relayed session is kept under, no cookie reaches it.
    for cookie in [
        "obeya_session=frame-relay-alice",
        "obeya_session=door frame-relay-alice",
        "obeya_session=door:frame-relay-alice",
    ] {
        let r = door(&w, Method::GET, "f/acme/state", &[("cookie", cookie)], None).await;
        assert_eq!(r.status, 401, "{cookie}");
    }
}

#[tokio::test]
async fn a_framed_version_this_obeya_does_not_serve_answers_reload() {
    let w = World::new();
    let mut headers = through("frame-relay-alice");
    headers.push((FRAMED, "0.0.1"));
    for (method, path, body) in [
        (Method::GET, "f/acme/state", None),
        (
            Method::PUT,
            "f/acme/anchors",
            Some(json!({"tasks": true, "milestones": false})),
        ),
        (Method::GET, "f/acme/live", None),
    ] {
        let r = door(&w, method, path, &headers, body).await;
        assert_eq!(r.status, 409, "{path}");
        assert_eq!(r.headers[RELAY], "reload", "{path}");
    }
    // Nothing was written.
    let state = door(
        &w,
        Method::GET,
        "f/acme/state",
        &through("frame-relay-alice"),
        None,
    )
    .await;
    assert_eq!(state.body["anchors"]["tasks"], false);
}

#[tokio::test]
async fn the_framed_version_this_obeya_serves_is_answered_with_or_without_a_leading_v() {
    let w = World::new();
    let with_v = format!("v{}", env!("CARGO_PKG_VERSION"));
    for framed in [env!("CARGO_PKG_VERSION"), with_v.as_str()] {
        let mut headers = through("frame-relay-alice");
        headers.push((FRAMED, framed));
        let r = door(&w, Method::GET, "f/acme/state", &headers, None).await;
        assert_eq!(r.status, 200, "{framed}: {}", r.body);
        assert!(r.headers.get(RELAY).is_none(), "{framed}");
    }
    let near = format!("V{}", env!("CARGO_PKG_VERSION"));
    let mut headers = through("frame-relay-alice");
    headers.push((FRAMED, near.as_str()));
    let r = door(&w, Method::GET, "f/acme/state", &headers, None).await;
    assert_eq!(r.status, 409);
    assert_eq!(r.headers[RELAY], "reload");
}

#[tokio::test]
async fn the_framed_version_this_obeya_serves_is_answered() {
    let w = World::new();
    let mut headers = through("frame-relay-alice");
    headers.push((FRAMED, env!("CARGO_PKG_VERSION")));
    let r = door(&w, Method::GET, "f/acme/state", &headers, None).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert!(r.headers.get(RELAY).is_none());
}

#[tokio::test]
async fn a_call_that_names_more_than_one_framed_version_is_refused() {
    let w = World::new();
    let own = env!("CARGO_PKG_VERSION");
    for pair in [[own, own], [own, "0.0.1"], ["0.0.1", own]] {
        let mut headers = through("frame-relay-alice");
        headers.push((FRAMED, pair[0]));
        headers.push((FRAMED, pair[1]));
        let r = door(
            &w,
            Method::PUT,
            "f/acme/anchors",
            &headers,
            Some(json!({"tasks": true, "milestones": false})),
        )
        .await;
        assert_eq!(r.status, 400, "{pair:?}");
        assert!(
            r.headers.get(RELAY).is_none(),
            "{pair:?}: not a newer version"
        );
    }
    let state = door(
        &w,
        Method::GET,
        "f/acme/state",
        &through("frame-relay-alice"),
        None,
    )
    .await;
    assert_eq!(state.body["anchors"]["tasks"], false, "nothing was written");
}

/// A new chat of the person's in factory `f`, made through the door.
async fn chat_in(w: &World, f: &str) -> String {
    let r = door(
        w,
        Method::POST,
        &format!("f/{f}/chats"),
        &through("frame-relay-alice"),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, 201, "{f}: {}", r.body);
    r.body["chat"]["cid"].as_str().unwrap().to_owned()
}

/// The ids of the chats the person has in factory `f`, read from the
/// factory's state through the door.
async fn chats_in(w: &World, f: &str) -> Vec<String> {
    let r = door(
        w,
        Method::GET,
        &format!("f/{f}/state"),
        &through("frame-relay-alice"),
        None,
    )
    .await;
    assert_eq!(r.status, 200, "{f}: {}", r.body);
    r.body["chats"]
        .as_array()
        .unwrap_or_else(|| panic!("{f}: no chats in {}", r.body))
        .iter()
        .map(|c| c["cid"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_call_through_the_door_reaches_no_route_outside_a_factory() {
    let w = World::new();
    let acme = chat_in(&w, "acme").await;
    let beta = chat_in(&w, "beta").await;
    for (method, path, body) in [
        (
            Method::POST,
            "history/clear",
            Some(json!({"confirm": "clear"})),
        ),
        (Method::POST, "signout", Some(json!({}))),
        (Method::GET, "me", None),
        (
            Method::POST,
            "session",
            Some(json!({"code": "c", "verifier": "v".repeat(43)})),
        ),
        (Method::GET, "f", None),
        (Method::GET, "f//chats", None),
    ] {
        let r = door(&w, method, path, &through("frame-relay-alice"), body).await;
        assert_eq!(r.status, 404, "{path}: {}", r.body);
    }
    // Nothing was cleared, in either factory, and the session lives.
    assert!(w.industry.calls(&Ask::SignOut).is_empty());
    assert!(w.industry.calls(&Ask::Take).is_empty());
    for (f, cid) in [("acme", &acme), ("beta", &beta)] {
        let chats = chats_in(&w, f).await;
        assert!(chats.contains(cid), "{f}: {chats:?}");
    }
}
