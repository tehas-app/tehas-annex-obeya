//! The fixture world, as the oracle's built driver uses it.

use std::sync::Arc;
use std::time::Duration;

use http_body_util::BodyExt as _;
use hyper::Method;
use obeya::fixture::{self, FixtureIndustry, FixtureModel, World as Sample};
use obeya::memory::LocalMemory;
use obeya::store::Stores;
use obeya::web::App;
use serde_json::{Value, json};

use crate::common::{TestDir, site};

struct Fx {
    app: Arc<App>,
    _dir: TestDir,
}

impl Fx {
    fn new() -> Fx {
        let dir = TestDir::new();
        let stores = Arc::new(Stores::open(dir.path()).unwrap());
        let world = Arc::new(Sample::new());
        let mut s = site();
        s.factories = [(fixture::FACTORY.to_owned(), None)].into_iter().collect();
        let app = Arc::new(
            App::new(
                s,
                Arc::new(FixtureIndustry(Arc::clone(&world))),
                Arc::new(FixtureModel(Arc::clone(&world))),
                Arc::new(LocalMemory::new(Arc::clone(&stores))),
                stores,
                None,
            )
            .with_fixture(world, Duration::from_millis(10)),
        );
        fixture::seed(&app).unwrap();
        Fx { app, _dir: dir }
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
        30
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
    assert_eq!(board["live"]["version"], "0.8");
    assert_eq!(board["slots"].as_array().unwrap().len(), 3);
    assert_eq!(board["slots"][2]["slot"], "backlog");
    let (status, plan) = fx
        .call(Method::POST, &format!("{F}/releases/plan"), Some(json!({})))
        .await;
    assert_eq!(status, 200);
    assert!(plan["moved"].as_u64().unwrap() > 0);
    for slot in ["current", "next"] {
        let open: usize = plan["plan"]["board"][slot]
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
        assert!(open <= 10, "{slot}: {open}");
    }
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
        Some(json!({"text": "Start a new ticket", "version": c["chat"]["version"]})),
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
            json!({"text": "A search box for finding tickets", "version": got["chat"]["version"]}),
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
        Some(json!({"text": "Compare with #j1i2j3123 and #432", "version": c["chat"]["version"]})),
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
    fx.call(Method::POST, &format!("{F}/chats/{cid}/say"), Some(json!({"text": "Can the dark theme charts use softer colours?", "version": c["chat"]["version"]}))).await;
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
