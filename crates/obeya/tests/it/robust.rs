//! The spec's non-functional requirements (section 15) on the server: a
//! failed or cut turn, industry out of reach, writes from the page only,
//! the cookie and the CSP, logs, the store's schema version, search time
//! and one upstream stream per factory and person.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use hyper::Method;
use obeya_core::answers::Verbatim;
use obeya_core::asks::{AsCame, DraftKind, MoveAsk, Place, ReleaseKind};
use obeya_core::decide::releases::Slot;
use obeya_core::outcomes::{Down, Fail, Refusal, Why};
use obeya_port::store::{Chat, ChatKind, Draft, LineData, Speaker, StoredDraft};
use obeya_store::SqliteStore;
use serde_json::{Value, json};

use crate::common::{self, Ask, NOW, Sent, TestDir, URL, World, site};
use crate::store::{break_lines, later_line, many_chats};

const F: &str = "/api/f/acme";
const NOT_FROM_PAGE: &str = "This press must come from the page itself.";
const DOWN: &str = "Obeya cannot reach the factory's records just now. Try again soon.";

fn chat(cid: &str) -> Chat {
    Chat {
        cid: cid.to_owned(),
        factory: "acme".to_owned(),
        helper: "Puolukka".to_owned(),
        title: None,
        kind: ChatKind::Wizard,
        ticket: None,
        draft: None,
        kept: false,
        filed: None,
        pinned_at: None,
        unread: None,
        at: 1,
        version: 1,
    }
}

async fn new_chat(w: &World, c: &str) -> (String, Value) {
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(c),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    (
        r.body["chat"]["cid"].as_str().unwrap().to_owned(),
        r.body["chat"]["version"].clone(),
    )
}

async fn lines(w: &World, c: &str, cid: &str) -> Vec<Value> {
    w.call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(c))
        .await
        .body["lines"]
        .as_array()
        .unwrap()
        .clone()
}

// ---------------------------------------------------------------- industry's bytes

/// A yes whose bytes are not JSON is a failure, never an empty answer: an
/// empty body, a cut-short document and a proxy's page each fail as
/// unreadable, while a truly empty document is industry's answer, read as
/// it came. A no whose body cannot be read is still the no.
#[test]
fn an_unreadable_yes_is_a_failure_never_an_empty_answer() {
    use obeya_adapters::industry::read;
    let unreadable: [&[u8]; 4] = [
        b"",
        b"{\"api\": 2, \"issue\"",
        b"<html>Bad gateway</html>",
        b"\xff",
    ];
    for bytes in unreadable {
        let shown = String::from_utf8_lossy(bytes);
        assert_eq!(Verbatim::parse(bytes), Err(Fail::Unreadable), "{shown}");
        assert_eq!(read::ticket(200, bytes), Err(Fail::Unreadable), "{shown}");
        assert_eq!(read::ticket(201, bytes), Err(Fail::Unreadable), "{shown}");
        assert_eq!(read::me(200, bytes), Err(Fail::Unreadable), "{shown}");
    }
    // Truly empty: JSON that holds nothing is an answer, not a failure.
    let empty = Verbatim::parse(b"{}").expect("JSON");
    assert_eq!(empty.fields().json(), "{}");
    let t = read::ticket(200, b"{}").expect("an empty document reads");
    assert_eq!((t.view, t.doc), (None, empty));
    // A no keeps its status when its body is not JSON, and says nothing.
    match read::ticket(503, b"<html>Bad gateway</html>") {
        Err(Fail::Refused(r)) => assert_eq!((r.why, r.said), (Why::Failed, None)),
        other => panic!("{other:?}"),
    }
}

// ---------------------------------------------------------------- turns

#[test]
fn a_turns_lines_and_draft_are_kept_all_or_none() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap();
    let p = s.person("alice").unwrap();
    p.add_chat(&chat("k7m2q9x4a")).unwrap();
    p.append(
        "k7m2q9x4a",
        2,
        Speaker::Person,
        "hello",
        LineData::default(),
    )
    .unwrap();
    break_lines(&s, "alice");
    let draft = Draft {
        kind: DraftKind::Idea,
        title: "A title".into(),
        body: String::new(),
        epic: None,
        split: false,
        subs: vec![],
        filed: None,
        shaped: None,
    };
    let none = LineData::default;
    let before = p.chat("acme", "k7m2q9x4a").unwrap().unwrap();
    let r = p.append_all(
        "k7m2q9x4a",
        3,
        &[
            (Speaker::Helper, "fine", none()),
            (Speaker::Helper, "boom", none()),
        ],
        Some((&draft, Some("A title"))),
    );
    assert!(r.is_err());
    assert_eq!(p.lines("k7m2q9x4a").unwrap().len(), 1);
    assert_eq!(p.chat("acme", "k7m2q9x4a").unwrap().unwrap(), before);
    let kept = p
        .append_all(
            "k7m2q9x4a",
            3,
            &[
                (Speaker::Helper, "fine", none()),
                (
                    Speaker::Helper,
                    "",
                    LineData {
                        draft: Some(draft.clone()),
                        ..none()
                    },
                ),
            ],
            Some((&draft, Some("A title"))),
        )
        .unwrap();
    assert_eq!(kept.iter().map(|l| l.seq).collect::<Vec<_>>(), vec![2, 3]);
    let after = p.chat("acme", "k7m2q9x4a").unwrap().unwrap();
    assert_eq!(after.title.as_deref(), Some("A title"));
    assert_eq!(after.draft, Some(StoredDraft::Draft(draft)));
    assert_eq!(after.version, before.version + 1);
    assert!(p.append_all("nochat", 4, &[], None).is_err());
}

