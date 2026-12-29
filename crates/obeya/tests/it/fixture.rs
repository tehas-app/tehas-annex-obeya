//! The fixture world, as the oracle's built driver uses it.

use std::sync::Arc;
use std::time::Duration;

use http_body_util::BodyExt as _;
use hyper::Method;
use obeya::config::Factory;
use obeya::fixture::{self, FixtureIndustry, FixtureModel, World as Sample};
use obeya::web::App;
use obeya_adapters::industry::link::Keeper;
use obeya_adapters::memory::LocalMemory;
use obeya_core::answers::{self as a, Answered, View};
use obeya_core::asks::{self as k, Press};
use obeya_core::outcomes::{Down, Fail, Refusal, Why};
use obeya_port::industry::{Industry, On};
use obeya_port::store::{Ledger, Use};
use obeya_store::SqliteStore;
use serde_json::{Value, json};

use crate::common::{NOW, TestDir, own, site};

struct Fx {
    app: Arc<App>,
    /// The store itself, which a test asks directly for the uses a reset
    /// must forget (a contract of the adapter, not of the world).
    stores: Arc<SqliteStore>,
    _dir: TestDir,
}

impl Fx {
    fn new() -> Fx {
        let world = Arc::new(Sample::new());
        Fx::with(Arc::new(FixtureIndustry(Arc::clone(&world))), world)
    }

    /// The fixture world with `industry` in place of its own.
    fn with(industry: Arc<dyn Industry>, world: Arc<Sample>) -> Fx {
        Fx::at(industry, world, obeya::clock::now_ms)
    }

