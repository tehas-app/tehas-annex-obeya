//! The copy of the store from before goes on its day in a program that runs,
//! whether or not anybody uses it. Where it cannot, nobody hears a past day.

use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::time::Duration;

use hyper::Method;
use serde_json::json;

use crate::world::{Got, World};

const CID: &str = "h2j4k6m8n";
const NEXT_CID: &str = "h2j4k6m8p";

fn raised() -> World {
    World::raised(&[
        ("person-1", CID, "Wombats walk at dusk."),
        ("person-2", NEXT_CID, "Emus run at dawn."),
    ])
}

/// Nobody signs in and nobody asks for anything.
#[tokio::test(start_paused = true)]
async fn the_copy_goes_on_its_day_in_a_program_that_nobody_uses() {
    let w = raised();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let stopped = async {
        let _ = stopped.await;
    };
    let serve = tokio::spawn(Arc::clone(&w.app).serve(listener, stopped, Duration::ZERO));
    let is_there = || w.state().join("obeya.db.before-2").exists();
    let hours = async |n: u64| {
        for _ in 0..n {
            tokio::time::sleep(Duration::from_secs(3600)).await;
            w.app.settled().await;
        }
    };
    w.day(29);
    hours(3).await;
    assert!(is_there());
    assert_eq!(w.logged("").len(), 0);
    w.day(31);
    hours(2).await;
    assert!(!is_there());
    assert_eq!(w.logged("obeya.db.before-2").len(), 1);
    hours(3).await;
    assert_eq!(w.logged("").len(), 1, "it is said once");
    stop.send(()).unwrap();
    serve.await.unwrap();
}

/// Each press of person-1's after which something of theirs is in the copy.
async fn presses(w: &World, cookie: &str) -> Vec<Got> {
    let remove = json!({"log": false, "answers_ask": false});
    let unshare = json!({"shared": false});
    let clear = json!({"confirm": "clear"});
    let mut all = Vec::new();
    for (method, path, ask) in [
        (Method::DELETE, format!("chats/{CID}"), Some(remove.clone())),
        (Method::DELETE, format!("chats/{CID}"), Some(remove)),
        (Method::PATCH, "commands/check".to_owned(), Some(unshare)),
        (Method::DELETE, "commands/check".to_owned(), None),
        (Method::POST, "history/clear".to_owned(), Some(clear)),
    ] {
        let path = format!("/api/f/acme/{path}");
        all.push(w.call(method, &path, ask, cookie).await);
    }
    all
}

/// By the rights of its folder the copy cannot be removed, and by its own
/// nothing goes out of it.
#[tokio::test]
async fn a_copy_that_is_there_past_its_day_is_said_without_one() {
    let w = raised();
    let cookie = w.sign_in("old-person-1").await.cookie();
    let folder = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(w.state(), mode).unwrap();
    };
    w.copy_is(0o400);
    folder(0o500);
    w.day(75);
    let said = presses(&w, &cookie).await;
    let refused = std::fs::remove_file(w.state().join("obeya.db.before-2")).unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(w.copy_holds(CID));
    w.sign_in("old-person-1").await;
    w.sign_in("old-person-2").await;
    folder(0o700);
    for r in said {
        let told = if r.status == 404 { "error" } else { "notice" };
        let words = r.body[told].as_str().expect("they hear of the copy");
        let last = words.rsplit_once(" may still hold ").expect("so").1;
        let all = ["it.", "them.", "something of yours."];
        assert!(all.contains(&last), "{words}");
    }
    let of_copy = w.logged("obeya.db.before-2");
    assert_eq!(of_copy.len(), 1, "{of_copy:?}");
}

/// The day comes while Obeya runs, and the first press meets it.
#[tokio::test]
async fn a_press_after_its_day_hears_of_no_copy() {
    let w = raised();
    let cookie = w.sign_in("old-person-1").await.cookie();
    w.copy_is(0o400);
    w.day(75);
    let said = presses(&w, &cookie).await;
    assert!(!w.state().join("obeya.db.before-2").exists());
    for r in said {
        let words = r.body.to_string();
        assert!(!words.contains("copy"), "{words}");
    }
}