#[tokio::test]
async fn half_a_turn_is_never_stored() {
    let w = World::over_real_store();
    let c = w.sign_in("alice").await;
    let (cid, v) = new_chat(&w, &c).await;
    break_lines(w.real(), "alice");
    // The helper drafts a ticket and answers with a line that cannot be
    // kept: neither the answer nor the draft is stored.
    w.model.push(crate::common::calls(
        "",
        &[(
            "draft_ticket",
            json!({"kind": "idea", "title": "Quieter footer", "body": "Less noise."}),
        )],
    ));
    w.model.says("boom");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Make the footer quieter", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let got = w
        .call(Method::GET, &format!("{F}/chats/{cid}"), None, Some(&c))
        .await
        .body;
    let l = got["lines"].as_array().unwrap();
    assert_eq!(l.len(), 2, "{l:?}");
    assert_eq!(l[0]["text"], "Make the footer quieter");
    assert_eq!(l[1]["failed"], true);
    assert_eq!(got["chat"]["draft"], "none");
    let p = w.real().person("alice").unwrap();
    let row = p.chat("acme", &cid).unwrap().unwrap();
    assert!(row.draft.is_none());
    assert_ne!(row.title.as_deref(), Some("Quieter footer"));
}

#[tokio::test]
async fn a_turn_in_flight_is_marked_failed_on_start() {
    let w = World::over_real_store();
    let c = w.sign_in("alice").await;
    let (cid, v) = new_chat(&w, &c).await;
    let gate = Arc::new(tokio::sync::Notify::new());
    *w.model.gate.lock().unwrap() = Some(Arc::clone(&gate));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "Where does it stand", "files": [], "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202);
    // Let the turn reach the model, where it waits.
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(w.model.asked.lock().unwrap().is_empty(), "still waiting");
    let p = w.real().person("alice").unwrap();
    assert_eq!(p.turns_under_way().unwrap(), vec![cid.clone()]);

    // Obeya restarts while the turn waits: the same files, opened again.
    let again = SqliteStore::open(&w.dir.path().join("state"), obeya::clock::now_ms).unwrap();
    assert_eq!(obeya::turn::recover(&again, NOW + 5).unwrap(), 1);
    let p2 = again.person("alice").unwrap();
    assert!(p2.turns_under_way().unwrap().is_empty());
    let l = p2.lines(&cid).unwrap();
    assert_eq!(l.len(), 2);
    assert_eq!(l[0].text, "Where does it stand");
    assert_eq!(
        (l[1].who.as_str(), l[1].text.as_str()),
        ("helper", obeya::turn::FAILED)
    );
    assert!(l[1].data.failed);
    assert_eq!(
        l[1].data
            .choices
            .as_ref()
            .map(|c| c.items[0].label.as_str()),
        Some("Try again")
    );
    let row = p2.chat("acme", &cid).unwrap().unwrap();
    assert_eq!(row.unread.as_deref(), Some("a reply"));
    // Nothing more to mark the next time.
    assert_eq!(obeya::turn::recover(&again, NOW + 6).unwrap(), 0);
    gate.notify_one();
}

#[tokio::test]
async fn a_finished_turn_leaves_nothing_under_way() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let (cid, v) = new_chat(&w, &c).await;
    w.model.says("It stands well.");
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Where does it stand", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    assert!(w.app.stores.turns_under_way("alice").unwrap().is_empty());
    assert_eq!(obeya::turn::recover(w.app.stores.as_ref(), NOW).unwrap(), 0);
}