    /// As `with`, with App and its seed on `clock`.
    fn at(industry: Arc<dyn Industry>, world: Arc<Sample>, clock: fn() -> i64) -> Fx {
        let dir = TestDir::new();
        let stores = Arc::new(SqliteStore::open(dir.path(), obeya::clock::now_ms).unwrap());
        let mut s = site();
        s.factories = [(fixture::FACTORY.to_owned(), Factory { dashboard: None })]
            .into_iter()
            .collect();
        let app = Arc::new(
            App::new(
                s,
                industry,
                |i| Arc::new(Keeper::new(i)),
                Arc::new(FixtureModel(Arc::clone(&world))),
                Arc::new(LocalMemory::new(stores.clone())),
                stores.clone(),
                None,
            )
            .with_clock(clock)
            .with_fixture(Arc::clone(&world), Duration::from_millis(10)),
        );
        fixture::seed(&world, &*app.stores, &*app.memory, false, app.now()).unwrap();
        Fx {
            app,
            stores,
            _dir: dir,
        }
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (u16, Value) {
        let req = hyper::Request::builder()
            .method(method)
            .uri(path)
            .header("host", "127.0.0.1:8766")
            .header("origin", "http://127.0.0.1:8766")
            .body(http_body_util::Full::new(bytes::Bytes::from(
                body.map(|b| b.to_string()).unwrap_or_default(),
            )))
            .unwrap();
        let r = Arc::clone(&self.app).handle(req).await;
        let status = r.status().as_u16();
        let b = r.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }
}

const F: &str = "/api/f/acme-web";

#[tokio::test]
async fn the_sample_person_is_signed_in_with_the_prototypes_store() {
    let fx = Fx::new();
    let (status, s) = fx.call(Method::GET, &format!("{F}/state"), None).await;
    assert_eq!(status, 200);
    assert_eq!(s["login"], "alice");
    assert!(s["needs"].as_array().unwrap().len() >= 3);
    assert_eq!(s["pins"].as_array().unwrap().len(), 2);
    assert!(
        s["chats"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["title"] == "Dark mode for the dashboard")
    );
    let cmds: Vec<&str> = s["commands"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["by"].as_str())
        .collect();
    assert!(cmds.contains(&"bobby") && cmds.contains(&"sam") && cmds.contains(&"alice"));
    let (_, t) = fx.call(Method::GET, &format!("{F}/tickets"), None).await;
    assert_eq!(
        t["tickets"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["isEpic"] == false)
            .count(),
        32
    );
    let (_, found) = fx
        .call(Method::GET, &format!("{F}/search?q=slow"), None)
        .await;
    assert_eq!(found["tickets"][0]["n"], 457);
    assert!(!found.to_string().contains("reload"));
    let (_, found) = fx
        .call(Method::GET, &format!("{F}/search?q=track"), None)
        .await;
    assert_eq!(found["messages"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn writes_must_come_from_the_page_host() {
    let fx = Fx::new();
    let req = hyper::Request::builder()
        .method(Method::POST)
        .uri(format!("{F}/chats"))
        .header("host", "127.0.0.1:8766")
        .header("origin", "http://elsewhere")
        .body(http_body_util::Full::new(bytes::Bytes::from("{}")))
        .unwrap();
    assert_eq!(Arc::clone(&fx.app).handle(req).await.status(), 403);
}

#[tokio::test]
async fn the_board_proposes_and_applies_within_the_cap() {
    let fx = Fx::new();
    let (_, board) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    assert!(board.get("live").is_none());
    assert_eq!(board["slots"].as_array().unwrap().len(), 3);
    assert_eq!(board["slots"][0]["slot"], "current");
    assert_eq!(board["slots"][0]["version"], "0.8");
    assert_eq!(board["slots"][0]["cap"], Value::Null);
    assert_eq!(board["slots"][1]["slot"], "next");
    assert_eq!(board["slots"][1]["cap"], 10);
    assert_eq!(board["slots"][2]["slot"], "backlog");
    assert_eq!(board["slots"][2]["cap"], Value::Null);
    let (status, plan) = fx
        .call(Method::POST, &format!("{F}/releases/plan"), Some(json!({})))
        .await;
    assert_eq!(status, 200);
    assert!(plan["moved"].as_u64().unwrap() > 0);
    let pins = |units: &Value| -> Vec<Value> {
        units
            .as_array()
            .unwrap()
            .iter()
            .map(|u| u["pin"].clone())
            .collect()
    };
    assert_eq!(
        pins(&plan["plan"]["board"]["current"]),
        pins(&board["slots"][0]["units"]),
        "Auto release leaves the current release as it is"
    );
    for m in plan["plan"]["moves"].as_array().unwrap() {
        assert_ne!(m["from"], "current");
        assert_ne!(m["to"], "current");
    }
    let open: usize = plan["plan"]["board"]["next"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            u["tickets"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|t| t["stage"] != "finished")
                .count()
        })
        .sum();
    assert!(open <= 10, "next: {open}");
    let (status, _) = fx
        .call(
            Method::POST,
            &format!("{F}/releases/apply"),
            Some(json!({"basis": "old"})),
        )
        .await;
    assert_eq!(status, 409);
    let (status, applied) = fx
        .call(
            Method::POST,
            &format!("{F}/releases/apply"),
            Some(json!({"basis": plan["plan"]["basis"]})),
        )
        .await;
    assert_eq!(status, 200);
    assert!(
        applied["said"]
            .as_str()
            .unwrap()
            .starts_with("The plan is applied")
    );
}

#[tokio::test]
async fn the_wizard_splits_an_idea_and_files_it() {
    let fx = Fx::new();
    let (_, c) = fx
        .call(Method::POST, &format!("{F}/chats"), Some(json!({})))
        .await;
    let cid = c["chat"]["cid"].as_str().unwrap().to_owned();
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Start a new ticket", "files": [], "version": c["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    assert!(
        got["lines"][1]["text"]
            .as_str()
            .unwrap()
            .starts_with("Is this an idea")
    );
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/choose"),
        Some(json!({"seq": 2, "choice": "c1", "version": got["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(
            json!({"text": "A search box for finding tickets", "files": [], "version": got["chat"]["version"]}),
        ),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    let last = got["lines"].as_array().unwrap().last().unwrap().clone();
    assert!(last["text"].as_str().unwrap().contains("#415"));
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/choose"),
        Some(json!({"seq": last["seq"], "choice": "c2", "version": got["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    let card = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["draft"].is_object())
        .unwrap()
        .clone();
    assert_eq!(card["draft"]["subs"].as_array().unwrap().len(), 3);
    let (status, filed) = fx
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": got["chat"]["version"]})),
        )
        .await;
    assert_eq!(status, 200, "{filed}");
    assert_eq!(filed["number"], 442);
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    let texts: Vec<String> = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap().to_owned())
        .collect();
    assert!(texts.iter().any(|t| t.contains("and 3 sub-tickets")));
    assert!(texts.iter().any(|t| t.contains("backlog")));
}

/// The helper's draft after a new chat's first words, and its line.
async fn first_answer(fx: &Fx, text: &str) -> (String, Value) {
    let (_, c) = fx
        .call(Method::POST, &format!("{F}/chats"), Some(json!({})))
        .await;
    let cid = c["chat"]["cid"].as_str().unwrap().to_owned();
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": text, "files": [], "version": c["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    let lines = got["lines"].as_array().unwrap();
    assert_eq!(
        lines.iter().filter(|l| l["who"] == "helper").count(),
        2,
        "{got}"
    );
    let said = lines[1]["text"].as_str().unwrap().to_owned();
    let card = lines.iter().find(|l| l["draft"].is_object()).unwrap();
    assert!(card["draft"]["filed"].is_null());
    (said, card["draft"].clone())
}

#[tokio::test]
async fn a_large_request_is_drafted_as_an_epic_in_the_first_answer() {
    let fx = Fx::new();
    let (said, d) = first_answer(
        &fx,
        "Add a team calendar: show each person's days off, let people add their own, warn when half the team is away, and show it on the dashboard",
    )
    .await;
    assert!(said.contains("epic of **4 tickets**"), "{said}");
    assert_eq!(d["title"], "Add a team calendar");
    assert_eq!(d["split"], true);
    let subs = d["subs"].as_array().unwrap();
    assert_eq!(subs.len(), 4);
    assert_eq!(subs[0]["title"], "Show each person's days off");
    assert_eq!(subs[3]["title"], "Show it on the dashboard");
    for s in subs {
        let b = s["body"].as_str().unwrap();
        assert!(b.contains("## What") && b.contains("## Done when"), "{b}");
    }
    let (said, d) = first_answer(&fx, "Add a print button to each ticket").await;
    assert!(said.contains("stays one ticket"), "{said}");
    assert_eq!(d["kind"], "idea");
    assert_eq!(d["subs"], json!([]));
    assert_eq!(d["split"], false);
}

#[tokio::test]
async fn the_wizard_files_sub_tickets_into_an_epic_with_no_parent() {
    let fx = Fx::new();
    let (_, c) = fx
        .call(Method::POST, &format!("{F}/chats"), Some(json!({})))
        .await;
    fx.call(Method::GET, &format!("{F}/tickets"), None).await;
    let cid = c["chat"]["cid"].as_str().unwrap().to_owned();
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Start a new ticket", "files": [], "version": c["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    assert!(
        got["lines"][1]["text"]
            .as_str()
            .unwrap()
            .starts_with("Is this an idea")
    );
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/choose"),
        Some(json!({"seq": 2, "choice": "c1", "version": got["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(
            json!({"text": "A search box for finding tickets", "files": [], "version": got["chat"]["version"]}),
        ),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    let last = got["lines"].as_array().unwrap().last().unwrap().clone();
    assert!(last["text"].as_str().unwrap().contains("#415"));
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/choose"),
        Some(json!({"seq": last["seq"], "choice": "c1", "version": got["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    let card = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["draft"].is_object())
        .unwrap()
        .clone();
    assert_eq!(card["draft"]["subs"].as_array().unwrap().len(), 3);
    let (status, filed) = fx
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/draft/file"),
            Some(json!({"version": got["chat"]["version"]})),
        )
        .await;
    assert_eq!(status, 200, "{filed}");
    assert_eq!(filed["number"], 415);
    assert_eq!(filed["epic"], 415);
    assert_eq!(filed["subs"].as_array().unwrap().len(), 3);
    fx.app.settled().await;
    let got = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await
        .1;
    let texts: Vec<String> = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        texts
            .iter()
            .any(|t| t.contains("filed 3 sub-tickets of epic #415")),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("They are part of epic **#415"))
    );
    assert!(!texts.iter().any(|t| t.contains("backlog")));
    let (_, tickets) = fx.call(Method::GET, &format!("{F}/tickets"), None).await;
    let epic = tickets["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["n"] == 415)
        .unwrap()
        .clone();
    assert_eq!(
        epic["parts"],
        json!([416, 418, 419, 420, 458, 459, 460]),
        "{epic}"
    );
    assert!(
        !tickets.to_string().contains("\"n\":442,"),
        "no parent is filed"
    );
}

#[tokio::test]
async fn a_chat_about_another_persons_id_and_a_ticket() {
    let fx = Fx::new();
    let (_, c) = fx
        .call(Method::POST, &format!("{F}/chats"), Some(json!({})))
        .await;
    let cid = c["chat"]["cid"].as_str().unwrap().to_owned();
    fx.call(Method::GET, &format!("{F}/tickets"), None).await;
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": "Compare with #bq7k4m9x2 and #432", "files": [], "version": c["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let (_, got) = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await;
    let all = got.to_string();
    assert!(all.contains("Chats are one-to-one"));
    assert!(all.contains("Start a chat about #432"));
}

#[tokio::test]
async fn a_message_in_the_wrong_chat_is_pointed_to_the_right_one() {
    let fx = Fx::new();
    let (_, c) = fx
        .call(Method::POST, &format!("{F}/chats"), Some(json!({})))
        .await;
    let cid = c["chat"]["cid"].as_str().unwrap().to_owned();
    fx.call(Method::GET, &format!("{F}/tickets"), None).await;
    fx.call(Method::POST, &format!("{F}/chats/{cid}/say"), Some(json!({"text": "Can the dark theme charts use softer colours?", "files": [], "version": c["chat"]["version"]}))).await;
    fx.app.settled().await;
    let (_, got) = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await;
    let last = got["lines"].as_array().unwrap().last().unwrap().clone();
    assert!(
        last["text"]
            .as_str()
            .unwrap()
            .contains("sounds like what you discussed"),
        "{last}"
    );
    let (status, r) = fx
        .call(
            Method::POST,
            &format!("{F}/chats/{cid}/choose"),
            Some(json!({"seq": last["seq"], "choice": "c1", "version": got["chat"]["version"]})),
        )
        .await;
    assert_eq!(status, 202);
    let there = r["go"]["cid"].as_str().unwrap().to_owned();
    fx.app.settled().await;
    let (_, got) = fx
        .call(Method::GET, &format!("{F}/chats/{there}"), None)
        .await;
    assert_eq!(got["chat"]["title"], "Dark mode for the dashboard");
    assert!(got.to_string().contains("softer colours"));
}

#[tokio::test]
async fn reset_brings_the_sample_back() {
    let fx = Fx::new();
    fx.call(
        Method::POST,
        "/api/history/clear",
        Some(json!({"confirm": "clear"})),
    )
    .await;
    let (_, s) = fx.call(Method::GET, &format!("{F}/state"), None).await;
    assert!(s["chats"].as_array().unwrap().is_empty());
    let (status, _) = fx.call(Method::POST, "/fixture/reset", None).await;
    assert_eq!(status, 200);
    let (_, s) = fx.call(Method::GET, &format!("{F}/state"), None).await;
    assert_eq!(s["chats"].as_array().unwrap().len(), 8);
}

#[tokio::test]
async fn the_sample_chats_keep_the_prototypes_ids_and_lines() {
    let fx = Fx::new();
    for _ in 0..2 {
        let (status, got) = fx
            .call(Method::GET, &format!("{F}/chats/dk4m6de2h"), None)
            .await;
        assert_eq!(status, 200);
        assert_eq!(got["chat"]["ticket"], 421);
        let (status, got) = fx
            .call(Method::GET, &format!("{F}/chats/sb9x4tk3q"), None)
            .await;
        assert_eq!(status, 200);
        assert_eq!(got["chat"]["title"], "Search box for tickets");
        let (_, got) = fx
            .call(Method::GET, &format!("{F}/chats/wk7r3p2tm"), None)
            .await;
        assert_eq!(got["chat"]["filed"], 436);
        // An address names a line by its number: the prototype's #427 chat
        // gives the estimate in its third, and no hopeful date (D6).
        let (_, got) = fx.call(Method::GET, &format!("{F}/t/427"), None).await;
        let third = got["lines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["seq"] == 3)
            .unwrap();
        let said = third["text"].as_str().unwrap();
        assert!(said.contains("at least 5 hours") && !said.contains("day or two"));
        fx.call(Method::POST, "/fixture/reset", None).await;
    }
}

#[tokio::test]
async fn reset_forgets_the_message_limit() {
    let fx = Fx::new();
    fx.stores
        .used(
            &own(fixture::LOGIN),
            Use::Message,
            30,
            obeya::clock::now_ms(),
        )
        .unwrap();
    assert_eq!(
        fx.stores.uses_since(&own(fixture::LOGIN), Use::Message, 0),
        Ok(30)
    );
    fx.call(Method::POST, "/fixture/reset", None).await;
    assert_eq!(
        fx.stores.uses_since(&own(fixture::LOGIN), Use::Message, 0),
        Ok(0)
    );
}

#[tokio::test]
async fn the_world_and_the_seed_take_the_clock_they_are_handed() {
    let world = Arc::new(Sample::new().with_clock(|| NOW));
    let fx = Fx::at(Arc::new(FixtureIndustry(Arc::clone(&world))), world, || NOW);
    let (_, v) = fx.call(Method::GET, &format!("{F}/t/435/view"), None).await;
    // Industry's logbook opens the issue 40 hours before the world's now.
    assert_eq!(v["logbook"][0]["kind"], "opened");
    assert_eq!(v["logbook"][0]["at"], NOW / 1000 - 40 * 3600);
}

#[tokio::test]
async fn the_millwrights_ask_holds_a_logbook_entry_until_it_is_the_answer() {
    let fx = Fx::new();
    let (_, v) = fx.call(Method::GET, &format!("{F}/t/435/view"), None).await;
    assert_eq!(
        v["millwright"]["ask"]["options"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        v["millwright"]["acts"][0]["what"],
        "The millwright asked the factory to try again."
    );
    let (status, got) = fx.call(Method::GET, &format!("{F}/t/435"), None).await;
    assert_eq!(status, 200);
    fx.app.settled().await;
    let cid = got["chat"]["cid"].as_str().unwrap().to_owned();
    // The millwright's action is told in the chat once, however often the
    // view is read, and its key stays out of the page's sight (A16).
    for _ in 0..2 {
        fx.call(Method::GET, &format!("{F}/t/435/view"), None).await;
    }
    let (_, got) = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await;
    let notes: Vec<&Value> = got["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["text"] == "The millwright asked the factory to try again.")
        .collect();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["who"], "note");
    assert!(notes[0].get("internal").is_none());
    let (status, got) = fx
        .call(
            Method::DELETE,
            &format!("{F}/chats/{cid}"),
            Some(json!({"log": true, "answers_ask": false})),
        )
        .await;
    assert_eq!(status, 409);
    assert_eq!(got["ask"]["options"][0], "Merge as it is");
    // Still there: nothing is removed while the person chooses.
    let (status, _) = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await;
    assert_eq!(status, 200);
    let (status, got) = fx
        .call(
            Method::DELETE,
            &format!("{F}/chats/{cid}"),
            Some(json!({"log": true, "answers_ask": true})),
        )
        .await;
    assert_eq!(status, 200);
    assert!(got["logged"].is_string());
    let (_, v) = fx.call(Method::GET, &format!("{F}/t/435/view"), None).await;
    assert!(v["millwright"]["ask"].is_null());
    // A reset asks again.
    fx.call(Method::POST, "/fixture/reset", None).await;
    let (status, _) = fx
        .call(
            Method::POST,
            &format!("{F}/t/435/comment"),
            Some(json!({"text": "Looks fine to me.", "answers_ask": false})),
        )
        .await;
    assert_eq!(status, 409);
}

/// The sample's ticket shows a comment the person wrote, once, also when its
/// answer was lost and the press is sent again (D54); one the factory works
/// on takes none.
#[tokio::test]
async fn a_comment_is_on_the_samples_ticket_once() {
    let fx = Fx::new();
    let ask = json!({"text": "It fails.", "answers_ask": false, "press": "0a1b"});
    let post = async |n: u64| {
        let path = format!("{F}/t/{n}/comment");
        fx.call(Method::POST, &path, Some(ask.clone())).await
    };
    let shown = async || {
        let (_, v) = fx.call(Method::GET, &format!("{F}/t/432/view"), None).await;
        let log = v["logbook"].as_array().unwrap();
        log.iter().filter(|e| e["text"] == "It fails.").count()
    };
    assert_eq!((post(432).await.0, shown().await), (200, 1));
    assert_eq!((post(432).await.0, shown().await), (200, 1));
    let (status, said) = post(427).await;
    assert_eq!(status, 409);
    assert_eq!(
        said["error"],
        "The factory is working on it. Comments wait until it stops."
    );
    fx.call(
        Method::POST,
        "/fixture/reset",
        Some(json!({"comment": "lost"})),
    )
    .await;
    assert_eq!((post(432).await.0, shown().await), (502, 0));
    assert_eq!((post(432).await.0, shown().await), (200, 1));
}

#[tokio::test]
async fn an_epic_never_goes_into_the_current_release() {
    let fx = Fx::new();
    let refused = "Epic #415 goes to the next release or later: the current release takes bugs and chores only.";
    // By the epic, or by one of its tickets, which moves it whole (D8).
    for pin in [json!({"epic": 415}), json!({"issue": 419})] {
        let (status, r) = fx
            .call(
                Method::POST,
                &format!("{F}/releases/move"),
                Some(json!({"pin": pin, "to": "current", "at": 0})),
            )
            .await;
        assert_eq!(status, 409, "{r}");
        assert_eq!(r["error"], refused);
    }
    let (_, board) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    let current = board["slots"][0]["units"].as_array().unwrap();
    assert!(current.iter().all(|u| u["pin"].get("epic").is_none()));
    // Auto release never puts one there either.
    let (_, plan) = fx
        .call(Method::POST, &format!("{F}/releases/plan"), Some(json!({})))
        .await;
    for u in plan["plan"]["board"]["current"].as_array().unwrap() {
        assert!(u["pin"].get("epic").is_none(), "{u}");
    }
    // A loose ticket goes in as a patch, and an epic still moves elsewhere.
    let (status, r) = fx
        .call(
            Method::POST,
            &format!("{F}/releases/move"),
            Some(json!({"pin": {"issue": 455}, "to": "current", "at": 0})),
        )
        .await;
    assert_eq!(status, 200, "{r}");
    let (status, r) = fx
        .call(
            Method::POST,
            &format!("{F}/releases/move"),
            Some(json!({"pin": {"epic": 415}, "to": "backlog", "at": 0})),
        )
        .await;
    assert_eq!(status, 200, "{r}");
}

/// The sample news changes a ticket's state, which is in the releases
/// basis: the Releases hint goes out with it, and a move made on the board
/// read again goes through.
#[tokio::test(start_paused = true)]
async fn the_news_tells_the_releases_and_a_move_on_the_fresh_basis_goes_through() {
    use obeya::web::Fixture as _;
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    let (_, before) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let mut hints = FixtureIndustry(Arc::clone(&world)).hints(on).await.unwrap();
    Arc::clone(&world).news_start();
    // The first news changes #427 eight seconds on.
    tokio::time::sleep(Duration::from_millis(8100)).await;
    let mut heard = Vec::new();
    while let Ok(h) = hints.try_recv() {
        heard.push(h);
    }
    // As industry's sync pass sends it when it ends, and nothing more.
    assert_eq!(heard, [a::Hint::Queue, a::Hint::Tickets, a::Hint::Releases]);
    let mv =
        |basis: &Value| json!({"pin": {"issue": 455}, "to": "current", "at": 0, "basis": basis});
    let (status, r) = fx
        .call(
            Method::POST,
            &format!("{F}/releases/move"),
            Some(mv(&before["basis"])),
        )
        .await;
    assert_eq!(status, 409, "{r}");
    let (_, after) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    assert_ne!(after["basis"], before["basis"]);
    let (status, r) = fx
        .call(
            Method::POST,
            &format!("{F}/releases/move"),
            Some(mv(&after["basis"])),
        )
        .await;
    assert_eq!(status, 200, "{r}");
}

/// The stream-lost sample refuses each ask of industry's stream, and its
/// flapping variant opens each, sends the queue as industry does on each
/// open, and drops it at once (OB-98); either way the stream opens again
/// once the outage is over.
#[tokio::test]
async fn the_stream_lost_sample_refuses_and_its_flapping_variant_drops_at_once() {
    use obeya::web::Fixture as _;
    let world = Arc::new(Sample::new());
    let industry = FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    world.reset_from(br#"{"lost": 600000}"#, 0);
    assert!(matches!(industry.hints(on).await, Err(Down::Unreachable)));
    world.reset_from(br#"{"lost": 600000, "flap": true}"#, 0);
    for _ in 0..3 {
        let mut hints = industry.hints(on).await.unwrap();
        assert_eq!(hints.recv().await, Some(a::Hint::Queue));
        assert_eq!(hints.recv().await, None);
    }
    world.reset_from(br#"{"flap": true}"#, 0);
    let mut hints = industry.hints(on).await.unwrap();
    let open = tokio::time::timeout(Duration::from_millis(50), hints.recv()).await;
    assert!(open.is_err(), "{open:?}");
}

/// A person's press sends the ticket's hint alone, and the releases basis
/// stays as it was.
#[tokio::test(start_paused = true)]
async fn a_press_tells_the_ticket_alone_and_leaves_the_basis() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    fx.call(
        Method::POST,
        "/fixture/reset",
        Some(json!({"blueprint": "on"})),
    )
    .await;
    let (_, before) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let mut hints = FixtureIndustry(Arc::clone(&world)).hints(on).await.unwrap();
    let (status, got) = press(
        &fx,
        json!({"kind": "answer", "choice": obeya_core::decide::blueprint::UPDATE_ISSUE}),
    )
    .await;
    assert_eq!(status, 200, "{got}");
    tokio::time::sleep(Duration::from_secs(10)).await;
    let mut heard = Vec::new();
    while let Ok(h) = hints.try_recv() {
        heard.push(h);
    }
    assert_eq!(heard, [a::Hint::Ticket(fixture::BLUEPRINTED)]);
    let (_, after) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    assert_eq!(after["basis"], before["basis"]);
}

/// The state a press sets going changes at the end of a sync pass, as in
/// industry: the press sends the ticket's hint as it is taken, and the
/// change what the pass sends.
#[tokio::test(start_paused = true)]
async fn the_change_a_press_sets_going_tells_what_a_sync_pass_tells() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let mut hints = FixtureIndustry(Arc::clone(&world)).hints(on).await.unwrap();
    let (status, got) = fx
        .call(
            Method::POST,
            &format!("{F}/t/425/act"),
            Some(json!({"kind": "start"})),
        )
        .await;
    assert_eq!(status, 200, "{got}");
    tokio::time::sleep(Duration::from_secs(5)).await;
    let mut heard = Vec::new();
    while let Ok(h) = hints.try_recv() {
        heard.push(h);
    }
    assert_eq!(
        heard,
        [
            a::Hint::Ticket(425),
            a::Hint::Queue,
            a::Hint::Tickets,
            a::Hint::Releases
        ]
    );
}

/// The factory takes up the blueprint sample's reply later, and the
/// ticket's state changes then, at the end of a sync pass: the reply's
/// press sends the ticket hint, and the take-up what the pass sends.
#[tokio::test(start_paused = true)]
async fn the_blueprint_take_up_tells_what_a_sync_pass_tells() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    fx.call(
        Method::POST,
        "/fixture/reset",
        Some(json!({"blueprint": "on"})),
    )
    .await;
    let (_, before) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let mut hints = FixtureIndustry(Arc::clone(&world)).hints(on).await.unwrap();
    let (status, got) = press(&fx, json!({"kind": "reply", "text": "By eye."})).await;
    assert_eq!(status, 200, "{got}");
    // The reply is taken up eight seconds on.
    tokio::time::sleep(Duration::from_secs(10)).await;
    let mut heard = Vec::new();
    while let Ok(h) = hints.try_recv() {
        heard.push(h);
    }
    assert_eq!(
        heard,
        [
            a::Hint::Ticket(fixture::BLUEPRINTED),
            a::Hint::Queue,
            a::Hint::Tickets,
            a::Hint::Releases
        ]
    );
    let (_, after) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    assert_ne!(after["basis"], before["basis"]);
}

#[tokio::test]
async fn a_plan_is_asked_only_for_a_ticket_not_started() {
    let fx = Fx::new();
    let (status, r) = fx
        .call(
            Method::POST,
            &format!("{F}/t/419/act"),
            Some(json!({"kind": "plan"})),
        )
        .await;
    assert_eq!(status, 200, "{r}");
    for (n, why) in [
        (416, "This ticket is done."),
        (418, "A question waits for an answer first."),
        (424, "Its change waits for a merge."),
    ] {
        let (status, r) = fx
            .call(
                Method::POST,
                &format!("{F}/t/{n}/act"),
                Some(json!({"kind": "plan"})),
            )
            .await;
        assert_eq!(status, 409, "{n}: {r}");
        assert_eq!(r["error"], why, "{n}");
    }
}

#[tokio::test]
async fn a_release_is_prepared_then_released_in_two_presses() {
    let fx = Fx::new();
    let fx = &fx;
    let board = || async { fx.call(Method::GET, &format!("{F}/releases"), None).await.1 };
    let b = board().await;
    let mut release = b["release"].clone();
    assert!(
        obeya_core::answers::read::<obeya_core::answers::Offers>(&release)
            .is_some_and(|o| o.sound()),
        "{release}"
    );
    // Next has open tickets: the minor is off and says why; the patch is on.
    assert_eq!(release["minor"]["version"], "0.9.0");
    assert_eq!(release["minor"]["prepare"]["can"], false);
    assert!(
        release["minor"]["prepare"]["why"]
            .as_str()
            .unwrap()
            .ends_with("tickets in 0.9 are still open."),
        "{release}"
    );
    assert_eq!(release["patch"]["version"], "0.8.1");
    assert_eq!(
        release["patch"]["prepare"],
        json!({"can": true, "why": null})
    );
    assert_eq!(
        release["patch"]["release"],
        json!({"can": false, "why": "Prepare the release first."})
    );
    let press = |step: &'static str, kind: &'static str| async move {
        fx.call(
            Method::POST,
            &format!("{F}/releases/{step}"),
            Some(json!({"kind": kind})),
        )
        .await
    };
    let (status, r) = press("release", "patch").await;
    assert_eq!(
        (status, r["error"].as_str()),
        (409, Some("Prepare the release first."))
    );
    let (status, r) = press("prepare", "minor").await;
    assert_eq!(status, 409);
    assert_eq!(r["error"], release["minor"]["prepare"]["why"]);
    let (status, r) = fx
        .call(
            Method::POST,
            &format!("{F}/releases/prepare"),
            Some(json!({"kind": "major"})),
        )
        .await;
    assert_eq!(status, 400, "{r}");

    // Prepared: the patch has its bump, its changes and its preview.
    let (status, r) = press("prepare", "patch").await;
    assert_eq!(status, 200, "{r}");
    assert_eq!(r["said"], "The release of 0.8.1 is prepared.");
    assert_eq!(r["pull"]["number"], 480);
    release = board().await["release"].clone();
    let patch = &release["patch"];
    assert_eq!(patch["state"], "prepared");
    assert_eq!(patch["release"]["can"], true);
    assert_eq!(patch["changes"].as_array().unwrap().len(), 2);
    assert_eq!(
        patch["changes"][0],
        json!({"issue": 406, "title": "Copy keeps the line breaks", "kind": "bug"})
    );
    assert_eq!(
        patch["uat"],
        json!({"url": "https://uat-480.acme.tehas/", "state": "serving"})
    );
    assert!(patch["notes"].is_string());
    // Only one release can be pending.
    assert_eq!(
        release["minor"]["prepare"]["why"],
        "A version bump waits to be released."
    );
    assert_eq!(
        release["minor"]["release"]["why"],
        "Another version bump waits to be released."
    );
    assert_eq!(press("prepare", "patch").await.0, 409);

    // Released: merged, and the next patch is the one offered.
    let (status, r) = press("release", "patch").await;
    assert_eq!(status, 200, "{r}");
    assert_eq!(
        r["said"],
        "The version bump to 0.8.1 is merged. The release is tagged next."
    );
    release = board().await["release"].clone();
    assert_eq!(release["patch"]["state"], "none");
    assert_eq!(release["patch"]["version"], "0.8.2");
    assert_eq!(release["patch"]["prepare"]["can"], true);
    assert!(release["patch"]["changes"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn a_board_answer_without_the_release_presses_reads_as_unreadable() {
    let fx = Fx::new();
    let (status, _) = fx
        .call(
            Method::POST,
            "/fixture/reset",
            Some(json!({"presses": "unread"})),
        )
        .await;
    assert_eq!(status, 200);
    let (status, b) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    assert_eq!(status, 200);
    // Obeya passes them on as null, so the page shows them off and
    // unreadable (D24).
    assert!(b.get("release").is_some_and(Value::is_null), "{b}");
    assert!(b["slots"].is_array());
}

/// The `left_out` sample (OB-66, hand-made until industry's recorded samples
/// land): the tickets and releases answers leave the tickets out and list
/// them, in issue order; the plain sample has no list.
#[tokio::test]
async fn the_left_out_sample_lists_the_tickets_it_leaves_out() {
    use obeya::web::Fixture as _;
    let world = Arc::new(Sample::new());
    let fx = FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "fixture",
        factory: fixture::FACTORY,
    };
    let want: Vec<(u64, String)> = fixture::LEFT_OUT
        .iter()
        .map(|(n, w)| (*n, (*w).to_owned()))
        .collect();
    let listed = |u: &[a::LeftOut]| -> Vec<(u64, String)> {
        u.iter().map(|x| (x.issue, x.why.clone())).collect()
    };
    let issues = |b: &a::Releases| -> Vec<u64> {
        b.slots
            .iter()
            .flat_map(|s| &s.units)
            .flat_map(|u| &u.tickets)
            .map(|t| t.issue)
            .collect()
    };
    let board = |r: a::Board| match r {
        a::Board::Read(Answered {
            read: a::ReleasesAnswer::Board(b),
            ..
        }) => b,
        _ => panic!("the board reads"),
    };
    assert!(fx.tickets(on).await.unwrap().left_out.is_empty());
    let plain = board(fx.releases(on).await.unwrap());
    assert!(plain.left_out.is_empty());
    for (n, _) in fixture::LEFT_OUT {
        assert!(issues(&plain).contains(&n), "#{n} is on the plain board");
    }
    world.reset_from(br#"{"tickets": "left-out"}"#, 0);
    let t = fx.tickets(on).await.unwrap();
    assert_eq!(listed(&t.left_out), want);
    let b = board(fx.releases(on).await.unwrap());
    assert_eq!(listed(&b.left_out), want);
    // A listed ticket is never also a row, nor on the board.
    for (n, _) in fixture::LEFT_OUT {
        assert!(t.tickets.iter().all(|r| r.issue != n), "#{n} is a row");
        assert!(!issues(&b).contains(&n), "#{n} is on the board");
    }
    // The row flags, written from industry's reservation: one row unread,
    // on both answers, and one whose pull requests read in part.
    let flagged = |f: fn(&a::Row) -> bool| -> Vec<u64> {
        t.tickets.iter().filter(|r| f(r)).map(|r| r.issue).collect()
    };
    assert_eq!(flagged(|r| r.unread), [fixture::ROW_UNREAD]);
    assert_eq!(flagged(|r| r.changes_unread), [fixture::CHANGES_UNREAD]);
    let unread: Vec<u64> = b
        .slots
        .iter()
        .flat_map(|s| &s.units)
        .flat_map(|u| &u.tickets)
        .filter(|x| x.unread)
        .map(|x| x.issue)
        .collect();
    assert_eq!(unread, [fixture::ROW_UNREAD]);
}

/// The `board` sample (OB-107): industry refuses the releases with a 409
/// whose body is the board beside its error, so the oracle can show that a
/// refusal is never read as a board (A10). The refusal is a refusal, and
/// the body as it came holds a whole board.
#[tokio::test]
async fn the_refused_board_sample_refuses_with_a_board_in_its_body() {
    use obeya::web::Fixture as _;
    let world = Arc::new(Sample::new());
    let fx = FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "fixture",
        factory: fixture::FACTORY,
    };
    world.reset_from(br#"{"board": "refused"}"#, 0);
    match fx.releases(on).await {
        Err(Fail::Refused(r)) => assert_eq!(r.why, Why::Conflict),
        other => panic!("the releases are refused: {other:?}"),
    }
    let (status, bytes) = world.last_answer().expect("an answer");
    assert_eq!(status, 409);
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(body["title"].is_string(), "{body}");
    assert!(
        serde_json::from_value::<a::Releases>(body).is_ok(),
        "the refusal's body is a board"
    );
    world.reset_from(b"{}", 0);
    assert!(matches!(fx.releases(on).await, Ok(a::Board::Read(_))));
}

/// The releases-unread sample (OB-57): the releases fail to read while the
/// tickets still read, and the plain sample reads both.
#[tokio::test]
async fn the_releases_unread_sample_fails_the_releases_alone() {
    use obeya::web::Fixture as _;
    let world = Arc::new(Sample::new());
    let fx = FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "fixture",
        factory: fixture::FACTORY,
    };
    assert!(fx.releases(on).await.is_ok());
    world.reset_from(br#"{"releases": "unread"}"#, 0);
    let r = fx.releases(on).await;
    assert!(
        matches!(r, Err(ref f) if !matches!(f, Fail::Down(Down::SignIn | Down::NotReader))),
        "{r:?}"
    );
    assert!(!fx.tickets(on).await.unwrap().tickets.is_empty());
    world.reset_from(b"{}", 0);
    assert!(fx.releases(on).await.is_ok());
}

#[tokio::test]
async fn a_ticket_whose_pull_requests_were_not_read_says_so_and_draws_none() {
    let fx = Fx::new();
    let link = |v: &Value| {
        v["progress"]["detail"]["rows"]
            .to_string()
            .contains(r#""kind":"link""#)
    };
    let (_, v) = fx.call(Method::GET, &format!("{F}/t/424/view"), None).await;
    assert_eq!(v["changes_unread"], false);
    assert!(link(&v), "{v}");
    let (status, _) = fx
        .call(
            Method::POST,
            "/fixture/reset",
            Some(json!({"changes": "unread"})),
        )
        .await;
    assert_eq!(status, 200);
    // The page is passed industry's flag, and no pull request is drawn.
    let (status, v) = fx.call(Method::GET, &format!("{F}/t/424/view"), None).await;
    assert_eq!(status, 200);
    assert_eq!(v["changes_unread"], true);
    assert!(!link(&v), "{v}");
    let (_, v) = fx.call(Method::GET, &format!("{F}/t/435/view"), None).await;
    assert_eq!(v["changes_unread"], false);
}

#[tokio::test]
async fn a_ticket_is_closed_by_industrys_rules_and_leaves_the_open_list() {
    let fx = Fx::new();
    let close = |n: u64, body: Value| {
        let fx = &fx;
        async move {
            fx.call(Method::POST, &format!("{F}/t/{n}/act"), Some(body))
                .await
        }
    };
    let actions = |v: &Value| v["actions"].as_array().cloned().unwrap_or_default();
    let close_of = |v: &Value| actions(v).into_iter().find(|a| a["kind"] == "close");
    // Offered, and off with why for work under way and an epic with open tickets.
    let (_, v) = fx.call(Method::GET, &format!("{F}/t/440/view"), None).await;
    let a = close_of(&v).expect("close is listed");
    assert_eq!(a["enabled"], false);
    assert_eq!(
        a["why"],
        "#440 is being worked on. It can be closed once that ends."
    );
    assert_eq!(
        a["reasons"],
        json!(["completed", "not_planned", "duplicate"])
    );
    let (_, v) = fx.call(Method::GET, &format!("{F}/t/415/view"), None).await;
    assert_eq!(
        close_of(&v).unwrap()["why"],
        "Epic #415 has 3 open tickets. Close them first."
    );
    for (n, body, why) in [
        (
            440,
            json!({"kind": "close", "reason": "completed"}),
            "#440 is being worked on. It can be closed once that ends.",
        ),
        (
            415,
            json!({"kind": "close", "reason": "completed"}),
            "Epic #415 has 3 open tickets. Close them first.",
        ),
        (
            416,
            json!({"kind": "close", "reason": "completed"}),
            "It is closed already.",
        ),
        (
            446,
            json!({"kind": "close", "reason": "duplicate", "of": 999}),
            "There is no ticket #999 here.",
        ),
    ] {
        let (status, r) = close(n, body).await;
        assert_eq!((status, r["error"].as_str()), (409, Some(why)), "{n}");
    }
    // A ticket in review keeps its pull request.
    let (status, r) = close(424, json!({"kind": "close", "reason": "not_planned"})).await;
    assert_eq!(status, 200, "{r}");
    // Industry says "pull request"; Obeya names no tracker's parts.
    assert_eq!(
        r["said"],
        "#424 is closed as not planned. Its change #454 stays open."
    );
    let (status, r) = close(446, json!({"kind": "close", "reason": "duplicate", "of": 432, "note": "Same as the search box."})).await;
    assert_eq!(status, 200, "{r}");
    assert_eq!(r["said"], "#446 is closed as a duplicate of #432.");
    let log = r["view"]["logbook"].as_array().unwrap();
    let n = log.len();
    assert_eq!(log[n - 2]["kind"], "");
    assert_eq!(
        log[n - 2]["text"],
        "Duplicate of #432.\n\nSame as the search box.\n\nalice closed this as a duplicate of #432."
    );
    assert_eq!(log[n - 1]["kind"], "closed");
    assert_eq!(
        (log[n - 1]["reason"].as_str(), log[n - 1]["of"].as_u64()),
        (Some("duplicate"), Some(432))
    );
    assert!(close_of(&r["view"]).is_none(), "nothing left to close");
    assert!(actions(&r["view"]).is_empty());
    let (_, t) = fx.call(Method::GET, &format!("{F}/tickets"), None).await;
    let listed: Vec<u64> = t["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|x| x["n"].as_u64())
        .collect();
    assert!(
        !listed.contains(&446) && !listed.contains(&424) && listed.contains(&432),
        "{listed:?}"
    );
    let (status, r) = close(446, json!({"kind": "close", "reason": "completed"})).await;
    assert_eq!(
        (status, r["error"].as_str()),
        (409, Some("It is closed already."))
    );
    // Refusals industry has too, which Obeya's server makes first: another
    // ticket named by a close that is not a duplicate, and a note too long.
    for (body, why) in [
        (
            json!({"kind": "close", "reason": "completed", "of": 432}),
            "Only a duplicate names another ticket.",
        ),
        (
            json!({"kind": "close", "reason": "completed", "note": "x".repeat(2001)}),
            "A note is at most 2000 characters.",
        ),
    ] {
        let (status, r) = close(455, body).await;
        assert_eq!((status, r["error"].as_str()), (400, Some(why)));
    }
    // With no note, the comment says only who closed it and how.
    let (status, r) = close(455, json!({"kind": "close", "reason": "completed"})).await;
    assert_eq!(status, 200, "{r}");
    assert_eq!(r["said"], "#455 is closed as done.");
    let log = r["view"]["logbook"].as_array().unwrap();
    assert_eq!(
        log[log.len() - 2]["text"],
        "alice closed this as completed."
    );
}

/// A factory kept by labels alone (D25), as industry shows one: its tickets
/// unmanaged, no press and no question in a ticket's view, every press
/// refused with industry's sentence (said without the tracker's name), an
/// answer refused by Obeya as there is no question, and no releases planned.
#[tokio::test]
async fn a_factory_kept_by_labels_alone_lists_no_press_and_refuses_each() {
    let fx = Fx::new();
    let (status, _) = fx
        .call(
            Method::POST,
            "/fixture/reset",
            Some(json!({"kept": "labels"})),
        )
        .await;
    assert_eq!(status, 200);
    for n in [455, 431, 418, 415] {
        let (_, v) = fx.call(Method::GET, &format!("{F}/t/{n}/view"), None).await;
        assert_eq!(v["managed"], false, "{n}: {v}");
        assert_eq!(v["actions"], json!([]), "{n}: {v}");
        assert!(v["question"].is_null(), "{n}: {v}");
    }
    for (n, body) in [
        (455, json!({"kind": "close", "reason": "completed"})),
        (455, json!({"kind": "hold", "reason": "Waits for design"})),
        (455, json!({"kind": "top"})),
        (431, json!({"kind": "retry"})),
    ] {
        let (status, r) = fx
            .call(Method::POST, &format!("{F}/t/{n}/act"), Some(body.clone()))
            .await;
        assert_eq!(status, 409, "{body}: {r}");
        assert_eq!(
            r["error"], "This factory's tickets are kept in the tracker alone. Change it there.",
            "{body}"
        );
    }
    // The ticket asks no question, so an answer is refused in Obeya's words
    // before industry is asked (D26).
    let body = json!({"kind": "answer", "choice": "Per account"});
    let (status, r) = fx
        .call(Method::POST, &format!("{F}/t/418/act"), Some(body.clone()))
        .await;
    assert_eq!(status, 409, "{body}: {r}");
    assert_eq!(
        r["error"], "That answer is not one the question offers now.",
        "{body}"
    );
    let (_, t) = fx.call(Method::GET, &format!("{F}/tickets"), None).await;
    let tickets = t["tickets"].as_array().unwrap();
    assert!(!tickets.is_empty());
    assert!(tickets.iter().all(|t| t["release"].is_null()), "{t}");
    let (status, board) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    assert_eq!(status, 404, "{board}");
    assert_eq!(board["error"], "This factory plans no releases.");
}

/// The lines of a new chat whose first words are `text`, in a world reset
/// with `sample`.
async fn first_words(fx: &Fx, sample: Value, text: &str) -> Vec<Value> {
    fx.call(Method::POST, "/fixture/reset", Some(sample)).await;
    let (_, c) = fx
        .call(Method::POST, &format!("{F}/chats"), Some(json!({})))
        .await;
    let cid = c["chat"]["cid"].as_str().unwrap().to_owned();
    fx.call(
        Method::POST,
        &format!("{F}/chats/{cid}/say"),
        Some(json!({"text": text, "files": [], "version": c["chat"]["version"]})),
    )
    .await;
    fx.app.settled().await;
    let (_, got) = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await;
    got["lines"].as_array().unwrap().clone()
}

#[tokio::test]
async fn the_sample_plugin_shapes_a_turn_and_a_503_means_no_skills() {
    let fx = Fx::new();
    let asked = "Add a print button to each ticket";
    let lines = first_words(&fx, json!({"skills": "plugin"}), asked).await;
    let draft = lines.iter().find(|l| l["draft"].is_object()).unwrap();
    assert_eq!(
        draft["draft"]["shaped"]["labels"],
        json!(["Spec interview"])
    );
    let said = lines
        .iter()
        .find(|l| l["who"] == "helper" && l["text"] != "")
        .unwrap();
    assert_eq!(said["shaped"], json!(["Spec interview"]));
    assert!(
        said["text"]
            .as_str()
            .unwrap()
            .contains("(https://example.org/spec-guide)")
    );
    for sample in [json!({"skills": "down"}), json!({})] {
        let lines = first_words(&fx, sample, asked).await;
        let draft = lines.iter().find(|l| l["draft"].is_object()).unwrap();
        assert!(draft["draft"].get("shaped").is_none());
        assert!(lines.iter().all(|l| l.get("shaped").is_none()));
        assert!(
            !lines
                .iter()
                .any(|l| l["text"].as_str().unwrap().contains("spec-guide"))
        );
    }
}

/// The typed logbook entry writes its keys where the untyped `json!`
/// literal wrote them (D34, D15): the plugin's answer on #418 holds its
/// `how`, `by` and `plugin` between `kind` and `text`, and a closing
/// holds `reason` and `of` before its `url`. `Serialize` writes flattened
/// fields last, so the entry writes its map by hand and this holds the
/// fixture's own answer bytes.
#[tokio::test]
async fn the_logbook_entries_keep_their_key_order() {
    let world = Arc::new(Sample::new().with_clock(|| NOW));
    let industry = Arc::new(FixtureIndustry(Arc::clone(&world)));
    let shared: Arc<dyn Industry> = industry.clone();
    let fx = Fx::at(shared, Arc::clone(&world), || NOW);
    fx.call(
        Method::POST,
        "/fixture/reset",
        Some(json!({"skills": "plugin"})),
    )
    .await;
    let on = On {
        session: "s3ss10n",
        factory: fixture::FACTORY,
    };
    industry.ticket(on, 418).await.unwrap();
    let (_, bytes) = world.last_answer().expect("the fixture answered");
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let log = v["logbook"].as_array().unwrap().clone();
    let answer = log
        .iter()
        .find(|e| e["id"] == "c-plugin")
        .expect("the sample plugin answered #418");
    assert_eq!(
        serde_json::to_string(answer).unwrap(),
        format!(
            "{{\"id\":\"c-plugin\",\"at\":{},\"who\":\"tehas\",\"kind\":\"answer\",\
             \"how\":\"plugin\",\"by\":\"tehas\",\
             \"plugin\":{{\"name\":\"spec-interview\",\"commit\":\"{}\"}},\
             \"text\":\"Per account.\",\"more\":0,\
             \"url\":\"https://example.com/acme/acme-web/issues/418#c-plugin\"}}",
            NOW / 1000 - 10 * 3600,
            "5a3c1e0d9b8f7a6e5d4c3b2a1f0e9d8c7b6a5f4e"
        )
    );
    // A closing: the entry it adds, as the fixture sends it. The port is
    // asked directly and its answer read at once: the page's act route
    // tells the person's views, and their next read would then be the
    // world's last answer instead of the close's.
    industry
        .close(
            on,
            446,
            &k::Close {
                reason: k::CloseReason::Duplicate,
                of: Some(432),
                note: Some("Same.".to_owned()),
            },
        )
        .await
        .expect("the fixture closes #446");
    let (_, bytes) = world.last_answer().expect("the fixture answered the close");
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    let closed = v["logbook"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "closed")
        .expect("the closing entry");
    assert_eq!(
        serde_json::to_string(closed).unwrap(),
        format!(
            "{{\"id\":\"closed\",\"at\":{},\"who\":\"alice\",\"kind\":\"closed\",\
             \"text\":\"\",\"more\":0,\"reason\":\"duplicate\",\"of\":432,\
             \"url\":\"https://example.com/acme/acme-web/issues/446\"}}",
            NOW / 1000
        )
    );
}

/// The blueprint sample's ticket as Obeya reads it from the fixture.
async fn blueprinted(fx: &Fx) -> Value {
    let (status, v) = fx
        .call(
            Method::GET,
            &format!("{F}/t/{}/view", fixture::BLUEPRINTED),
            None,
        )
        .await;
    assert_eq!(status, 200, "{v}");
    v
}

async fn press(fx: &Fx, act: Value) -> (u16, Value) {
    fx.call(
        Method::POST,
        &format!("{F}/t/{}/act", fixture::BLUEPRINTED),
        Some(act),
    )
    .await
}

/// The notes in the person's chat about ticket `n`.
async fn notes(fx: &Fx, n: u64) -> Vec<String> {
    let (_, t) = fx.call(Method::GET, &format!("{F}/t/{n}"), None).await;
    let cid = t["chat"]["cid"].as_str().unwrap().to_owned();
    let (_, c) = fx
        .call(Method::GET, &format!("{F}/chats/{cid}"), None)
        .await;
    c["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["who"] == "note")
        .map(|l| l["text"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn the_blueprint_sample_takes_an_answer_by_its_word_and_posts_nothing() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    fx.call(
        Method::POST,
        "/fixture/reset",
        Some(json!({"blueprint": "on"})),
    )
    .await;
    let v = blueprinted(&fx).await;
    assert_eq!(v["state"]["kind"], "question");
    let both = json!([
        {"label": obeya_core::decide::blueprint::UPDATE_ISSUE, "choice": "update"},
        {"label": obeya_core::decide::blueprint::END_SESSION, "choice": "end"}
    ]);
    assert_eq!(v["question"]["answers"], both);
    assert!(
        v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["kind"] == "reply" && a["enabled"] == true)
    );
    assert_eq!(v["logbook"].as_array().unwrap().len(), 2);
    assert_eq!(v["logbook"][1]["text"], fixture::bp_question());
    assert!(!fixture::bp_question().contains("[ ]"));
    assert!(v["pending"].is_null());
    assert!(notes(&fx, fixture::BLUEPRINTED).await.is_empty());
    // The page sends the label; industry is sent its word.
    let end = json!({"kind": "answer", "choice": obeya_core::decide::blueprint::END_SESSION});
    let (status, got) = press(&fx, end.clone()).await;
    assert_eq!(status, 200, "{got}");
    let v = &got["view"];
    // No comment, and every answer still offered: the one sent waits.
    assert_eq!(v["question"]["answers"], both);
    assert_eq!(v["logbook"].as_array().unwrap().len(), 2);
    assert_eq!(v["logbook"][1]["text"], fixture::bp_question());
    assert_eq!(v["pending"]["kind"], "answer");
    assert_eq!(v["pending"]["choice"], "end");
    assert_eq!(v["pending"]["stale"], false);
    assert_eq!(v["state"]["kind"], "question");
    assert_eq!(
        notes(&fx, fixture::BLUEPRINTED).await,
        [
            format!(
                "@{} answered End this planning session on #{}",
                fixture::LOGIN,
                fixture::BLUEPRINTED
            ),
            "The answer \u{201c}End this planning session\u{201d} is sent. The factory acts on it at its next look."
                .to_owned()
        ]
    );
    // The same press again is refused in industry's words.
    let (status, again) = press(&fx, end).await;
    assert_eq!(status, 409);
    assert_eq!(again["error"], obeya_core::decide::presses::SENT_ALREADY);
    // The other answer is sent, and replaces the one that waits.
    let (status, other) = press(
        &fx,
        json!({"kind": "answer", "choice": obeya_core::decide::blueprint::UPDATE_ISSUE}),
    )
    .await;
    assert_eq!(status, 200, "{other}");
    assert_eq!(other["view"]["pending"]["choice"], "update");
    // A label the question does not offer is refused before anything goes.
    for bad in [
        json!({"kind": "answer", "choice": "Adopt all"}),
        json!({"kind": "answer", "choice": "update"}),
    ] {
        let (status, no) = press(&fx, bad).await;
        assert_eq!(status, 409, "{no}");
        assert_eq!(
            no["error"],
            "That answer is not one the question offers now."
        );
    }
    // An answer that names no label is not a press at all.
    let (status, no) = press(&fx, json!({"kind": "answer"})).await;
    assert_eq!(
        (status, no["error"].as_str()),
        (400, Some("That is not a press."))
    );
    // The flow has the two answers by their words, and nothing written.
    let on = On {
        session: "fixture",
        factory: fixture::FACTORY,
    };
    let flow = FixtureIndustry(world)
        .flow(on, fixture::BLUEPRINTED)
        .await
        .unwrap();
    let presses: Vec<(String, String)> = flow
        .events
        .iter()
        .filter(|e| e.kind == a::FlowKind::Press && !e.rest().present("refused"))
        .map(|e| (e.rest().json_of("words"), e.rest().json_of("wrote")))
        .collect();
    let (end, update, none) = (
        "\"alice answered: end\"".to_owned(),
        "\"alice answered: update\"".to_owned(),
        "null".to_owned(),
    );
    assert_eq!(presses, [(end.clone(), none.clone()), (update, none)]);
    assert!(
        flow.events
            .iter()
            .all(|e| e.kind != a::FlowKind::of("edit"))
    );
}

/// The fixture's industry, where an answer press comes to `outcome`. Every
/// other ask goes to the fixture, which answers the port's methods alone.
struct Answering(FixtureIndustry, fn() -> Fail);

type Asked<'a, T> = obeya_port::Fut<'a, Result<T, Fail>>;

impl Industry for Answering {
    fn take<'a>(&'a self, code: &'a str, verifier: &'a str) -> Asked<'a, a::Taken> {
        self.0.take(code, verifier)
    }

    fn me<'a>(&'a self, session: &'a str) -> Asked<'a, a::Me> {
        self.0.me(session)
    }

    fn sign_out<'a>(&'a self, session: &'a str) -> Asked<'a, a::SignedOut> {
        self.0.sign_out(session)
    }

    fn access<'a>(&'a self, on: On<'a>) -> Asked<'a, a::Access> {
        self.0.access(on)
    }

    fn tickets<'a>(&'a self, on: On<'a>) -> Asked<'a, a::Tickets> {
        self.0.tickets(on)
    }

    fn releases<'a>(&'a self, on: On<'a>) -> Asked<'a, a::Board> {
        self.0.releases(on)
    }

    fn ticket<'a>(&'a self, on: On<'a>, n: u64) -> Asked<'a, a::Ticket> {
        self.0.ticket(on, n)
    }

    fn console<'a>(&'a self, on: On<'a>, n: u64, offset: Option<u64>) -> Asked<'a, a::Console> {
        self.0.console(on, n, offset)
    }

    fn flow<'a>(&'a self, on: On<'a>, n: u64) -> Asked<'a, a::Flow> {
        self.0.flow(on, n)
    }

    fn may_report<'a>(&'a self, on: On<'a>) -> Asked<'a, a::ReportCan> {
        self.0.may_report(on)
    }

    fn skills<'a>(&'a self, on: On<'a>) -> Asked<'a, a::Skills> {
        self.0.skills(on)
    }

    fn hints<'a>(
        &'a self,
        on: On<'a>,
    ) -> obeya_port::Fut<'a, Result<tokio::sync::mpsc::Receiver<a::Hint>, Down>> {
        self.0.hints(on)
    }

    fn plan<'a>(&'a self, on: On<'a>) -> Asked<'a, Answered<a::Planned>> {
        self.0.plan(on)
    }

    fn apply<'a>(&'a self, on: On<'a>, ask: &'a k::ApplyAsk) -> Asked<'a, Answered<a::Applied>> {
        self.0.apply(on, ask)
    }

    fn move_unit<'a>(&'a self, on: On<'a>, ask: &'a k::MoveAsk) -> Asked<'a, Answered<a::Placed>> {
        self.0.move_unit(on, ask)
    }

    fn prepare<'a>(
        &'a self,
        on: On<'a>,
        kind: k::ReleaseKind,
    ) -> Asked<'a, Answered<a::ReleasePressed>> {
        self.0.prepare(on, kind)
    }

    fn release<'a>(
        &'a self,
        on: On<'a>,
        kind: k::ReleaseKind,
    ) -> Asked<'a, Answered<a::ReleasePressed>> {
        self.0.release(on, kind)
    }

    fn press<'a>(&'a self, on: On<'a>, n: u64, press: &'a Press) -> Asked<'a, Answered<View>> {
        if matches!(press, Press::Answer(_)) {
            let f = self.1;
            Box::pin(async move { Err(f()) })
        } else {
            self.0.press(on, n, press)
        }
    }

    fn close<'a>(&'a self, on: On<'a>, n: u64, close: &'a k::Close) -> Asked<'a, a::Closed> {
        self.0.close(on, n, close)
    }

    fn add_point<'a>(&'a self, on: On<'a>, n: u64, point: &'a str) -> Asked<'a, a::TextAdded> {
        self.0.add_point(on, n, point)
    }

    fn change<'a>(&'a self, on: On<'a>, n: u64, ask: &'a k::ChangeAsk) -> Asked<'a, a::Changed> {
        self.0.change(on, n, ask)
    }

    fn comment<'a>(&'a self, on: On<'a>, n: u64, ask: &'a k::CommentAsk) -> Asked<'a, a::Comment> {
        self.0.comment(on, n, ask)
    }

