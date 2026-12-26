//! The `Random` port: session ids come from the secure source the app is
//! handed, the system's by default, and a test can pin one.

use std::sync::Arc;

use base64::Engine as _;
use hyper::Method;
use obeya::random::System;
use obeya::session::Sessions;
use obeya_port::random::{Failed, Random};
use serde_json::json;

use crate::common::{Ask, NOW, World, own};

/// A source that fills every byte with its one byte, or fails.
struct Pinned(Option<u8>);

impl Random for Pinned {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Failed> {
        let b = self.0.ok_or(Failed)?;
        bytes.fill(b);
        Ok(())
    }
}

/// The world with its app's secure source replaced by `from`.
fn world_with(from: Pinned) -> World {
    let w = World::new();
    let app = Arc::into_inner(w.app)
        .expect("the world holds its app alone")
        .with_random(Arc::new(from));
    World {
        app: Arc::new(app),
        ..w
    }
}

async fn sign_in(w: &World) -> crate::common::Got {
    w.industry.set(Ask::Take, json!({"session": "frame-1"}));
    w.industry.set(Ask::Me, json!({"login": "alice"}));
    w.call(
        Method::POST,
        "/api/session",
        Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
        None,
    )
    .await
}

#[tokio::test]
async fn a_session_id_is_pinned_through_the_fake() {
    let w = world_with(Pinned(Some(7)));
    let r = sign_in(&w).await;
    assert_eq!(r.status, 200, "{}", r.text);
    let id = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([7u8; 32]);
    let cookie = r.headers["set-cookie"].to_str().unwrap();
    assert!(
        cookie.starts_with(&format!("obeya_session={id};")),
        "{cookie}"
    );
    let me = w
        .call(
            Method::GET,
            "/api/me",
            None,
            Some(&format!("obeya_session={id}")),
        )
        .await;
    assert_eq!(me.body["login"], "alice");
}

#[tokio::test]
async fn a_source_that_fails_starts_no_session() {
    let w = world_with(Pinned(None));
    let r = sign_in(&w).await;
    assert_eq!(r.status, 500, "{}", r.text);
    assert!(r.headers.get("set-cookie").is_none());
}

#[test]
fn the_system_source_gives_ids_nobody_repeats() {
    let sessions = Sessions::default();
    let a = sessions
        .start(&System, &own("alice"), "frame-a", NOW)
        .unwrap();
    let b = sessions
        .start(&System, &own("alice"), "frame-b", NOW)
        .unwrap();
    assert_eq!(a.len(), 43);
    assert_ne!(a, b);
    assert!(sessions.get(&a, NOW).is_some() && sessions.get(&b, NOW).is_some());
}

/// `App::with_random` is a seam for tests: the program keeps the system
/// source `App::new` holds, so main.rs never hands the app another.
#[test]
fn the_program_never_replaces_the_system_source() {
    let main = include_str!("../../src/main.rs");
    assert!(
        !main.contains("with_random"),
        "main.rs calls App::with_random, which is for tests only"
    );
}