/// The stop waits for the background work within the same grace as the
/// requests: a reply written in time is kept, and a turn that would
/// outlast the grace is left under way, the serve returning at the grace
/// (the next start marks it failed).
#[tokio::test]
async fn the_stop_lets_a_turn_finish_within_the_grace_and_no_longer() {
    for finishes in [true, false] {
        let w = World::new();
        let c = w.sign_in("alice").await;
        let (cid, v) = new_chat(&w, &c).await;
        let gate = Arc::new(tokio::sync::Notify::new());
        *w.model.gate.lock().unwrap() = Some(Arc::clone(&gate));
        w.model.says("It stands well.");
        let r = w
            .call(
                Method::POST,
                &format!("{F}/chats/{cid}/say"),
                Some(json!({"text": "Where does it stand", "files": [], "version": v})),
                Some(&c),
            )
            .await;
        assert_eq!(r.status, 202);
        let grace = if finishes {
            Duration::from_secs(20)
        } else {
            Duration::from_millis(200)
        };
        let (stop, serving, at) = w.serving(grace).await;
        let asked = Instant::now();
        stop.send(()).unwrap();
        // The stop has come once the port refuses.
        let deadline = Instant::now() + Duration::from_secs(20);
        while tokio::net::TcpStream::connect(at).await.is_ok() {
            assert!(
                Instant::now() < deadline,
                "still listening 20 s after the stop"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        if finishes {
            assert!(!serving.is_finished(), "it did not wait for the turn");
            gate.notify_one();
        }
        tokio::time::timeout(Duration::from_secs(30), serving)
            .await
            .expect("the serve returned within 30 s of the stop")
            .unwrap();
        if finishes {
            assert!(w.app.stores.turns_under_way("alice").unwrap().is_empty());
            let l = w.app.stores.lines("alice", &cid).unwrap();
            assert!(l.iter().any(|l| l.text == "It stands well."), "{l:?}");
        } else {
            let took = asked.elapsed();
            assert!(took >= grace, "it returned before the grace: {took:?}");
            assert_eq!(
                w.app.stores.turns_under_way("alice").unwrap(),
                vec![cid.clone()]
            );
            gate.notify_one();
        }
    }
}

#[tokio::test]
async fn the_gateway_out_of_reach_keeps_the_message_and_offers_try_again() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let (cid, v) = new_chat(&w, &c).await;
    // The scripted model has no answer: the gateway failed.
    w.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Is the footer fixed", "files": [], "version": v})),
        Some(&c),
    )
    .await;
    w.app.settled().await;
    let l = lines(&w, &c, &cid).await;
    assert_eq!(l[0]["text"], "Is the footer fixed");
    assert_eq!(l[1]["text"], obeya::turn::FAILED);
    assert_eq!(l[1]["choices"]["items"][0]["label"], "Try again");
    assert_eq!(l.len(), 2);
}

/// A line of a kind this Obeya does not know, with fields it does not know,
/// `blocks` among them, as a later Obeya may store: the chat still reads, the
/// page is sent the line as it was stored, and the next turn is given its
/// text (D31).
#[tokio::test]
async fn a_line_of_an_unknown_kind_reaches_the_page_and_the_next_turn() {
    let w = World::over_real_store();
    let c = w.sign_in("alice").await;
    let (cid, v) = new_chat(&w, &c).await;
    later_line(
        w.real(),
        "alice",
        &cid,
        r#"{"blocks":[{"type":"chart","series":[1,2]}]}"#,
    );
    let l = lines(&w, &c, &cid).await;
    assert_eq!(
        l,
        vec![
            json!({"seq": 1, "at": 5, "who": "card", "text": "Two builds this week.",
                    "blocks": [{"type": "chart", "series": [1, 2]}]})
        ]
    );
    w.model.says("Both passed.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "Did they pass", "files": [], "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    let asked = format!("{:?}", w.model.asked.lock().unwrap());
    assert!(asked.contains("Two builds this week."), "{asked}");
    let l = lines(&w, &c, &cid).await;
    assert_eq!(l.len(), 3);
    assert_eq!(l[0]["blocks"][0]["type"], "chart");
    assert_eq!(l[2]["text"], "Both passed.");
}

// ------------------------------------------------------- industry down

#[tokio::test]
async fn industry_out_of_reach_keeps_chats_and_refuses_presses() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!((r.status, &r.body["readable"]), (200, &json!(true)));
    let (cid, v) = new_chat(&w, &c).await;
    // Past the minute industry's answer is kept, and industry is gone.
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    for ask in [Ask::Access, Ask::Tickets, Ask::Releases, Ask::Ticket(431)] {
        w.industry.fail(ask, Down::Unreachable);
    }
    w.industry.fail(Ask::Press(431), Down::Unreachable);
    w.industry.fail(Ask::Apply, Down::Unreachable);

    // The page and the person's chats: readable.
    assert_eq!(
        w.call(Method::GET, "/f/acme/", None, Some(&c)).await.status,
        200
    );
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["readable"], false);
    assert!(
        r.body["chats"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["cid"] == json!(cid))
    );
    // And writable: a message is kept and answered.
    w.model.says("Noted.");
    let r = w
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/say"),
            Some(json!({"text": "Note this down", "files": [], "version": v})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    let l = lines(&w, &c, &cid).await;
    assert_eq!(l.last().unwrap()["text"], "Noted.");

    // The factory's records: unreadable, said plainly.
    for path in ["tickets", "releases"] {
        let r = w
            .call(Method::GET, &format!("{F}/{path}"), None, Some(&c))
            .await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (502, Some(DOWN)),
            "{path}"
        );
    }
    // Presses: refused with a plain sentence, never guessed.
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
            Some(&c),
        )
        .await;
    assert_eq!((r.status, r.body["error"].as_str()), (502, Some(DOWN)));
    let r = w
        .call(
            Method::POST,
            &format!("{F}/releases/apply"),
            Some(json!({"basis": "0123456789abcdef"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 502);
    assert!(!r.text.contains("frame-"), "no session in an answer");
}

#[tokio::test]
async fn industry_out_of_reach_lets_in_no_one_it_never_answered_for() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    w.industry.fail(Ask::Access, Down::Unreachable);
    let r = w
        .call(Method::GET, &format!("{F}/state"), None, Some(&c))
        .await;
    assert_eq!((r.status, r.body["error"].as_str()), (502, Some(DOWN)));
    assert_eq!(
        w.call(Method::GET, "/f/acme/", None, Some(&c)).await.status,
        502
    );
    // Nor one industry has since said may not read it.
    w.industry.set_on(
        "beta",
        Ask::Access,
        json!({"login": "alice", "can_read": false, "can_file": false, "visibility": "private", "allowed": false}),
    );
    let r = w
        .call(Method::GET, "/api/f/beta/state", None, Some(&c))
        .await;
    assert_eq!(r.status, 403);
    w.clock.fetch_add(120_000, Ordering::SeqCst);
    w.industry.fail_on("beta", Ask::Access, Down::Unreachable);
    let r = w
        .call(Method::GET, "/api/f/beta/state", None, Some(&c))
        .await;
    assert_eq!(r.status, 403);
}

// Industry's kinds of no, settled in one answer: a refusal says why in the
// person's own terms, and only what trying again could change reads as the
// factory being out of reach (#428).

/// A press refused for size is a conflict with its own words: the person
/// can make the note shorter. The old list read it as 502 DOWN, where
/// trying again is the wrong advice.
#[tokio::test]
async fn a_press_refused_for_size_says_conflict_with_its_words() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    w.industry.fail(
        Ask::Press(431),
        Fail::Refused(Refusal::new(Why::TooLarge, Some("The note is too long."))),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (409, Some("The note is too long.")),
        "{}",
        r.text
    );
}

