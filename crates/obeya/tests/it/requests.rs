//! The page API's requests, each read into its route's type (Q13): a body
//! that does not read is refused with a 400 in the route's words, and
//! nothing is asked of industry, kept or moved for it. One test a route.

use hyper::Method;
use obeya_port::store::Lines as _;
use serde_json::{Value, json};

use crate::common::{Ask, World, own};

const F: &str = "/api/f/acme";
const NOT_READ: &str = "The request does not read as the page sends it.";

async fn signed_in() -> (World, String) {
    let w = World::new();
    let c = w.sign_in("alice").await;
    (w, c)
}

async fn new_chat(w: &World, c: &str) -> (String, u64) {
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
    (cid, r.body["chat"]["version"].as_u64().unwrap())
}

/// A chat that stands on its own: a blank one is answered again by the
/// next `POST /chats`, so a test that needs two chats tells each one a
/// line before making the next.
async fn said_chat(w: &World, c: &str) -> String {
    let (cid, v) = new_chat(w, c).await;
    w.model.says("A line for the chat.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "room", "files": [], "version": v})),
            Some(c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    cid
}

/// Each of `bodies` to `path` is a 400 that says `why`.
async fn refused(
    w: &World,
    c: Option<&str>,
    method: Method,
    path: &str,
    bodies: &[Value],
    why: &str,
) {
    for b in bodies {
        let r = w.call(method.clone(), path, Some(b.clone()), c).await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (400, Some(why)),
            "{method} {path} {b}: {}",
            r.text
        );
    }
}

/// The chat as it is now: its version and how many lines it has.
async fn as_it_is(w: &World, c: &str, cid: &str) -> (u64, usize) {
    let r = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    (
        r.body["chat"]["version"].as_u64().unwrap(),
        r.body["lines"].as_array().unwrap().len(),
    )
}

#[tokio::test]
async fn a_body_that_is_not_an_object_is_refused_on_every_route() {
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    for (method, path) in [
        (Method::POST, "/api/session".to_owned()),
        (Method::POST, "/api/history/clear".to_owned()),
        (Method::POST, format!("{F}/releases/apply")),
        (Method::POST, format!("{F}/chats/{cid}/say")),
        (Method::POST, format!("{F}/t/431/act")),
    ] {
        for b in [json!([1]), json!("x"), json!(1), json!(null)] {
            let r = w
                .call(method.clone(), &path, Some(b.clone()), Some(&c))
                .await;
            assert_eq!(
                (r.status, r.body["error"].as_str()),
                (400, Some("The request must be a JSON object.")),
                "{path} {b}"
            );
        }
    }
    assert!(w.industry.calls(&Ask::Apply).is_empty());
    assert!(w.industry.calls(&Ask::Press(431)).is_empty());
}

#[tokio::test]
async fn a_sign_in_that_does_not_read_is_refused() {
    let w = World::new();
    let bodies = [
        json!({}),
        json!({"code": "abc"}),
        json!({"verifier": "v".repeat(43)}),
        json!({"code": 5, "verifier": "v".repeat(43)}),
        json!({"code": "abc", "verifier": null}),
    ];
    refused(&w, None, Method::POST, "/api/session", &bodies, NOT_READ).await;
    assert!(w.industry.calls(&Ask::Take).is_empty());
}

#[tokio::test]
async fn a_clearing_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    let bodies = [
        json!({}),
        json!({"confirm": true}),
        json!({"confirm": "yes"}),
    ];
    let why = "Clearing needs its confirmation.";
    refused(
        &w,
        Some(&c),
        Method::POST,
        "/api/history/clear",
        &bodies,
        why,
    )
    .await;
    assert_eq!(as_it_is(&w, &c, &cid).await.0, 1);
}

#[tokio::test]
async fn a_release_press_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let bodies = [json!({}), json!({"kind": 1}), json!({"kind": null})];
    let why = "A release press names a minor or a patch.";
    for step in ["prepare", "release"] {
        let path = format!("{F}/releases/{step}");
        refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    }
    assert!(w.industry.calls(&Ask::Prepare).is_empty());
    assert!(w.industry.calls(&Ask::Release).is_empty());
}