    fn file<'a>(&'a self, on: On<'a>, ask: &'a k::FileAsk) -> Asked<'a, a::Filed> {
        self.0.file(on, ask)
    }

    fn report<'a>(&'a self, on: On<'a>, ask: &'a k::ReportAsk) -> Asked<'a, a::Reported> {
        self.0.report(on, ask)
    }
}

#[tokio::test]
async fn an_answer_the_factory_may_have_taken_says_so_and_notes_nothing() {
    let may = "The factory did not say in time whether it has the answer. The ticket shows it on its next look.";
    type Outcome = fn() -> Fail;
    let outcomes: [(Outcome, u16, &str); 4] = [
        (|| Fail::Refused(Refusal::new(Why::Late, None)), 504, may),
        (|| Fail::Down(Down::Unheard), 504, may),
        (
            || Fail::Refused(Refusal::new(Why::Invalid, Some("the body is not a press"))),
            409,
            "That answer could not be sent.",
        ),
        (
            || {
                Fail::Refused(Refusal::new(
                    Why::Conflict,
                    Some(obeya_core::decide::presses::SENT_ALREADY),
                ))
            },
            409,
            obeya_core::decide::presses::SENT_ALREADY,
        ),
    ];
    for (outcome, status, said) in outcomes {
        let world = Arc::new(Sample::new());
        let fx = Fx::with(
            Arc::new(Answering(FixtureIndustry(Arc::clone(&world)), outcome)),
            world,
        );
        fx.call(
            Method::POST,
            "/fixture/reset",
            Some(json!({"blueprint": "on"})),
        )
        .await;
        let (got, body) = press(
            &fx,
            json!({"kind": "answer", "choice": obeya_core::decide::blueprint::UPDATE_ISSUE}),
        )
        .await;
        assert_eq!((got, body["error"].as_str()), (status, Some(said)));
        // No note that it was answered, and no line that it waits.
        assert!(notes(&fx, fixture::BLUEPRINTED).await.is_empty(), "{said}");
        assert!(!said.contains("again"));
    }
}