/// The same no with no sentence of its own: the press rule answers.
#[tokio::test]
async fn a_press_refused_for_size_without_words_says_the_press_rule() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    w.industry.fail(
        Ask::Press(431),
        Fail::Refused(Refusal::new(Why::TooLarge, None)),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
            Some(&c),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (409, Some("That press is not allowed now.")),
        "{}",
        r.text
    );
}

// ------------------------------------------------------------ security

#[tokio::test]
async fn every_write_checks_the_origin_is_obeyas_own() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let (cid, _) = new_chat(&w, &c).await;
    let writes: Vec<(Method, String, Value)> = vec![
        (
            Method::POST,
            "/api/session".to_owned(),
            json!({"code": "abc", "verifier": "v".repeat(43)}),
        ),
        (Method::POST, "/api/signout".to_owned(), json!({})),
        (
            Method::POST,
            "/api/history/clear".to_owned(),
            json!({"confirm": "clear"}),
        ),
        (Method::POST, format!("{F}/chats"), json!({})),
        (
            Method::POST,
            format!("{F}/chats/{cid}/say"),
            json!({"text": "hi", "files": [], "version": 1}),
        ),
        (
            Method::PUT,
            format!("{F}/anchors"),
            json!({"tasks": true, "milestones": true}),
        ),
        (
            Method::PATCH,
            format!("{F}/chats/{cid}/draft"),
            json!({"version": 1}),
        ),
        (Method::DELETE, format!("{F}/chats/{cid}"), json!({})),
        (
            Method::POST,
            format!("{F}/t/431/act"),
            json!({"kind": "retry"}),
        ),
        (
            Method::POST,
            format!("{F}/releases/apply"),
            json!({"basis": "x"}),
        ),
    ];
    let origins = [
        None,
        Some("null"),
        Some("http://evil.example"),
        Some("https://obeya.example.org"),
        Some("http://obeya.example.org:8080"),
        Some("http://obeya.example.org.evil.example"),
        Some("http://obeya.example.org/"),
    ];
    let asked = w.industry.asked();
    for (m, path, body) in &writes {
        for o in origins {
            let r = w
                .call_with(m.clone(), path, Some(body.clone()), Some(&c), o)
                .await;
            assert_eq!(
                (r.status, r.body["error"].as_str()),
                (403, Some(NOT_FROM_PAGE)),
                "{m} {path} from {o:?}"
            );
        }
    }
    assert_eq!(
        w.industry.asked(),
        asked,
        "a refused write asks industry nothing"
    );
    // Still there, and still signed in.
    assert_eq!(lines(&w, &c, &cid).await.len(), 0);
    let r = w
        .call_with(Method::GET, "/api/me", None, Some(&c), None)
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(URL, "http://obeya.example.org");
}