#[tokio::test]
async fn a_move_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let bodies = [
        json!({"to": "next", "at": 0}),
        json!({"pin": [431], "to": "next", "at": 0}),
        json!({"pin": {"issue": 431}, "to": 2, "at": 0}),
        json!({"pin": {"issue": 431}, "to": "next", "at": -1}),
        json!({"pin": {"issue": 431}, "to": "next", "at": 1.5}),
        json!({"pin": {"issue": 431}, "to": "next", "at": 0, "basis": 7}),
    ];
    let why = "A move names a ticket or an epic and a release.";
    let path = format!("{F}/releases/move");
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    assert!(w.industry.calls(&Ask::Move).is_empty());
}

#[tokio::test]
async fn a_press_on_a_ticket_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let bodies = [
        json!({}),
        json!({"kind": 5}),
        json!({"kind": "answer"}),
        json!({"kind": "answer", "choice": 1}),
    ];
    let path = format!("{F}/t/431/act");
    refused(
        &w,
        Some(&c),
        Method::POST,
        &path,
        &bodies,
        "That is not a press.",
    )
    .await;
    assert!(w.industry.calls(&Ask::Press(431)).is_empty());
    assert!(w.industry.calls(&Ask::Ticket(431)).is_empty());
}

#[tokio::test]
async fn a_reply_whose_words_are_not_text_is_refused_as_a_reply() {
    let (w, c) = signed_in().await;
    let bodies = [
        json!({"kind": "reply"}),
        json!({"kind": "reply", "text": 5}),
        json!({"kind": "reply", "text": ["Go on."]}),
    ];
    let path = format!("{F}/t/431/act");
    let why = "A reply to the planner is 1 to 4000 characters.";
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    assert!(w.industry.calls(&Ask::Press(431)).is_empty());
}

#[tokio::test]
async fn a_close_that_does_not_read_is_refused_with_its_fields_sentence() {
    let (w, c) = signed_in().await;
    let path = format!("{F}/t/431/act");
    let bodies = [json!({"kind": "close", "reason": "completed", "note": 5})];
    refused(
        &w,
        Some(&c),
        Method::POST,
        &path,
        &bodies,
        "A note is text.",
    )
    .await;
    let bodies = [json!({"kind": "close", "reason": "duplicate", "of": "12"})];
    let why = "Name the ticket it duplicates.";
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    assert!(w.industry.calls(&Ask::Close(431)).is_empty());
}

#[tokio::test]
async fn anchors_that_do_not_read_are_refused() {
    let (w, c) = signed_in().await;
    let bodies = [
        json!({}),
        json!({"tasks": true}),
        json!({"tasks": "yes", "milestones": false}),
    ];
    let path = format!("{F}/anchors");
    refused(&w, Some(&c), Method::PUT, &path, &bodies, NOT_READ).await;
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(
        state.body["anchors"],
        json!({"tasks": false, "milestones": false})
    );
}

#[tokio::test]
async fn a_message_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    let path = format!("{F}/chats/{cid}/say");
    let why = "The request names no version of the chat.";
    let bodies = [
        json!({"text": "hi", "files": []}),
        json!({"text": "hi", "files": [], "version": "1"}),
        json!({"text": "hi", "files": [], "version": 4_294_967_296_u64}),
    ];
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    let bodies = [
        json!({"text": "hi", "version": v}),
        json!({"files": [], "version": v}),
        json!({"text": 5, "files": [], "version": v}),
        json!({"text": "hi", "files": [7], "version": v}),
    ];
    refused(&w, Some(&c), Method::POST, &path, &bodies, NOT_READ).await;
    assert_eq!(as_it_is(&w, &c, &cid).await, (v, 0));
}

#[tokio::test]
async fn a_choice_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    let path = format!("{F}/chats/{cid}/choose");
    let bodies = [
        json!({"choice": "yes", "version": v}),
        json!({"seq": 1, "version": v}),
        json!({"seq": "1", "choice": "yes", "version": v}),
        json!({"seq": 1, "choice": 2, "version": v}),
    ];
    let why = "A choice names its line and its choice.";
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    assert_eq!(as_it_is(&w, &c, &cid).await, (v, 0));
}

#[tokio::test]
async fn a_press_in_a_line_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    let path = format!("{F}/chats/{cid}/press");
    let bodies = [json!({"version": v}), json!({"seq": -1, "version": v})];
    refused(
        &w,
        Some(&c),
        Method::POST,
        &path,
        &bodies,
        "A press names its line.",
    )
    .await;
    assert_eq!(as_it_is(&w, &c, &cid).await, (v, 0));
}