#[tokio::test]
async fn the_blueprint_sample_posts_a_reply_and_its_turn_starts_later() {
    let fx = Fx::new();
    fx.call(
        Method::POST,
        "/fixture/reset",
        Some(json!({"blueprint": "on"})),
    )
    .await;
    let (status, bad) = press(&fx, json!({"kind": "reply", "text": " "})).await;
    assert_eq!(status, 400, "{bad}");
    let (status, got) = press(&fx, json!({"kind": "reply", "text": "By eye."})).await;
    assert_eq!(status, 200, "{got}");
    let v = &got["view"];
    let log = v["logbook"].as_array().unwrap();
    assert_eq!(log.len(), 3);
    assert_eq!(
        (log[2]["who"].as_str(), log[2]["text"].as_str()),
        (Some(fixture::LOGIN), Some("By eye."))
    );
    assert_eq!(v["pending"]["kind"], "reply");
    let (status, again) = press(&fx, json!({"kind": "reply", "text": "And by hand."})).await;
    assert_eq!(status, 409);
    assert_eq!(again["error"], obeya_core::decide::presses::SENT_ALREADY);
    // Elsewhere no question of the planner waits for a reply.
    let (status, none) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "reply", "text": "Hi"})),
        )
        .await;
    assert_eq!(status, 409);
    assert_eq!(
        none["error"],
        "No question of the planner waits for a reply."
    );
}