#[tokio::test]
async fn over_https_the_cookie_is_secure_and_host_only() {
    let mut s = site();
    s.obeya.url = "https://obeya.example.org".to_owned();
    let w = World::with_site(s);
    let r = w
        .call_with(
            Method::POST,
            "/api/session",
            Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
            None,
            Some("https://obeya.example.org"),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let cookie = r.headers["set-cookie"].to_str().unwrap().to_owned();
    let parts: Vec<&str> = cookie.split("; ").collect();
    assert!(parts[0].starts_with("__Host-obeya_session="), "{cookie}");
    for flag in ["HttpOnly", "SameSite=Lax", "Secure", "Path=/"] {
        assert!(parts.contains(&flag), "{flag} in {cookie}");
    }
    assert!(!cookie.contains("Domain"), "{cookie}");
    let c = parts[0];
    // The session is never in a page or an answer.
    let id = c.split_once('=').unwrap().1;
    let me = w
        .call_with(Method::GET, "/api/me", None, Some(c), None)
        .await;
    assert_eq!(me.status, 200);
    assert!(!me.text.contains(id));
    // A write over plain http is not from the page.
    let r = w
        .call_with(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(c),
            Some("http://obeya.example.org"),
        )
        .await;
    assert_eq!(r.status, 403);
    let r = w
        .call_with(
            Method::POST,
            &format!("{F}/chats"),
            Some(json!({})),
            Some(c),
            Some("https://obeya.example.org"),
        )
        .await;
    assert_eq!(r.status, 201);
}

fn directives(csp: &str) -> std::collections::BTreeMap<String, String> {
    csp.split(';')
        .filter_map(|d| {
            let d = d.trim();
            let (k, v) = d.split_once(' ').unwrap_or((d, ""));
            (!k.is_empty()).then(|| (k.to_owned(), v.trim().to_owned()))
        })
        .collect()
}

#[tokio::test]
async fn the_csp_allows_only_self_and_framing_by_the_factorys_dashboard() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let r = w.call(Method::GET, "/f/acme/", None, Some(&c)).await;
    assert_eq!(r.status, 200);
    let d = directives(r.headers["content-security-policy"].to_str().unwrap());
    assert_eq!(d["frame-ancestors"], "http://acme.example.org");
    assert_eq!(d["default-src"], "'none'");
    for k in [
        "style-src",
        "img-src",
        "font-src",
        "connect-src",
        "form-action",
    ] {
        assert_eq!(d[k], "'self'", "{k}");
    }
    assert_eq!(d["script-src"], "'self'");
    // A pull request's preview may be shown in a frame (decision D3): any
    // web address, never a script, data or blob one. The frame itself is
    // sandboxed by the page.
    assert_eq!(d["frame-src"], "http: https:");
    for v in d.values() {
        assert!(!v.contains('*') && !v.contains("unsafe-inline"), "{v}");
    }
    // Each factory is framed by its own dashboard only, or by none.
    for (path, want) in [
        ("/f/acme/c/k7m2q9x4a", "http://acme.example.org"),
        ("/f/beta/", "'none'"),
        ("/f/beta/t/431", "'none'"),
    ] {
        let r = w.call(Method::GET, path, None, Some(&c)).await;
        let d = directives(r.headers["content-security-policy"].to_str().unwrap());
        assert_eq!(d["frame-ancestors"], want, "{path}");
    }
    // Everything else may not be framed at all.
    for path in ["/health", "/api/me", "/f/nope/", "/assets/nothing.js"] {
        let r = w.call(Method::GET, path, None, Some(&c)).await;
        let d = directives(r.headers["content-security-policy"].to_str().unwrap());
        assert_eq!(d["frame-ancestors"], "'none'", "{path}");
        assert_eq!(d["default-src"], "'none'", "{path}");
    }
}

/// Every place the program writes a log line, as source text.
fn log_calls(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    // `warn(` is `App::warn`, where the server's own log lines go.
    for mac in [
        "eprintln!(",
        "println!(",
        "eprint!(",
        "print!(",
        "dbg!(",
        "warn(",
    ] {
        let mut from = 0;
        while let Some(i) = text[from..].find(mac) {
            let start = from + i;
            // `eprintln!(` also holds `println!(`: count it once.
            let whole = start == 0
                || !text[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_');
            let mut depth = 0usize;
            let mut end = start + mac.len() - 1;
            for (j, ch) in text[end..].char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end += j;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if whole {
                out.push(text[start..=end].to_owned());
            }
            from = end.max(start + 1);
        }
    }
    out
}

fn sources(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push((
                p.display().to_string(),
                std::fs::read_to_string(&p).unwrap(),
            ));
        }
    }
}