#[tokio::test]
async fn a_draft_change_that_does_not_read_is_refused_and_moves_no_version() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    let path = format!("{F}/chats/{cid}/draft");
    let bodies = [
        json!({"split": "yes", "subs": [], "version": v}),
        json!({"split": true, "subs": [true, 1], "version": v}),
        json!({"split": true, "subs": {"0": true}, "version": v}),
    ];
    refused(&w, Some(&c), Method::PATCH, &path, &bodies, NOT_READ).await;
    assert_eq!(as_it_is(&w, &c, &cid).await, (v, 0));
}

#[tokio::test]
async fn a_filing_or_a_keeping_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    let why = "The request names no version of the chat.";
    let bodies = [json!({}), json!({"version": null}), json!({"version": -1})];
    for rest in ["draft/file", "draft/keep"] {
        let path = format!("{F}/chats/{cid}/{rest}");
        refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    }
    assert!(w.industry.calls(&Ask::File).is_empty());
    assert_eq!(as_it_is(&w, &c, &cid).await, (v, 0));
}

#[tokio::test]
async fn a_pin_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    let path = format!("{F}/chats/{cid}/pin");
    let bodies = [json!({}), json!({"on": "true"}), json!({"on": 1})];
    refused(&w, Some(&c), Method::POST, &path, &bodies, NOT_READ).await;
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(state.body["pins"], json!([]));
}

#[tokio::test]
async fn a_file_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    let path = format!("{F}/chats/{cid}/files");
    let bodies = [json!({"data": "AAAA"}), json!({"name": 5, "data": "AAAA"})];
    let why = "A file needs a plain name.";
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    let bodies = [
        json!({"name": "a.png"}),
        json!({"name": "a.png", "data": null}),
        json!({"name": "a.png", "data": 5}),
    ];
    let why = "The file did not arrive whole.";
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
}

/// A file and a debug output one byte over their limits pass the body
/// limit of their routes and are refused in their own sentences, the same
/// bytes as before the sentences were built from the limits; any other
/// route takes 64 KiB.
#[tokio::test]
async fn a_file_or_an_output_over_its_limit_is_refused_in_its_sentence() {
    use base64::Engine as _;
    let mut site = crate::common::site();
    site.obeya.experimental = true;
    let w = World::with_site(site);
    let c = w.sign_in("alice").await;
    let (cid, _) = new_chat(&w, &c).await;
    let data = base64::engine::general_purpose::STANDARD.encode(vec![0u8; (10 << 20) + 1]);
    let file = json!({"name": "big.bin", "data": data});
    let path = format!("{F}/chats/{cid}/files");
    let r = w.call(Method::POST, &path, Some(file), Some(&c)).await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (413, Some("A file may be at most 10 MB.")),
        "{}",
        r.text
    );
    let output = "x".repeat((2 << 20) + 1);
    let report = json!({"title": "t", "expected": "a", "instead": "", "body": output});
    let path = format!("{F}/t/431/report");
    let why = "The debug output is longer than 960 KiB.";
    refused(&w, Some(&c), Method::POST, &path, &[report], why).await;
    assert!(w.industry.calls(&Ask::Report).is_empty());
    let big = json!({"name": "ship", "text": "x".repeat(64 << 10)});
    let path = format!("{F}/commands");
    let r = w.call(Method::POST, &path, Some(big), Some(&c)).await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (413, Some("That is more than one press may send.")),
        "{}",
        r.text
    );
}

/// Upload data: `n` zero bytes, base64 as the page sends them.
fn upload_data(n: usize) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(vec![0u8; n])
}

/// `n` kept files of `size` bytes each in the chat, as the cap counts
/// them, without an upload apiece.
fn seed_files(w: &World, cid: &str, n: usize, size: u64, tag: &str) {
    for i in 0..n {
        w.store
            .seed_file(&own("alice"), cid, &format!("{tag}{i:04}"), "a.txt", size);
    }
}

#[tokio::test]
async fn a_person_at_the_file_cap_is_refused_in_their_sentence() {
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    seed_files(&w, &cid, obeya_core::decide::limits::FILES_KEPT, 3, "f");
    let path = format!("{F}/chats/{cid}/files");
    let file = json!({"name": "a.txt", "data": upload_data(3)});
    let r = w.call(Method::POST, &path, Some(file), Some(&c)).await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (
            413,
            Some("You keep 200 files already. Delete a chat to free room.")
        ),
        "{}",
        r.text
    );
    // The refusal comes before any row or byte: the cap alone is kept.
    assert_eq!(
        w.store.holding(&own("alice")).unwrap().files,
        obeya_core::decide::limits::FILES_KEPT as u64
    );
}