#[tokio::test]
async fn the_stale_blueprint_sample_may_be_pressed_again() {
    let fx = Fx::new();
    fx.call(
        Method::POST,
        "/fixture/reset",
        Some(json!({"blueprint": "stale"})),
    )
    .await;
    let v = blueprinted(&fx).await;
    assert_eq!(v["pending"]["kind"], "reply");
    assert_eq!(v["pending"]["stale"], true);
    let (status, got) = press(&fx, json!({"kind": "reply", "text": "Show nothing."})).await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["view"]["pending"]["stale"], false);
    // Off, the ticket is in line as ever, and nothing waits.
    fx.call(Method::POST, "/fixture/reset", None).await;
    let v = blueprinted(&fx).await;
    assert_eq!(v["state"]["kind"], "queued");
    assert!(v["pending"].is_null());
}

#[test]
fn urgent_is_a_problem_a_stop_a_question_or_the_label() {
    assert!(fixture::urgent("queued", &["bug".to_owned()]));
    assert!(fixture::urgent("queued", &["urgent".to_owned()]));
    assert!(fixture::urgent("needs_person", &[]));
    assert!(fixture::urgent("question", &[]));
    assert!(!fixture::urgent("not_ready", &[]));
    assert!(!fixture::urgent("queued", &[]));
}