#[test]
fn logs_carry_no_message_text_login_or_session() {
    // Every crate of the workspace, so code that moves out of this one
    // stays scanned.
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let mut files = Vec::new();
    let mut read = 0;
    for e in std::fs::read_dir(crates).unwrap() {
        let src = e.unwrap().path().join("src");
        if src.is_dir() {
            let before = files.len();
            sources(&src, &mut files);
            assert!(files.len() > before, "{}: no source read", src.display());
            read += 1;
        }
    }
    assert!(read > 0, "the scan read a crate");
    // Names that hold what a person wrote, who they are, or a secret.
    let forbidden = [
        "login", "who", "text", "line", "lines", "body", "messages", "session", "sessions",
        "industry", "cookie", "id", "key", "secret", "token", "draft", "title", "doc", "words",
        "query", "q", "raw", "headers",
    ];
    let mut seen = 0;
    for (path, text) in &files {
        for call in log_calls(text) {
            seen += 1;
            assert!(!call.starts_with("dbg!"), "{path}: {call}");
            for word in call.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
                assert!(
                    !forbidden.contains(&word),
                    "{path}: a log line names `{word}`: {call}"
                );
            }
        }
    }
    assert!(seen > 0, "the scan found the log lines");
}

// ---------------------------------------------------------- performance

#[tokio::test]
async fn search_answers_quickly_for_two_thousand_chats() {
    let w = World::over_real_store();
    let c = w.sign_in("alice").await;
    // 2000 chats of six lines each, written in one go.
    many_chats(w.real(), "alice", 2000);
    let ask = |q: &'static str| {
        let w = &w;
        let c = c.clone();
        async move {
            let started = Instant::now();
            let r = w
                .call(Method::GET, &format!("{F}/search?q={q}"), None, Some(&c))
                .await;
            assert_eq!(r.status, 200);
            (started.elapsed(), r.body)
        }
    };
    let (_, warm) = ask("limits").await;
    assert!(!warm["messages"].as_array().unwrap().is_empty());
    let mut slowest = Duration::ZERO;
    for q in [
        "limits",
        "footer+phones",
        "rate+limit",
        "plan",
        "nothinglikethis",
    ] {
        let (took, _) = ask(q).await;
        slowest = slowest.max(took);
    }
    // The target is 300 ms on the tailnet; an unoptimised build on a busy
    // CI runner gets room, and a release build is held to the target.
    let ceiling = if cfg!(debug_assertions) {
        Duration::from_millis(1500)
    } else {
        Duration::from_millis(300)
    };
    eprintln!("search over 2000 chats: slowest {slowest:?}");
    assert!(slowest < ceiling, "search took {slowest:?}");
}

#[tokio::test]
async fn one_upstream_stream_per_factory_and_person_however_many_windows() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let open = |path: String, cookie: String| {
        let app = Arc::clone(&w.app);
        async move {
            let req = hyper::Request::builder()
                .uri(path)
                .header("cookie", cookie)
                .body(http_body_util::Full::new(bytes::Bytes::new()))
                .unwrap();
            app.handle(req).await
        }
    };
    let mut windows = Vec::new();
    for _ in 0..3 {
        windows.push(open(format!("{F}/live"), c.clone()).await);
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(w.industry.streams.load(Ordering::SeqCst), 1);
    // Another factory is another stream.
    windows.push(open("/api/f/beta/live".to_owned(), c.clone()).await);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(w.industry.streams.load(Ordering::SeqCst), 2);
    // Another person is another stream.
    let bob = w.sign_in("bob").await;
    windows.push(open(format!("{F}/live"), bob).await);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(w.industry.streams.load(Ordering::SeqCst), 3);
    drop(windows);
}

#[tokio::test]
async fn a_drag_names_the_board_it_was_made_on_and_is_not_replayed() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    w.industry.set(
        Ask::Move,
        json!({"ok": true, "said": "#431 is in the next release."}),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/releases/move"),
            Some(
                json!({"pin": {"issue": 431}, "to": "next", "at": 1, "basis": "0123456789abcdef"}),
            ),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let seen = w.industry.calls(&Ask::Move);
    assert_eq!(
        seen.last().unwrap().sent,
        Sent::Move(MoveAsk {
            pin: AsCame::of(json!({"issue": 431})),
            to: Place::Slot(Slot::Next),
            at: Some(1),
            basis: Some("0123456789abcdef".to_owned()),
        })
    );
    // Someone else moved first: industry refuses, and the page is told
    // plainly and that the board is stale.
    w.industry.fail(
        Ask::Move,
        Refusal::new(
            Why::Conflict,
            Some("The releases changed since you last looked. Look at them again, and move it once more."),
        ),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/releases/move"),
            Some(
                json!({"pin": {"issue": 431}, "to": "next", "at": 1, "basis": "0123456789abcdef"}),
            ),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.body["stale"], true);
    assert!(
        r.body["error"]
            .as_str()
            .unwrap()
            .starts_with("The releases changed since you last looked.")
    );
}