#[tokio::test]
async fn the_last_file_under_the_file_cap_is_kept() {
    let (w, c) = signed_in().await;
    let (cid, _) = new_chat(&w, &c).await;
    seed_files(&w, &cid, obeya_core::decide::limits::FILES_KEPT - 1, 3, "f");
    let path = format!("{F}/chats/{cid}/files");
    let file = json!({"name": "a.txt", "data": upload_data(3)});
    let r = w.call(Method::POST, &path, Some(file), Some(&c)).await;
    assert_eq!(
        (r.status, r.body["file"]["name"].as_str()),
        (201, Some("a.txt")),
        "{}",
        r.text
    );
    assert_eq!(
        w.store.holding(&own("alice")).unwrap().files,
        obeya_core::decide::limits::FILES_KEPT as u64
    );
}

#[tokio::test]
async fn a_person_at_the_bytes_cap_is_refused_in_their_sentence() {
    let (w, c) = signed_in().await;
    let cid = said_chat(&w, &c).await;
    let mib = 1 << 20;
    // The cap full: 200 MiB in twenty rows of ten.
    seed_files(&w, &cid, 20, 10 * mib, "b");
    let path = format!("{F}/chats/{cid}/files");
    let file = json!({"name": "one.txt", "data": upload_data(1)});
    let r = w.call(Method::POST, &path, Some(file), Some(&c)).await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (
            413,
            Some("You keep 200 MB of files already. Delete a chat to free room.")
        ),
        "{}",
        r.text
    );
    // One row short of the cap: the last byte lands on it, and the byte
    // after it is over.
    let cid2 = said_chat(&w, &c).await;
    assert_ne!(cid, cid2, "two chats, not the blank one twice");
    let d = w
        .call(
            Method::DELETE,
            &format!("{F}/chats/{cid}"),
            Some(json!({"log": false, "answers_ask": false})),
            Some(&c),
        )
        .await;
    assert_eq!(d.status, 200, "{}", d.text);
    seed_files(&w, &cid2, 19, 10 * mib, "b");
    w.store
        .seed_file(&own("alice"), &cid2, "br", "b.bin", 10 * mib - 1);
    let file = json!({"name": "one.txt", "data": upload_data(1)});
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid2}/files"),
            Some(file),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    let file = json!({"name": "two.txt", "data": upload_data(2)});
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid2}/files"),
            Some(file),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (
            413,
            Some("You keep 200 MB of files already. Delete a chat to free room.")
        ),
        "{}",
        r.text
    );
}

#[tokio::test]
async fn removing_a_chat_frees_the_room() {
    let (w, c) = signed_in().await;
    let cid1 = said_chat(&w, &c).await;
    let cid2 = said_chat(&w, &c).await;
    assert_ne!(cid1, cid2, "two chats, not the blank one twice");
    seed_files(&w, &cid1, 100, 1, "a");
    seed_files(&w, &cid2, 100, 1, "b");
    let path = format!("{F}/chats/{cid1}/files");
    let file = json!({"name": "n.txt", "data": upload_data(1)});
    let r = w.call(Method::POST, &path, Some(file), Some(&c)).await;
    assert_eq!(r.status, 413, "{}", r.text);
    let d = w
        .call(
            Method::DELETE,
            &format!("{F}/chats/{cid2}"),
            Some(json!({"log": false, "answers_ask": false})),
            Some(&c),
        )
        .await;
    assert_eq!(d.status, 200, "{}", d.text);
    let file = json!({"name": "n.txt", "data": upload_data(1)});
    let r = w.call(Method::POST, &path, Some(file), Some(&c)).await;
    assert_eq!(r.status, 201, "{}", r.text);
}

