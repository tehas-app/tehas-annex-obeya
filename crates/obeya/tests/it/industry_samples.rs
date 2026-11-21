//! Industry's own answers, as its tests make them (`tests/industry-samples/`,
//! copied by its `refresh.sh`), read by Obeya's real client: the HTTP
//! client against a server that answers with the samples, the answer
//! types, the tickets and their releases, the stream, the fragment and the
//! config. The fixture answers in the same shapes. A field industry renames
//! or drops fails here, not in front of a person.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::path::Path;
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response};
use hyper_util::rt::TokioIo;
use obeya::answers::{self, ReleasesAnswer};
use obeya::decide::{self, Places, Stage};
use obeya::fixture::{FixtureIndustry, World as FixtureWorld};
use obeya::industry::{self, Down, HttpIndustry, Industry};
use obeya::memory::LocalMemory;
use obeya::store::Stores;
use obeya::web::{App, Site};
use obeya::{Secret, bridge, config};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::common::{Script, TestDir};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/industry-samples");
const FACTORY: &str = "acme-web";
const KEY: &str = "k3y-of-industry-for-obeya-0123456789abcdef";
const LANDING: &str = "http://industry.example.org";

fn text(name: &str) -> String {
    std::fs::read_to_string(Path::new(DIR).join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn json_of(name: &str) -> Value {
    serde_json::from_str(&text(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A route's sample: its status and its body.
fn sample(name: &str) -> (u16, Value) {
    let v = json_of(name);
    let status = u16::try_from(v["status"].as_u64().expect("a status")).unwrap();
    (status, v["body"].clone())
}

fn body(name: &str) -> Value {
    let (status, b) = sample(name);
    assert!(status == 200 || status == 201, "{name} is {status}");
    b
}

#[test]
fn the_manifest_names_industrys_commit_and_every_sample_whole() {
    let manifest = text("MANIFEST");
    let mut lines = manifest.lines().filter(|l| !l.starts_with('#'));
    let commit = lines
        .next()
        .and_then(|l| l.strip_prefix("industry "))
        .expect("the industry commit");
    assert_eq!(commit.len(), 40, "a whole commit: {commit}");
    let mut named = BTreeSet::new();
    for l in lines {
        let (sum, name) = l.split_once("  ").expect("sum  name");
        let got = obeya::hex(&obeya::sha256(text(name).as_bytes()));
        assert_eq!(got, sum, "{name} was changed after it was copied");
        named.insert(name.to_owned());
    }
    let there: BTreeSet<String> = std::fs::read_dir(DIR)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json") || n.ends_with(".sse"))
        .collect();
    assert_eq!(there, named, "every sample is in the manifest, and no more");
}

#[test]
fn every_answer_reads_as_its_type() {
    let t: answers::Taken = answers::read(&body("take.json")).unwrap();
    assert!(!t.session.is_empty());
    let me: answers::Me = answers::read(&body("who.json")).unwrap();
    assert_eq!(me.login, "janit");
    let st: answers::Standing = answers::read(&body("who.factory.json")).unwrap();
    assert!(st.can_read && st.can_file && st.allowed);
    let s: answers::Serves = answers::read(&body("serves.json")).unwrap();
    assert_eq!(s.factories, [FACTORY]);
    let s: answers::SignedOut = answers::read(&body("signout.json")).unwrap();
    assert!(s.signed_out);
    for (name, status) in [
        ("take.refused.json", 401),
        ("who.not-on.json", 404),
        ("error.key.json", 401),
        ("error.session.json", 401),
        ("error.not-on.json", 404),
        ("error.reader.json", 403),
        ("ticket.missing.json", 404),
        ("act.refused.json", 409),
        ("apply.stale.json", 409),
        ("act.close.refused.json", 409),
    ] {
        let (got, b) = sample(name);
        assert_eq!(got, status, "{name}");
        let r: answers::Refused = answers::read(&b).unwrap_or_else(|| panic!("{name}: {b}"));
        assert!(!r.error.is_empty());
    }
    let r: ReleasesAnswer = answers::read(&body("releases.json")).unwrap();
    let ReleasesAnswer::Board(board) = r else {
        panic!("the board")
    };
    assert_eq!(
        board
            .slots
            .iter()
            .map(|s| s.slot.as_str())
            .collect::<Vec<_>>(),
        ["current", "next", "backlog"]
    );
    let stages: BTreeSet<&str> = board
        .slots
        .iter()
        .flat_map(|s| &s.units)
        .flat_map(|u| &u.tickets)
        .map(|t| t.stage.as_str())
        .collect();
    for s in &stages {
        assert!(
            ["open", "review", "underway", "finished"].contains(s),
            "a stage the page draws: {s}"
        );
    }
    let r: ReleasesAnswer = answers::read(&body("releases.unread.json")).unwrap();
    assert!(matches!(r, ReleasesAnswer::Unread(_)));
    let p: answers::Planned = answers::read(&body("plan.json")).unwrap();
    assert_eq!(p.moved, 1);
    assert_eq!(p.plan.moves[0].pin, answers::Pin::Issue(432));
    // Auto release deals into next only; current is a person's.
    assert_eq!(p.plan.moves[0].to, "next");
    assert!(
        p.plan
            .moves
            .iter()
            .all(|m| m.from != "current" && m.to != "current")
    );
    let a: answers::Applied = answers::read(&body("apply.json")).unwrap();
    assert!(a.ok);
    let m: answers::Placed = answers::read(&body("move.json")).unwrap();
    assert!(m.ok && m.said.starts_with("#431"));
    for name in [
        "ticket.json",
        "ticket.running.json",
        "ticket.ready.json",
        "act.json",
    ] {
        let v: answers::View =
            answers::read(&body(name)).unwrap_or_else(|| panic!("{name} is not a view"));
        assert!(decide::stage(&v.state.kind).is_some(), "{name}");
        for a in &v.actions {
            assert!(
                decide::PRESS_KINDS.contains(&a.kind.as_str()) || a.kind == "close",
                "{name}: a press Obeya knows: {}",
                a.kind
            );
        }
    }
    // A close (D15): the view with industry's sentence beside it, and its
    // press last among the actions with the ways it takes.
    let (said, v) = answers::closed(&body("act.close.json")).expect("a close reads");
    assert_eq!(
        said.as_deref(),
        Some("#433 is closed as not planned. Its pull request #512 stays open.")
    );
    assert!(v.get("said").is_none());
    for name in ["ticket.json", "act.close.json"] {
        let b = body(name);
        let last = b["actions"].as_array().unwrap().last().unwrap().clone();
        assert_eq!(last["kind"], "close", "{name}");
        assert_eq!(last["text"], "Close", "{name}");
        assert_eq!(last["reasons"], json!(decide::CLOSE_REASONS), "{name}");
    }
    let v: answers::View = answers::read(&body("ticket.json")).unwrap();
    let ask = v.millwright.ask.expect("an open ask");
    assert_eq!(ask.options, ["Per account", "Per address"]);
    // The person's comment would be taken as the answer (B10).
    assert!(ask.answers);
    // A person who may not read the factory: industry's words, which the
    // client knows it by.
    let (_, b) = sample("error.reader.json");
    assert_eq!(b["error"], industry::NOT_READER);
    let c: answers::Commented = answers::read(&body("comment.json")).unwrap();
    assert!(!c.url.is_empty());
    // A point added to a ticket's text, and its refusal while frozen (A13).
    let t: answers::TextAdded = answers::read(&body("text.json")).unwrap();
    assert!(t.ok && !t.url.is_empty());
    let (status, b) = sample("text.frozen.json");
    assert_eq!(status, 409);
    assert!(b["error"].as_str().is_some_and(|e| !e.is_empty()));
    // A change to a ticket's title and text, as the person.
    let ch: answers::Changed = answers::read(&body("change.json")).unwrap();
    assert!(ch.number > 0 && ch.changed);
    let (status, b) = sample("comment.ask.json");
    assert_eq!(status, 409);
    let w: answers::AskWaits = answers::read(&b).unwrap();
    assert_eq!(w.ask.question, "Per account or per address?");
    // Sub-tickets filed into an epic join it: the answer names the epic.
    let f: answers::Filed = answers::read(&body("file.json")).unwrap();
    assert_eq!(f.subs.len(), 2);
    assert_eq!(f.epic, Some(f.number));
    assert_eq!(f.release.slot.as_deref(), Some("next"));
    let f: answers::Filed = answers::read(&body("file.problem.json")).unwrap();
    assert!(f.subs.is_empty());
    assert_eq!(f.epic, None);
    let mut no_epic = body("file.problem.json");
    no_epic.as_object_mut().unwrap().remove("epic");
    assert!(answers::read::<answers::Filed>(&no_epic).is_none());
    assert_eq!(f.release.slot.as_deref(), Some("backlog"));
    assert!(body("queue.json")["order"].is_object());
}

#[test]
fn a_renamed_or_missing_field_is_unreadable_not_empty() {
    let mut t = body("tickets.json");
    t["tickets"][0].as_object_mut().unwrap().remove("release");
    assert!(decide::tickets_from(&t, &Places::default()).is_err());
    let mut t = body("tickets.json");
    t["tickets"][1]["epic"] = json!(405);
    assert!(decide::tickets_from(&t, &Places::default()).is_err());
    let mut s = body("who.factory.json");
    s.as_object_mut().unwrap().remove("can_read");
    assert!(answers::read::<answers::Standing>(&s).is_none());
}

#[test]
fn the_tickets_read_with_their_epics_and_their_releases_in_obeyas_words() {
    // Industry's words are Obeya's: current (the latest release's minor,
    // for patches), next (the one worked toward, the only one with a cap)
    // and the backlog. There is no live release.
    let r = body("releases.json");
    assert!(r.get("live").is_none());
    let slots: Vec<(&str, &Value)> = r["slots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x["slot"].as_str().unwrap(), &x["cap"]))
        .collect();
    assert_eq!(
        slots,
        [
            ("current", &Value::Null),
            ("next", &json!(10)),
            ("backlog", &Value::Null)
        ]
    );
    let places = Places::from_releases(&r);
    let (list, at) = decide::tickets_from(&body("tickets.json"), &places).unwrap();
    assert_eq!(at.as_deref(), Some("2026-11-18T12:00:00Z"));
    let by: BTreeMap<u64, decide::Ticket> = list.into_iter().map(|t| (t.n, t)).collect();
    assert_eq!(by.len(), 6, "every ticket is read");
    assert_eq!(by[&407].epic, Some(405));
    assert_eq!(by[&406].epic, Some(405));
    assert!(by[&405].is_epic);
    assert_eq!(by[&405].parts, [406, 407]);
    // Industry names the milestone's version; the board says the slot.
    assert_eq!(by[&431].release.as_deref(), Some("current"));
    for n in [405, 406, 407] {
        assert_eq!(by[&n].release.as_deref(), Some("next"), "#{n}");
    }
    // 432 has no milestone, and the board keeps it in the backlog.
    assert_eq!(by[&432].release.as_deref(), Some("backlog"));
    assert!(by[&432].urgent);
    assert!(by[&431].asked);
    // 433 is ready to merge with its preview serving: the place to try it
    // (A22). The others report none.
    assert_eq!(by[&433].stage, Some(Stage::Review));
    let link = by[&433].try_it.as_ref().expect("433 can be tried");
    assert_eq!(link.url, "https://uat-512.acme.example/");
    assert_eq!(link.host, "uat-512.acme.example");
    assert!(
        by.values()
            .filter(|t| t.n != 433)
            .all(|t| t.try_it.is_none())
    );
    assert_eq!(by[&406].stage, Some(Stage::Build));
    // 406 is built, so its epic and the epic's other part are frozen.
    assert!(by[&406].frozen && by[&405].frozen && by[&407].frozen);
    assert!(!by[&431].frozen);
    for t in by.values() {
        assert!(t.stage.is_some(), "#{} has a kind Obeya knows", t.n);
    }
    // Without the board, the versions alone place what they can.
    let (list, _) = decide::tickets_from(&body("tickets.json"), &Places::default()).unwrap();
    assert!(list.iter().all(|t| t.release.is_none()));
    let (list, at) = decide::tickets_from(&body("tickets.unread.json"), &places).unwrap();
    assert!(list.is_empty() && at.is_none());
}

#[test]
fn every_event_of_the_stream_is_one_obeya_knows() {
    let sse = text("events.sse");
    let hints: Vec<industry::Hint> = sse
        .split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .map(|b| industry::parse_event(format!("{b}\n\n").as_bytes()).expect("an event"))
        .collect();
    let kinds: Vec<&str> = hints.iter().map(|h| h.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "queue",
            "ticket",
            "queue",
            "tickets",
            "releases",
            "refill",
            "signed_out"
        ]
    );
    for h in &hints {
        assert!(answers::HINTS.contains(&h.kind.as_str()), "{}", h.kind);
        assert!(!h.data.is_null(), "{}: its data reads", h.kind);
    }
    let t: answers::TicketHint = answers::read(&hints[1].data).unwrap();
    assert_eq!(t.issue, 432);
    let r: answers::RefillHint = answers::read(&hints[5].data).unwrap();
    assert_eq!(r.tickets, [432]);
    assert!(
        r.release.starts_with("0.11 "),
        "the next release's title: {r:?}"
    );
}

#[test]
fn obeyas_fragment_is_the_one_industry_takes_whole() {
    let want = json_of("fragment.json");
    let places = Places::from_releases(&body("releases.json"));
    let (mut list, _) = decide::tickets_from(&body("tickets.json"), &places).unwrap();
    // The fragment's two notes: a question on 418, a stop on 431.
    for t in &mut list {
        t.kind = String::new();
    }
    let mut q = list[0].clone();
    q.n = 418;
    q.kind = "question".to_owned();
    q.is_epic = false;
    let mut stop = list[0].clone();
    stop.n = 431;
    stop.kind = "needs_person".to_owned();
    stop.is_epic = false;
    list.extend([q, stop]);
    // 2026-11-18T12:00:00Z.
    let got = bridge::fragment(
        FACTORY,
        "http://obeya.tehas",
        1_795_003_200_000,
        Some(&list),
    );
    assert_eq!(got, want);
}

#[test]
fn the_config_industry_writes_is_one_obeya_starts_with() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    std::fs::write(&path, text("config.json")).unwrap();
    let c = config::load(&path).unwrap_or_else(|p| panic!("{p:?}"));
    assert_eq!(c.obeya.url, "http://obeya.tehas");
    assert!(c.factories.contains_key(FACTORY));
}

/// The unit's command line, the key's file and variable and the gateway
/// key's file are the ones the program reads: started as industry starts
/// it, with the key left out, it stops on the key alone.
#[test]
fn the_program_reads_what_obeya_create_installs() {
    let install = json_of("install.json");
    assert_eq!(install["key_variable"], obeya::OBEYA_KEY);
    let gateway = install["gateway_key_file"].as_str().unwrap();
    assert_eq!(
        Path::new(gateway).file_name().and_then(|n| n.to_str()),
        Some(obeya::GATEWAY_KEY_FILE)
    );
    assert_eq!(
        Path::new(gateway).parent(),
        Some(Path::new(install["secrets"].as_str().unwrap()))
    );
    assert_eq!(install["program"], "tehas-obeya");
    assert_eq!(install["release"]["program_in_tarball"], "tehas-obeya");
    let exec = install["exec_start"].as_str().unwrap();
    let mut words = exec.split(' ');
    assert_eq!(words.next(), Some("/usr/local/bin/tehas-obeya"));
    // The same command, with the paths made this test's.
    let dir = TestDir::new();
    let secrets = dir.path().join("secrets");
    std::fs::create_dir_all(&secrets).unwrap();
    let key = secrets.join(obeya::GATEWAY_KEY_FILE);
    std::fs::write(&key, "gwkey-millwright-0123456789abcdefghijklmn\n").unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
    let cfg = dir.path().join("config.json");
    std::fs::write(&cfg, text("config.json")).unwrap();
    let state = dir.path().join("state");
    let ours = |w: &str| -> String {
        if w == install["config"] {
            cfg.display().to_string()
        } else if w == install["secrets"] {
            secrets.display().to_string()
        } else if w.starts_with('/') {
            state.display().to_string()
        } else {
            w.to_owned()
        }
    };
    let args: Vec<String> = words.map(ours).collect();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_tehas-obeya"))
        .args(&args)
        .env_remove(obeya::OBEYA_KEY)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(78), "{err}");
    let problems: Vec<&str> = err.lines().collect();
    assert_eq!(problems.len(), 1, "the key alone is missing: {err}");
    assert!(problems[0].contains(obeya::OBEYA_KEY), "{err}");
}

// ------------------------------------------------- over HTTP, end to end

/// What the stand-in industry saw of each call: its method, path, `Host`,
/// and whether it carried the key and a session.
type Heard = Arc<Mutex<Vec<(String, String, String, bool, bool)>>>;

/// The sample that answers `method path`, as industry's routes would.
fn route(method: &Method, path: &str) -> Option<&'static str> {
    let f = format!("/obeya/f/{FACTORY}/");
    let rest = path.strip_prefix(&f);
    Some(match (method.as_str(), path, rest) {
        ("POST", "/obeya/take", _) => "take.json",
        ("GET", "/obeya/who", _) => "who.json",
        ("GET", p, _) if p == format!("/obeya/who?factory={FACTORY}") => "who.factory.json",
        ("GET", "/obeya/who?factory=acme-api", _) => "who.not-on.json",
        ("GET", "/obeya/serves", _) => "serves.json",
        ("POST", "/obeya/signout", _) => "signout.json",
        ("GET", "/obeya/f/acme-api/tickets", _) => "error.not-on.json",
        ("GET", _, Some("tickets")) => "tickets.json",
        ("GET", _, Some("releases")) => "releases.json",
        ("GET", _, Some("queue")) => "queue.json",
        ("GET", _, Some("ticket/431")) => "ticket.json",
        ("GET", _, Some("ticket/406")) => "ticket.running.json",
        ("GET", _, Some("ticket/433")) => "ticket.ready.json",
        ("GET", _, Some("ticket/999")) => "ticket.missing.json",
        ("GET", _, Some("gone")) => "error.session.json",
        ("GET", _, Some("keyless")) => "error.key.json",
        ("GET", _, Some("hidden")) => "error.reader.json",
        ("POST", _, Some("releases/plan")) => "plan.json",
        ("POST", _, Some("releases/apply")) => "apply.json",
        ("POST", _, Some("releases/move")) => "move.json",
        ("POST", _, Some("ticket/432/act")) => "act.json",
        ("POST", _, Some("ticket/406/act")) => "act.refused.json",
        ("POST", _, Some("ticket/433/act")) => "act.close.json",
        ("POST", _, Some("ticket/407/act")) => "act.close.refused.json",
        ("POST", _, Some("ticket/431/comment")) => "comment.ask.json",
        ("POST", _, Some("ticket/432/comment")) => "comment.json",
        ("POST", _, Some("ticket/432/text")) => "text.json",
        ("POST", _, Some("ticket/433/text")) => "text.frozen.json",
        ("POST", _, Some("file")) => "file.json",
        ("GET", _, Some("events")) => "events.sse",
        _ => return None,
    })
}

async fn answer(req: Request<Incoming>, heard: Heard) -> Result<Response<Full<Bytes>>, Infallible> {
    let method = req.method().clone();
    let path = req
        .uri()
        .path_and_query()
        .map_or(String::new(), |p| p.as_str().to_owned());
    let host = req
        .headers()
        .get("host")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let keyed = req
        .headers()
        .get(industry::KEY_HEADER)
        .and_then(|k| k.to_str().ok())
        == Some(KEY);
    let session = req.headers().contains_key(industry::SESSION_HEADER);
    heard
        .lock()
        .unwrap()
        .push((method.to_string(), path.clone(), host, keyed, session));
    let r = match route(&method, &path) {
        Some(name) if name.ends_with(".sse") => Response::builder()
            .header("content-type", "text/event-stream")
            .body(Full::new(Bytes::from(text(name)))),
        Some(name) => {
            let (status, b) = sample(name);
            Response::builder()
                .status(status)
                .header("content-type", "application/json")
                .body(Full::new(Bytes::from(b.to_string())))
        }
        None => Response::builder().status(404).body(Full::new(Bytes::from(
            r#"{"error":"There is nothing here by that name."}"#,
        ))),
    };
    Ok(r.unwrap())
}

/// The stand-in industry: a server answering with the samples. Its address.
async fn stand_in(heard: Heard) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let heard = Arc::clone(&heard);
            tokio::spawn(async move {
                let svc = service_fn(move |req| answer(req, Arc::clone(&heard)));
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), svc)
                    .await;
            });
        }
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn obeyas_client_reads_industrys_answers_over_http() {
    let heard: Heard = Arc::default();
    let base = stand_in(Arc::clone(&heard)).await;
    let i = HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap();
    let t = industry::take(&i, "code", "verifier").await.unwrap();
    let t: answers::Taken = answers::read(&t.body).unwrap();
    let s = t.session.as_str();
    let who = industry::who(&i, s, Some(FACTORY)).await.unwrap();
    assert!(
        answers::read::<answers::Standing>(&who.body)
            .unwrap()
            .can_read
    );
    let off = industry::who(&i, s, Some("acme-api")).await.unwrap();
    assert_eq!(off.status, 404);
    // A session industry no longer knows is a sign-in, whatever the route.
    assert_eq!(
        industry::get(&i, s, FACTORY, "gone").await,
        Err(Down::SignIn)
    );
    // A factory the person may not read is that, not a sign-in.
    assert_eq!(
        industry::get(&i, s, FACTORY, "hidden").await,
        Err(Down::NotReader)
    );
    let mut rx = i.events(s, FACTORY).await.unwrap();
    let mut kinds = Vec::new();
    while let Some(h) = rx.recv().await {
        kinds.push(h.kind);
    }
    assert_eq!(
        kinds,
        [
            "queue",
            "ticket",
            "queue",
            "tickets",
            "releases",
            "refill",
            "signed_out"
        ]
    );
    for (method, path, host, keyed, _) in heard.lock().unwrap().iter() {
        assert_eq!(host, "industry.example.org", "{method} {path}");
        assert!(keyed, "{method} {path} carries the key");
    }
    let sessioned: Vec<bool> = heard.lock().unwrap().iter().map(|h| h.4).collect();
    assert!(!sessioned[0], "take carries no session");
    assert!(sessioned[1..].iter().all(|s| *s));
}