#[test]
fn a_point_goes_under_one_heading_and_changes_nothing_else() {
    let body = "## What\n\nA box.\n\n## Done when\n\nIt finds tickets.";
    let once = fixture::append_agreed(body, "Keep the last words.");
    assert_eq!(
        once,
        "## What\n\nA box.\n\n## Done when\n\nIt finds tickets.\n\n## Agreed in the chat\n\n- Keep the last words.\n"
    );
    let twice = fixture::append_agreed(&once, "Show ten at most.");
    assert_eq!(
        twice,
        "## What\n\nA box.\n\n## Done when\n\nIt finds tickets.\n\n## Agreed in the chat\n\n- Keep the last words.\n- Show ten at most.\n"
    );
    assert_eq!(twice.matches("## Agreed in the chat").count(), 1);
    // A section in the middle: the bullet ends it, the rest stays.
    let middle = "## Agreed in the chat\n\n- One.\n\n## Notes\n\nKept.\n";
    assert_eq!(
        fixture::append_agreed(middle, "Two."),
        "## Agreed in the chat\n\n- One.\n- Two.\n\n## Notes\n\nKept.\n"
    );
    // A heading with nothing under it yet.
    assert_eq!(
        fixture::append_agreed("## Agreed in the chat\n", "One."),
        "## Agreed in the chat\n\n- One.\n"
    );
    assert_eq!(
        fixture::append_agreed("", "One."),
        "## Agreed in the chat\n\n- One.\n"
    );
    // A heading inside a code block is not the section.
    let code = "```\n## Agreed in the chat\n```";
    assert_eq!(
        fixture::append_agreed(code, "One."),
        "```\n## Agreed in the chat\n```\n\n## Agreed in the chat\n\n- One.\n"
    );
    // A code block inside the section does not end it.
    let inside = "## Agreed in the chat\n\n- One.\n```\n## Not a heading\n```\n";
    assert_eq!(
        fixture::append_agreed(inside, "Two."),
        "## Agreed in the chat\n\n- One.\n```\n## Not a heading\n```\n- Two.\n"
    );
}