/// The release presses of industry's sample (tehas-industry#1504,
/// `releases.prepared.json`): a minor prepared, a patch waiting on it.
fn offers_prepared() -> Value {
    json!({
        "minor": {"version": "0.11.0", "state": "prepared",
                  "prepare": {"can": false, "why": "A version bump waits to be released."},
                  "release": {"can": true, "why": null},
                  "pull": {"number": 77, "url": "https://github.com/acme/acme-web/pull/77"},
                  "changes": [{"issue": 440, "title": "feat: dark mode", "kind": "feature"}],
                  "notes": null, "uat": {"url": null, "state": "building"},
                  "roll": {"mode": "off", "state": "off", "at": null,
                           "why": "A person prepares each release: rolling forward is off.", "auto": false}},
        "patch": {"version": "0.10.1", "state": "none",
                  "prepare": {"can": false, "why": "A version bump waits to be released."},
                  "release": {"can": false, "why": "Another version bump waits to be released."},
                  "pull": null, "changes": [], "notes": null, "uat": null,
                  "roll": {"mode": "off", "state": "off", "at": null,
                           "why": "A person prepares each release: rolling forward is off.", "auto": false}}
    })
}

#[tokio::test]
async fn the_release_presses_read_whole_or_not_at_all() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let board = |release: Option<Value>| {
        let mut b = common::releases();
        if let Some(r) = release {
            b["release"] = r;
        }
        b
    };
    let read = |b: Value| {
        w.industry.set(Ask::Releases, b);
        async {
            w.call(Method::GET, &format!("{F}/releases"), None, Some(&c))
                .await
        }
    };
    // Industry's own: passed on as it is.
    let r = read(board(Some(offers_prepared()))).await;
    assert_eq!(r.status, 200, "{}", r.text);
    assert_eq!(r.body["release"], offers_prepared());
    // Left out, malformed, or not hanging together: null, so the page shows
    // the presses off and unreadable, never on (D24). The board still reads.
    let r = read(board(None)).await;
    assert_eq!(r.status, 200);
    assert!(r.body["release"].is_null(), "{}", r.text);
    assert!(r.body["slots"].is_array());
    let mut no_kind = offers_prepared();
    no_kind["patch"]["state"] = json!("pending");
    let mut no_pull = offers_prepared();
    no_pull["minor"]["pull"] = Value::Null;
    let mut no_why = offers_prepared();
    no_why["patch"]["prepare"]["why"] = Value::Null;
    let mut gone = offers_prepared();
    gone["minor"].as_object_mut().unwrap().remove("uat");
    for bad in [
        json!("yes"),
        json!({"minor": {}}),
        no_kind,
        no_pull,
        no_why,
        gone,
    ] {
        let r = read(board(Some(bad.clone()))).await;
        assert_eq!(r.status, 200, "{bad}");
        assert!(r.body["release"].is_null(), "{bad}: {}", r.body["release"]);
        assert!(r.body["slots"].is_array());
    }
}

/// The rolling release presses of industry's sample (tehas-industry#1512,
/// `releases.rolling.json`): both roll on their own and wait, each says why.
fn offers_rolling() -> Value {
    json!({
        "minor": {"version": "0.11.0", "state": "none",
                  "prepare": {"can": true, "why": null},
                  "release": {"can": false, "why": "Prepare the release first."},
                  "pull": null, "changes": [], "notes": null,
                  "roll": {"mode": "prepare", "state": "waiting", "at": "2026-11-18T11:06:40Z",
                           "why": "#407 is closed, but pull request #77 for it is still open.", "auto": false},
                  "uat": null},
        "patch": {"version": "0.10.1", "state": "none",
                  "prepare": {"can": true, "why": null},
                  "release": {"can": false, "why": "Prepare the release first."},
                  "pull": null, "changes": [], "notes": null,
                  "roll": {"mode": "prepare", "state": "waiting", "at": null,
                           "why": "Nothing is closed since the latest release.", "auto": false},
                  "uat": null}
    })
}