fn site() -> Site {
    Site {
        url: "http://obeya.example.org".to_owned(),
        landing: LANDING.to_owned(),
        version: "0.36.1".to_owned(),
        attachments: false,
        experimental: false,
        limits: obeya::config::Limits::default(),
        factories: [(FACTORY.to_owned(), None), ("acme-api".to_owned(), None)]
            .into_iter()
            .collect(),
    }
}

async fn call(
    app: &Arc<App>,
    method: Method,
    path: &str,
    body: Option<Value>,
    cookie: Option<&str>,
) -> (u16, Value, hyper::HeaderMap) {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "obeya.example.org")
        .header("origin", "http://obeya.example.org");
    if let Some(c) = cookie {
        req = req.header("cookie", c);
    }
    let b = body.map(|b| b.to_string()).unwrap_or_default();
    let r = Arc::clone(app)
        .handle(req.body(Full::new(Bytes::from(b))).unwrap())
        .await;
    let status = r.status().as_u16();
    let headers = r.headers().clone();
    let bytes = r.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        headers,
    )
}

/// Obeya as a person meets it, with industry answering in its own words
/// over HTTP: signed in, the factory read, a press and its refusal, the
/// comment the millwright waits on, a filing, and a factory it is not on.
#[tokio::test]
async fn obeya_works_on_industrys_answers_end_to_end() {
    let heard: Heard = Arc::default();
    let base = stand_in(Arc::clone(&heard)).await;
    let dir = TestDir::new();
    let stores = Arc::new(Stores::open(&dir.path().join("state")).unwrap());
    let app = Arc::new(App::new(
        site(),
        Arc::new(HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap()),
        Arc::new(Script::default()),
        Arc::new(LocalMemory::new(Arc::clone(&stores))),
        stores,
        Some(Secret::new(KEY)),
    ));
    let (status, b, h) = call(
        &app,
        Method::POST,
        "/api/session",
        Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
        None,
    )
    .await;
    assert_eq!(status, 200, "{b}");
    assert_eq!(b["login"], "janit");
    let cookie = h["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let c = Some(cookie.as_str());
    let api = format!("/api/f/{FACTORY}");

    let (status, b, _) = call(&app, Method::GET, &format!("{api}/tickets"), None, c).await;
    assert_eq!(status, 200, "{b}");
    let rel: BTreeMap<u64, Value> = b["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["n"].as_u64().unwrap(), t["release"].clone()))
        .collect();
    assert_eq!(rel[&431], "current");
    assert_eq!(rel[&407], "next");
    assert_eq!(rel[&432], "backlog");

    let (status, b, _) = call(&app, Method::GET, &format!("{api}/releases"), None, c).await;
    assert_eq!(status, 200);
    assert_eq!(b["slots"][0]["slot"], "current");
    let (status, b, _) = call(
        &app,
        Method::POST,
        &format!("{api}/releases/plan"),
        Some(json!({})),
        c,
    )
    .await;
    assert_eq!(status, 200, "{b}");
    assert_eq!(b["moved"], 1);
    let (status, b, _) = call(&app, Method::GET, &format!("{api}/t/431/view"), None, c).await;
    assert_eq!(status, 200, "{b}");
    assert_eq!(b["stage"], "stop");
    assert_eq!(
        b["millwright"]["ask"]["question"],
        "Per account or per address?"
    );
    assert!(b["tryIt"].is_null() && b.get("preview").is_none());
    // Ready to merge with its preview serving: the view says where to try
    // it, in place of industry's preview (A22).
    let (status, b, _) = call(&app, Method::GET, &format!("{api}/t/433/view"), None, c).await;
    assert_eq!(status, 200, "{b}");
    assert_eq!(b["stage"], "review");
    assert_eq!(
        b["tryIt"],
        json!({"url": "https://uat-512.acme.example/", "host": "uat-512.acme.example"})
    );

    let (status, b, _) = call(
        &app,
        Method::POST,
        &format!("{api}/t/432/act"),
        Some(json!({"kind": "start"})),
        c,
    )
    .await;
    assert_eq!(status, 200, "{b}");
    let (status, b, _) = call(
        &app,
        Method::POST,
        &format!("{api}/t/406/act"),
        Some(json!({"kind": "start"})),
        c,
    )
    .await;
    assert_eq!(status, 409, "{b}");
    assert!(
        b["error"].as_str().unwrap().starts_with("#406 is frozen")
            || b["error"].as_str().unwrap().contains("A cycle runs on it"),
        "{b}"
    );

    // A close, and its refusal, in industry's words and then Obeya's.
    let (status, b, _) = call(
        &app,
        Method::POST,
        &format!("{api}/t/433/act"),
        Some(json!({"kind": "close", "reason": "not_planned"})),
        c,
    )
    .await;
    assert_eq!(status, 200, "{b}");
    assert_eq!(
        b["said"],
        "#433 is closed as not planned. Its change #512 stays open."
    );
    assert_eq!(b["view"]["issue"], 433);
    assert!(b["view"].get("said").is_none());
    let (status, b, _) = call(
        &app,
        Method::POST,
        &format!("{api}/t/407/act"),
        Some(json!({"kind": "close", "reason": "completed"})),
        c,
    )
    .await;
    assert_eq!(
        (status, b["error"].as_str()),
        (
            409,
            Some("#406 is being worked on. It can be closed once that ends.")
        ),
        "{b}"
    );

    let (status, b, _) = call(
        &app,
        Method::POST,
        &format!("{api}/t/431/comment"),
        Some(json!({"text": "Per account."})),
        c,
    )
    .await;
    assert_eq!(status, 409, "{b}");
    assert_eq!(b["ask"]["options"], json!(["Per account", "Per address"]));
    let (status, b, _) = call(
        &app,
        Method::POST,
        &format!("{api}/t/432/comment"),
        Some(json!({"text": "It fails."})),
        c,
    )
    .await;
    assert_eq!(status, 200, "{b}");

    // A factory Obeya is on for, but industry is not.
    let (status, _, _) = call(&app, Method::GET, "/api/f/acme-api/state", None, c).await;
    assert_eq!(status, 404);

    // Nothing Obeya says names the tracker.
    for (_, path, ..) in heard.lock().unwrap().iter() {
        assert!(!path.contains("github"), "{path}");
    }
}

/// "Add to the ticket" over HTTP, on industry's own answers: the point is
/// sent as the person, and industry's refusal while frozen is said in
/// Obeya's plain words.
#[tokio::test]
async fn a_point_for_the_text_reaches_industry_end_to_end() {
    let heard: Heard = Arc::default();
    let base = stand_in(Arc::clone(&heard)).await;
    let dir = TestDir::new();
    let stores = Arc::new(Stores::open(&dir.path().join("state")).unwrap());
    let model = Arc::new(Script::default());
    for n in [432, 433] {
        let offer = crate::common::calls(
            "That is not in the ticket's text yet.",
            &[(
                "propose_text",
                json!({"number": n, "point": "Keep the last words."}),
            )],
        );
        model.push(offer);
        model.says("That is not in the ticket's text yet.");
    }
    let app = Arc::new(App::new(
        site(),
        Arc::new(HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap()),
        model,
        Arc::new(LocalMemory::new(Arc::clone(&stores))),
        stores,
        Some(Secret::new(KEY)),
    ));
    let (status, b, h) = call(
        &app,
        Method::POST,
        "/api/session",
        Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
        None,
    )
    .await;
    assert_eq!(status, 200, "{b}");
    let cookie = h["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let c = Some(cookie.as_str());
    let api = format!("/api/f/{FACTORY}");
    let mut answers = Vec::new();
    for n in [432, 433] {
        let (status, b, _) = call(&app, Method::GET, &format!("{api}/t/{n}"), None, c).await;
        assert_eq!(status, 200, "{b}");
        let cid = b["chat"]["cid"].as_str().unwrap().to_owned();
        app.settled().await;
        let (_, got, _) = call(&app, Method::GET, &format!("{api}/chats/{cid}"), None, c).await;
        let line = &got["lines"][0];
        assert_eq!(line["adds"]["point"], "Keep the last words.", "{got}");
        let (status, b, _) = call(
            &app,
            Method::POST,
            &format!("{api}/chats/{cid}/choose"),
            Some(json!({"seq": line["seq"], "choice": "c1", "version": got["chat"]["version"]})),
            c,
        )
        .await;
        answers.push((status, b));
    }
    assert_eq!(answers[0].0, 202, "{}", answers[0].1);
    assert_eq!(answers[1].0, 409, "{}", answers[1].1);
    assert!(
        answers[1].1["error"]
            .as_str()
            .is_some_and(|e| e.contains("keep their text")),
        "{}",
        answers[1].1
    );
    let sent: Vec<_> = heard
        .lock()
        .unwrap()
        .iter()
        .filter(|(m, p, ..)| m == "POST" && p.ends_with("/text"))
        .map(|(_, p, _, keyed, session)| (p.clone(), *keyed, *session))
        .collect();
    assert_eq!(
        sent,
        [
            (format!("/obeya/f/{FACTORY}/ticket/432/text"), true, true),
            (format!("/obeya/f/{FACTORY}/ticket/433/text"), true, true),
        ]
    );
}

// ------------------------------------------------ the fixture's shapes

/// Every field `want` has, `got` has, of the same kind, all the way down:
/// an array's items are checked against the sample's first. Null in either
/// stands for any value.
fn same_shape(got: &Value, want: &Value, at: &str, out: &mut Vec<String>) {
    match (got, want) {
        (_, Value::Null) | (Value::Null, _) => {}
        // A unit's pin is an issue or an epic, either one.
        (Value::Object(g), Value::Object(w)) if at.ends_with(".pin") => {
            let pin = |m: &serde_json::Map<String, Value>| {
                m.len() == 1
                    && (m.get("issue").is_some_and(Value::is_u64)
                        || m.get("epic").is_some_and(Value::is_u64))
            };
            if !(pin(g) && pin(w)) {
                out.push(format!("{at} is {got}, not a pin"));
            }
        }
        (Value::Object(g), Value::Object(w)) => {
            for (k, wv) in w {
                // Industry's own rendering of a logbook entry: Obeya renders
                // the text itself (A21) and never reads it.
                if k == "html" {
                    continue;
                }
                match g.get(k) {
                    Some(gv) => same_shape(gv, wv, &format!("{at}.{k}"), out),
                    None => out.push(format!("{at}.{k} is missing")),
                }
            }
        }
        (Value::Array(g), Value::Array(w)) => {
            if let (Some(gv), Some(wv)) = (g.first(), w.first()) {
                same_shape(gv, wv, &format!("{at}[0]"), out);
            }
        }
        (Value::Bool(_), Value::Bool(_))
        | (Value::Number(_), Value::Number(_))
        | (Value::String(_), Value::String(_)) => {}
        _ => out.push(format!("{at} is {got}, where industry's is {want}")),
    }
}

#[tokio::test]
async fn the_fixture_answers_in_industrys_shapes() {
    let world = Arc::new(FixtureWorld::new());
    let i = FixtureIndustry(Arc::clone(&world));
    let f = format!("/obeya/f/{}", obeya::fixture::FACTORY);
    let calls: [(Method, String, Option<Value>, &str); 18] = [
        (
            Method::POST,
            "/obeya/take".into(),
            Some(json!({"code": "c", "verifier": "v"})),
            "take.json",
        ),
        (Method::GET, "/obeya/who".into(), None, "who.json"),
        (
            Method::GET,
            format!("/obeya/who?factory={}", obeya::fixture::FACTORY),
            None,
            "who.factory.json",
        ),
        (Method::GET, "/obeya/serves".into(), None, "serves.json"),
        (Method::GET, format!("{f}/tickets"), None, "tickets.json"),
        (Method::GET, format!("{f}/releases"), None, "releases.json"),
        (Method::GET, format!("{f}/ticket/431"), None, "ticket.json"),
        (
            Method::GET,
            format!("{f}/ticket/99999"),
            None,
            "ticket.missing.json",
        ),
        (
            Method::POST,
            format!("{f}/releases/plan"),
            Some(json!({})),
            "plan.json",
        ),
        (
            Method::POST,
            format!("{f}/releases/apply"),
            Some(json!({"basis": "0000"})),
            "apply.stale.json",
        ),
        (
            Method::POST,
            format!("{f}/ticket/435/comment"),
            Some(json!({"text": "Merge it."})),
            "comment.ask.json",
        ),
        (
            Method::POST,
            format!("{f}/ticket/432/comment"),
            Some(json!({"text": "Fine."})),
            "comment.json",
        ),
        (
            Method::POST,
            format!("{f}/ticket/444/text"),
            Some(json!({"append": "An empty list says what to do next."})),
            "text.json",
        ),
        (
            Method::POST,
            format!("{f}/ticket/428/text"),
            Some(json!({"append": "The scope step says what is left out."})),
            "text.frozen.json",
        ),
        (
            Method::POST,
            format!("{f}/ticket/443/change"),
            Some(
                json!({"title": "Ticket page shows who asked", "body": "## What\n\nTicket page shows who asked, and when."}),
            ),
            "change.json",
        ),
        (
            Method::POST,
            format!("{f}/ticket/424/act"),
            Some(json!({"kind": "close", "reason": "not_planned"})),
            "act.close.json",
        ),
        (
            Method::POST,
            format!("{f}/ticket/440/act"),
            Some(json!({"kind": "close", "reason": "completed"})),
            "act.close.refused.json",
        ),
        (
            Method::POST,
            "/obeya/signout".into(),
            Some(json!({})),
            "signout.json",
        ),
    ];
    let mut wrong = Vec::new();
    for (method, path, b, name) in calls {
        let a = i.call(method, &path, Some("fixture"), b).await.unwrap();
        let (status, want) = sample(name);
        if a.status != status {
            wrong.push(format!(
                "{path}: {} where industry answers {status}",
                a.status
            ));
        }
        same_shape(&a.body, &want, name, &mut wrong);
    }
    // The fixture's tickets read as industry's do, every one.
    let places = Places::from_releases(
        &i.call(Method::GET, &format!("{f}/releases"), Some("fixture"), None)
            .await
            .unwrap()
            .body,
    );
    let t = i
        .call(Method::GET, &format!("{f}/tickets"), Some("fixture"), None)
        .await
        .unwrap();
    let (list, _) = decide::tickets_from(&t.body, &places).unwrap();
    assert_eq!(list.len(), t.body["tickets"].as_array().unwrap().len());
    assert!(
        list.iter()
            .filter(|t| !t.is_epic)
            .all(|t| t.release.is_some()),
        "every ticket has its release"
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