#[test]
fn a_question_is_told_from_a_request() {
    for q in [
        "How far along is it?",
        "when will it be done",
        "Is it close",
        "ready yet?",
    ] {
        assert!(fixture::asks(q), "{q}");
    }
    for r in [
        "Please keep the footer small",
        "Change it so it is red",
        "Make it blue.",
    ] {
        assert!(!fixture::asks(r), "{r}");
    }
}

/// Ticket `n`'s kind on the tickets list.
async fn listed_kind(fx: &Fx, n: u64) -> Value {
    let (status, list) = fx.call(Method::GET, &format!("{F}/tickets"), None).await;
    assert_eq!(status, 200, "{list}");
    list["tickets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|t| t["n"] == n)
        .map(|t| t["kind"].clone())
        .unwrap_or_default()
}

/// Industry's act answers with the ticket after the press, and the
/// ticket's own view shows that at once, while the list and the releases
/// move only at the end of the next sync pass (tehas-industry #1799).
#[tokio::test(start_paused = true)]
async fn a_press_shows_its_ticket_after_at_once_and_the_list_at_the_sync_pass() {
    let fx = Fx::new();
    assert_eq!(listed_kind(&fx, 425).await, "not_ready");
    let (_, before) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    let (status, got) = fx
        .call(
            Method::POST,
            &format!("{F}/t/425/act"),
            Some(json!({"kind": "start"})),
        )
        .await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["view"]["state"]["kind"], "queued", "{got}");
    let (_, view) = fx.call(Method::GET, &format!("{F}/t/425/view"), None).await;
    assert_eq!(view["state"]["kind"], "queued", "{view}");
    // The next press reads the ticket's own state too, as industry's act
    // does: Start, before the pass, does not fit a queued ticket.
    let (status, again) = fx
        .call(
            Method::POST,
            &format!("{F}/t/425/act"),
            Some(json!({"kind": "start"})),
        )
        .await;
    assert_eq!(status, 409, "{again}");
    assert_eq!(listed_kind(&fx, 425).await, "not_ready");
    let (_, still) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    assert_eq!(still["basis"], before["basis"]);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (_, view) = fx.call(Method::GET, &format!("{F}/t/425/view"), None).await;
    assert_eq!(view["state"]["kind"], "queued", "{view}");
    assert_eq!(listed_kind(&fx, 425).await, "queued");
    let (_, after) = fx.call(Method::GET, &format!("{F}/releases"), None).await;
    assert_ne!(after["basis"], before["basis"]);
}