#[tokio::test]
async fn a_release_roll_reads_whole_or_is_left_out_never_on() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let read = |release: Value| {
        let mut b = common::releases();
        b["release"] = release;
        w.industry.set(Ask::Releases, b);
        async {
            w.call(Method::GET, &format!("{F}/releases"), None, Some(&c))
                .await
        }
    };
    // Industry's own: passed on, each why in Obeya's words.
    let r = read(offers_rolling()).await;
    assert_eq!(r.status, 200, "{}", r.text);
    let mut said = offers_rolling();
    said["minor"]["roll"]["why"] = json!("#407 is closed, but change #77 for it is still open.");
    assert_eq!(r.body["release"], said);
    // A roll that does not read is unreadable with the answer: both
    // presses off, the page says they cannot be read, never a silent
    // no-roll that hides a renamed field (A6, OB-46).
    let roll = |v: Value| {
        let mut o = offers_rolling();
        o["minor"]["roll"] = v;
        o
    };
    for bad in [
        json!("prepare"),
        json!({"mode": "release", "state": "due", "at": null, "why": null, "auto": false}),
        json!({"mode": "prepare", "state": "ready", "at": null, "why": null, "auto": false}),
        json!({"mode": "prepare", "state": "due", "why": null, "auto": false}),
        json!({"mode": "prepare", "state": "due", "at": 5, "why": null, "auto": false}),
        // Industry 2.0 says on every roll whether it prepared the bump.
        json!({"mode": "prepare", "state": "prepared", "at": null, "why": null}),
        json!({"mode": "prepare", "state": "prepared", "at": null, "why": null, "auto": "yes"}),
        json!({"mode": "prepare", "state": "prepared", "at": null, "why": null, "auto": null}),
    ] {
        let r = read(roll(bad.clone())).await;
        assert_eq!(r.status, 200, "{bad}");
        assert!(r.body["release"].is_null(), "{bad}: {}", r.body["release"]);
        assert!(r.body["slots"].is_array());
    }
    // Reads but does not hang together: that offer's roll is left out,
    // and the presses still read (D13).
    for bad in [
        json!({"mode": "off", "state": "prepared", "at": null, "why": null, "auto": false}),
        json!({"mode": "prepare", "state": "waiting", "at": null, "why": null, "auto": false}),
    ] {
        let r = read(roll(bad.clone())).await;
        assert_eq!(r.status, 200, "{bad}");
        assert!(
            r.body["release"]["minor"].get("roll").is_none(),
            "{bad}: {}",
            r.body["release"]["minor"]
        );
        assert_eq!(r.body["release"]["minor"]["prepare"]["can"], true, "{bad}");
        assert_eq!(r.body["release"]["patch"], offers_rolling()["patch"]);
    }
    // An offer without its roll does not read: the presses cannot be read
    // now, never "both on" (D24).
    let mut left_out = offers_prepared();
    left_out["patch"].as_object_mut().unwrap().remove("roll");
    let r = read(left_out).await;
    assert_eq!(r.body["release"], Value::Null);
}

#[tokio::test]
async fn an_automatic_bump_that_gained_a_ticket_is_refused_in_industrys_words() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    w.industry.fail(
        Ask::Release,
        Refusal::new(
            Why::Conflict,
            Some("0.11 gained a ticket since the bump was prepared. The bump is closed."),
        ),
    );
    let r = w
        .call(
            Method::POST,
            &format!("{F}/releases/release"),
            Some(json!({"kind": "minor"})),
            Some(&c),
        )
        .await;
    assert_eq!(r.status, 409, "{}", r.text);
    assert_eq!(
        r.body["error"],
        "0.11 gained a ticket since the bump was prepared. The bump is closed."
    );
}

#[tokio::test]
async fn a_release_press_goes_to_industry_as_the_person_and_names_only_its_kind() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    for (step, ask) in [("prepare", Ask::Prepare), ("release", Ask::Release)] {
        w.industry.set(
            ask.clone(),
            json!({"ok": true, "said": "The release of 0.10.1 is prepared.", "version": "0.10.1",
                   "pull": {"number": 77, "url": "https://example.com/acme/acme-web/pull/77"}}),
        );
        let r = w
            .call(
                Method::POST,
                &format!("{F}/releases/{step}"),
                Some(json!({"kind": "patch", "force": true})),
                Some(&c),
            )
            .await;
        assert_eq!(r.status, 200, "{}", r.text);
        assert_eq!(r.body["version"], "0.10.1");
        let seen = w.industry.calls(&ask);
        assert_eq!(seen.last().unwrap().sent, Sent::Kind(ReleaseKind::Patch));
        // A kind industry does not make is refused here.
        let r = w
            .call(
                Method::POST,
                &format!("{F}/releases/{step}"),
                Some(json!({"kind": "major"})),
                Some(&c),
            )
            .await;
        assert_eq!(r.status, 400);
        assert_eq!(w.industry.calls(&ask).len(), 1);
        // Industry's refusal, in its words.
        w.industry.fail(
            ask.clone(),
            Refusal::new(Why::Conflict, Some("Prepare the release first.")),
        );
        let r = w
            .call(
                Method::POST,
                &format!("{F}/releases/{step}"),
                Some(json!({"kind": "minor"})),
                Some(&c),
            )
            .await;
        assert_eq!(
            (r.status, r.body["error"].as_str()),
            (409, Some("Prepare the release first."))
        );
        // An answer not of the route's shape is unreadable.
        w.industry.set(ask, json!({"ok": true}));
        let r = w
            .call(
                Method::POST,
                &format!("{F}/releases/{step}"),
                Some(json!({"kind": "minor"})),
                Some(&c),
            )
            .await;
        assert_eq!(r.status, 502);
    }
}