#[tokio::test]
async fn an_upload_that_cannot_be_counted_is_refused_as_full() {
    let w = World::over_real_store();
    let c = w.sign_in("alice").await;
    let (cid, _) = new_chat(&w, &c).await;
    let path = format!("{F}/chats/{cid}/files");
    let file = json!({"name": "a.txt", "data": upload_data(3)});
    let r = w
        .call(Method::POST, &path, Some(file.clone()), Some(&c))
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    crate::store::break_files(w.real(), "alice");
    let r = w.call(Method::POST, &path, Some(file), Some(&c)).await;
    // A total that cannot be read is more than any cap: the cap fails
    // closed, and nothing new is kept for it.
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (
            413,
            Some("You keep 200 files already. Delete a chat to free room.")
        ),
        "{}",
        r.text
    );
    let p = w.real().person(&own("alice")).unwrap();
    let kept = std::fs::read_dir(p.root().join("files"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(kept, 1, "only the kept file's bytes are on the disk");
    assert_eq!(crate::store::files_rows_kept(w.real(), "alice"), 1);
}

#[tokio::test]
async fn a_removal_that_does_not_read_is_refused_and_removes_nothing() {
    let (w, c) = signed_in().await;
    let (cid, v) = new_chat(&w, &c).await;
    let path = format!("{F}/chats/{cid}");
    let bodies = [
        json!({}),
        json!({"log": false}),
        json!({"log": "no", "answers_ask": false}),
    ];
    refused(&w, Some(&c), Method::DELETE, &path, &bodies, NOT_READ).await;
    assert_eq!(as_it_is(&w, &c, &cid).await, (v, 0));
}

#[tokio::test]
async fn a_comment_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let path = format!("{F}/t/418/comment");
    let bodies = [
        json!({"answers_ask": true}),
        json!({"text": 5, "answers_ask": true}),
    ];
    let why = "A comment needs words, and not too many.";
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    let bodies = [
        json!({"text": "per account"}),
        json!({"text": "per account", "answers_ask": "yes"}),
    ];
    refused(&w, Some(&c), Method::POST, &path, &bodies, NOT_READ).await;
    assert!(w.industry.calls(&Ask::Comment(418)).is_empty());
}

#[tokio::test]
async fn a_report_that_does_not_read_is_refused() {
    let mut site = crate::common::site();
    site.obeya.experimental = true;
    let w = World::with_site(site);
    let c = w.sign_in("alice").await;
    let path = format!("{F}/t/431/report");
    let each = [
        (
            json!({"expected": "a", "instead": "", "body": "out"}),
            "The title must be one line of 1 to 200 characters.",
        ),
        (
            json!({"title": "t", "expected": 5, "instead": "", "body": "out"}),
            "Say what you expected, in at most 4000 characters.",
        ),
        (
            json!({"title": "t", "expected": "a", "body": "out"}),
            "Say what happened instead in at most 4000 characters.",
        ),
        (
            json!({"title": "t", "expected": "a", "instead": 5, "body": "out"}),
            "Say what happened instead in at most 4000 characters.",
        ),
        (
            json!({"title": "t", "expected": "a", "instead": "", "body": null}),
            "The debug output is missing.",
        ),
    ];
    for (b, why) in each {
        refused(&w, Some(&c), Method::POST, &path, &[b], why).await;
    }
    assert!(w.industry.calls(&Ask::Report).is_empty());
}

#[tokio::test]
async fn a_command_that_does_not_read_is_refused() {
    let (w, c) = signed_in().await;
    let path = format!("{F}/commands");
    let bodies = [json!({"name": "ship"}), json!({"name": "ship", "text": 5})];
    let why = "A command needs what it does, in at most 2000 characters.";
    refused(&w, Some(&c), Method::POST, &path, &bodies, why).await;
    let shared = json!({"name": "ship", "text": "Ship it.", "shared": "yes"});
    refused(&w, Some(&c), Method::POST, &path, &[shared], NOT_READ).await;
    // A name that is not text is refused as a name that does not hold.
    let name = "Use lowercase letters, digits and dashes, and a name not built in.";
    for b in [
        json!({"text": "Ship it."}),
        json!({"name": 5, "text": "Ship it."}),
    ] {
        let r = w.call(Method::POST, &path, Some(b.clone()), Some(&c)).await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (409, Some(name)),
            "{b}"
        );
    }
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    let own = state.body["commands"].as_array().unwrap();
    assert!(!own.iter().any(|x| x["name"] == "ship"), "{own:?}");
}

#[tokio::test]
async fn a_share_that_does_not_read_is_refused_and_shares_nothing() {
    let (w, c) = signed_in().await;
    let r = w
        .call(
            Method::POST,
            &format!("{F}/commands"),
            Some(json!({"name": "ship", "text": "Ship it."})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    let path = format!("{F}/commands/ship");
    let bodies = [json!({}), json!({"shared": "true"})];
    refused(&w, Some(&c), Method::PATCH, &path, &bodies, NOT_READ).await;
    let state = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    let cmd = state.body["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["name"] == "ship")
        .cloned();
    assert_eq!(cmd.map(|x| x["shared"].clone()), Some(json!(false)));
}