/// Industry's no to an ask, by its kind and sentence, or None when the ask
/// is taken.
fn refused<T>(r: Result<T, Fail>) -> Option<(Why, Option<String>)> {
    match r {
        Ok(_) => None,
        Err(Fail::Refused(r)) => Some((r.why, r.said)),
        Err(_) => panic!("not a refusal"),
    }
}

/// Industry's 409 with its sentence.
fn conflict(why: &str) -> Option<(Why, Option<String>)> {
    Some((Why::Conflict, Some(why.to_owned())))
}

const BUILT_431: &str = "#431 is being blueprinted or built. Its text can change once that ends.";

fn ask_431() -> k::ChangeAsk {
    k::ChangeAsk {
        title: "Index ticket titles and bodies".to_owned(),
        body: "## What\n\nIndex them.".to_owned(),
    }
}

/// Right after Try again, the ticket's own state runs a cycle while the
/// list still says it stopped: a change and a point are refused at once,
/// as industry reads the ticket's own state for both after the list.
#[tokio::test(start_paused = true)]
async fn right_after_try_again_a_change_and_a_point_are_refused_by_the_own_state() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    let i = FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let (status, got) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
        )
        .await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(listed_kind(&fx, 431).await, "needs_person");
    // The status alone: each route's words are for a person, and may
    // change in industry (industry #1788).
    let status = |r: Option<(Why, Option<String>)>| r.map(|(why, _)| why);
    assert_eq!(
        status(refused(i.change(on, 431, &ask_431()).await)),
        Some(Why::Conflict)
    );
    assert_eq!(
        status(refused(i.add_point(on, 431, "One more point.").await)),
        Some(Why::Conflict)
    );
}

/// After a cycle ends, the ticket's own state moves at once and the list
/// at the next sync pass: a change and a point are refused on the stale
/// list until the pass, as industry checks the synced list first for
/// both (A13).
#[tokio::test(start_paused = true)]
async fn a_change_and_a_point_are_refused_on_a_stale_list_until_the_sync_pass() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    let i = FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let (status, got) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
        )
        .await;
    assert_eq!(status, 200, "{got}");
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(listed_kind(&fx, 431).await, "running");
    world.moves(431, "review");
    assert_eq!(
        refused(i.add_point(on, 431, "One more point.").await),
        conflict(BUILT_431)
    );
    assert_eq!(
        refused(i.change(on, 431, &ask_431()).await),
        conflict(BUILT_431)
    );
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(refused(i.add_point(on, 431, "One more point.").await), None);
    assert_eq!(refused(i.change(on, 431, &ask_431()).await), None);
}

/// A part of an epic being built keeps the epic's text by the synced
/// list, in industry's words, for a point and a change alike.
#[tokio::test(start_paused = true)]
async fn a_change_or_a_point_on_an_epic_with_a_part_being_built_is_refused_by_the_list() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    let i = FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let (status, got) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
        )
        .await;
    assert_eq!(status, 200, "{got}");
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(
        refused(i.add_point(on, 432, "One more point.").await),
        conflict(
            "#431, a part of epic #430, is being blueprinted or built. \
             The epic's tickets keep their text until that ends."
        )
    );
    assert_eq!(
        refused(i.change(on, 432, &ask_431()).await),
        conflict(
            "#431, a part of epic #430, is being blueprinted or built. \
             The epic's tickets keep their text until that ends."
        )
    );
}

/// Every press industry takes sends the ticket's hint at once, before any
/// sync pass.
#[tokio::test(start_paused = true)]
async fn a_taken_press_sends_the_ticket_hint() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let mut hints = FixtureIndustry(Arc::clone(&world)).hints(on).await.unwrap();
    let (status, got) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
        )
        .await;
    assert_eq!(status, 200, "{got}");
    assert_eq!(hints.try_recv().ok(), Some(a::Hint::Ticket(431)));
}

/// Industry's change and text routes answer a ticket frozen by the synced
/// list with one whole status and body (A13, industry #1816): here a
/// sibling part of an epic whose part is being built, in
/// `text.frozen.json`'s words.
#[tokio::test(start_paused = true)]
async fn change_and_text_answer_a_ticket_frozen_by_the_list_alike() {
    let world = Arc::new(Sample::new());
    let fx = Fx::with(
        Arc::new(FixtureIndustry(Arc::clone(&world))),
        Arc::clone(&world),
    );
    let i = FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "s",
        factory: fixture::FACTORY,
    };
    let both = async |n: u64| {
        let _ = i.change(on, n, &ask_431()).await;
        let change = world.last_answer().unwrap();
        let _ = i.add_point(on, n, "One more point.").await;
        let text = world.last_answer().unwrap();
        assert_eq!(change, text, "#{n}");
        let body: Value = serde_json::from_slice(&change.1).unwrap();
        (change.0, body)
    };
    let (status, got) = fx
        .call(
            Method::POST,
            &format!("{F}/t/431/act"),
            Some(json!({"kind": "retry"})),
        )
        .await;
    assert_eq!(status, 200, "{got}");
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (status, sample) = crate::industry_samples::sample("text.frozen.json");
    let words = sample["title"]
        .as_str()
        .unwrap()
        .replace("#406", "#431")
        .replace("#405", "#430");
    let mut want = sample.clone();
    want["title"] = json!(words);
    assert_eq!(both(432).await, (status, want));
}
