//! The gateway's wire as Obeya writes and reads it, held on samples
//! recorded from Obeya's own code at the commit its `MANIFEST` names
//! (`tests/gateway-samples/`). A turn runs through `App::handle` on the
//! fake industry, with the real gateway client pointed at a stand-in
//! server that keeps each request's body and answers from a script. Each
//! body equals its sample byte for byte, but for a chat's random id and
//! the helper's name that follows from it, written as the chat's place in
//! the test: what is compared is what is sent. The tools, the route, the
//! key and the busy statuses are held here too, and the edges of reading
//! an answer, written from the wire table in `docs/architecture.md`.
//!
//! The gateway's answers are industry's, and they are not recorded yet.
//! Until they are, the answers here are written by hand.
//!
//! The samples are v0.6.3's bytes, the oracle the later steps are held
//! to, so they are recorded on that commit only, never on a branch that
//! is being checked against them. `tests/gateway-samples/record.sh` does
//! it: it unpacks the commit the `MANIFEST` names into a directory of its
//! own, puts this file in with the few changes that commit needs (the
//! chat's kind as a word, the fake industry's start written out), runs
//! the tests with `OBEYA_RECORD_GATEWAY_SAMPLES` set to that directory,
//! and compares what they wrote with the `MANIFEST`. While recording,
//! [`holds`] writes there and nowhere else.

use std::collections::{BTreeSet, VecDeque};
use std::convert::Infallible;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response};
use hyper_util::rt::TokioIo;
use obeya::gateway::{self, Answer, Call, Failure, Gateway, Model};
use obeya::memory::LocalMemory;
use obeya::model::{Args, Fields, Message, Param, Shown, ToolCall, ToolSpec};
use obeya::store::{ChatKind, Stores};
use obeya::web::App;
use obeya::{Secret, decide, tools};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::common::{
    FakeIndustry, KEY, NOW, TestDir, URL, signed_in_industry, site, tickets, view,
};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gateway-samples");
const RECORD: &str = "OBEYA_RECORD_GATEWAY_SAMPLES";
const F: &str = "/api/f/acme";
const POOL: &str = "main";
const MODEL: &str = "a-model-for-the-samples";
const GATEWAY_KEY: &str = "gateway-key-of-the-millwright-0123456789abcdef";
const TEXT: &str = "## What\n\nFaster first load.\n\n## Done when\n\nIt is fast.";
const CHANGED: &str = "## What\n\nFaster first load.\n\n## Done when\n\nIt loads in one second.";

fn text(name: &str) -> String {
    std::fs::read_to_string(Path::new(DIR).join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Where a recording goes: the directory `OBEYA_RECORD_GATEWAY_SAMPLES`
/// names. Never the samples' own, so a run cannot make its own bytes the
/// oracle.
fn recording() -> Option<std::path::PathBuf> {
    let out = std::path::PathBuf::from(std::env::var_os(RECORD)?);
    std::fs::create_dir_all(&out).unwrap();
    let ours = Path::new(DIR).canonicalize().ok();
    assert!(
        out.canonicalize().ok() != ours,
        "{RECORD} names the samples' own directory; record into another one with record.sh"
    );
    Some(out)
}

/// `got`, one request a line, equals the sample `name`; or, while
/// recording, is written to the recording's directory.
fn holds(name: &str, got: &[String]) {
    let mut whole = got.join("\n");
    whole.push('\n');
    if let Some(out) = recording() {
        std::fs::write(out.join(name), whole).unwrap();
        return;
    }
    let want = text(name);
    let want: Vec<&str> = want.lines().collect();
    assert_eq!(got.len(), want.len(), "{name}: how many requests");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(
            g == w,
            "{name}: request {} differs from its sample\n got: {g}\nwant: {w}",
            i + 1
        );
    }
}

#[test]
fn the_manifest_names_the_commit_and_every_sample_whole() {
    let manifest = text("MANIFEST");
    let mut lines = manifest.lines().filter(|l| !l.starts_with('#'));
    let commit = lines
        .next()
        .and_then(|l| l.strip_prefix("obeya "))
        .expect("the commit the samples came from");
    assert_eq!(commit.len(), 40, "a whole commit: {commit}");
    let mut named = BTreeSet::new();
    for l in lines {
        let (sum, name) = l.split_once("  ").expect("sum  name");
        let got = obeya::hex(&obeya::sha256(text(name).as_bytes()));
        assert_eq!(got, sum, "{name} was changed after it was recorded");
        named.insert(name.to_owned());
    }
    let there: BTreeSet<String> = std::fs::read_dir(DIR)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".jsonl"))
        .collect();
    assert_eq!(there, named, "every sample is in the manifest, and no more");
}

// ------------------------------------------------- the stand-in gateway

/// One request the stand-in heard.
#[derive(Clone, Debug)]
struct Heard {
    method: String,
    path: String,
    auth: Option<String>,
    kind: Option<String>,
    body: Vec<u8>,
}

/// The stand-in's script: a status and a body per request, in order. A
/// request past the end is answered 500.
type Script = Arc<Mutex<VecDeque<(u16, String)>>>;

#[derive(Clone, Default)]
struct Ear {
    heard: Arc<Mutex<Vec<Heard>>>,
    script: Script,
}

impl Ear {
    fn answer(&self, reply: (u16, String)) {
        self.script.lock().unwrap().push_back(reply);
    }

    fn heard(&self) -> Vec<Heard> {
        self.heard.lock().unwrap().clone()
    }

    fn left(&self) -> usize {
        self.script.lock().unwrap().len()
    }
}

async fn hear(req: Request<Incoming>, ear: Ear) -> Result<Response<Full<Bytes>>, Infallible> {
    let header = |name: &str| {
        req.headers()
            .get(name)
            .and_then(|h| h.to_str().ok())
            .map(str::to_owned)
    };
    let (auth, kind) = (header("authorization"), header("content-type"));
    let method = req.method().to_string();
    let path = req.uri().path().to_owned();
    let body = req
        .into_body()
        .collect()
        .await
        .map(|b| b.to_bytes().to_vec())
        .unwrap_or_default();
    ear.heard.lock().unwrap().push(Heard {
        method,
        path,
        auth,
        kind,
        body,
    });
    let (status, body) = ear
        .script
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or((500, "{}".to_owned()));
    Ok(Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(body)))
        .unwrap())
}

/// The stand-in gateway; its address.
async fn stand_in(ear: Ear) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let ear = ear.clone();
            tokio::spawn(async move {
                let svc = service_fn(move |req| hear(req, ear.clone()));
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), svc)
                    .await;
            });
        }
    });
    format!("http://{addr}")
}

/// An answer of words alone, as the gateway sends it.
fn says(text: &str) -> (u16, String) {
    says_costing(text, 10)
}

fn says_costing(text: &str, tokens: u64) -> (u16, String) {
    let body = json!({
        "choices": [{"message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
        "usage": {"total_tokens": tokens},
    });
    (200, body.to_string())
}

/// An answer that calls `calls`, each `{id, type, function}` as the wire
/// has it, with `text` or no words.
fn calling(text: Option<&str>, calls: Value) -> (u16, String) {
    let body = json!({
        "choices": [{"message": {"role": "assistant", "content": text, "tool_calls": calls},
                     "finish_reason": "tool_calls"}],
        "usage": {"total_tokens": 10},
    });
    (200, body.to_string())
}

/// One call on the wire, its arguments as JSON text.
fn call(id: &str, name: &str, args: &Value) -> Value {
    json!({"id": id, "type": "function", "function": {"name": name, "arguments": args.to_string()}})
}

// --------------------------------------------- an Obeya on the stand-in

/// An Obeya on the fake industry and the real gateway client, pointed at
/// the stand-in.
struct Room {
    app: Arc<App>,
    industry: Arc<FakeIndustry>,
    ear: Ear,
    clock: Arc<AtomicI64>,
    cookie: Mutex<String>,
    /// The chats made, in order, so their random ids and the helpers'
    /// names that follow from them read the same in every run.
    chats: Mutex<Vec<String>>,
    _dir: TestDir,
}

impl Room {
    /// Alice signed in, and the factory's tickets read.
    async fn new() -> Room {
        let ear = Ear::default();
        let base = stand_in(ear.clone()).await;
        let model = Gateway::new(&base, POOL, Secret::new(GATEWAY_KEY), MODEL).unwrap();
        let dir = TestDir::new();
        let stores = Arc::new(Stores::open(&dir.path().join("state")).unwrap());
        let industry = signed_in_industry();
        let clock = Arc::new(AtomicI64::new(NOW));
        let c = Arc::clone(&clock);
        let memory = Arc::new(LocalMemory::new(Arc::clone(&stores)));
        let app = App::new(
            site(),
            industry.clone(),
            Arc::new(model),
            memory,
            stores,
            Some(Secret::new(KEY)),
        )
        .with_clock(move || c.load(Ordering::SeqCst));
        let room = Room {
            app: Arc::new(app),
            industry,
            ear,
            clock,
            cookie: Mutex::new(String::new()),
            chats: Mutex::new(Vec::new()),
            _dir: dir,
        };
        room.sign_in().await;
        let r = room.call(Method::GET, &format!("{F}/tickets"), None).await;
        assert_eq!(r.0, 200, "{}", r.1);
        room
    }

    async fn sign_in(&self) {
        // The samples were recorded as "alice", as she signs in here.
        self.industry
            .set(Method::GET, "/obeya/who", 200, json!({"login": "alice"}));
        let r = self
            .call(
                Method::POST,
                "/api/session",
                Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
            )
            .await;
        assert_eq!(r.0, 200, "{}", r.1);
        let cookie = r.2.unwrap();
        *self.cookie.lock().unwrap() = cookie.split(';').next().unwrap().to_owned();
    }

    /// The status, the body and any cookie set.
    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> (u16, Value, Option<String>) {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "obeya.example.org")
            .header("origin", URL);
        let cookie = self.cookie.lock().unwrap().clone();
        if !cookie.is_empty() {
            req = req.header("cookie", cookie);
        }
        let b = body.map(|b| b.to_string()).unwrap_or_default();
        let r = Arc::clone(&self.app)
            .handle(req.body(Full::new(Bytes::from(b))).unwrap())
            .await;
        let status = r.status().as_u16();
        let cookie = r
            .headers()
            .get("set-cookie")
            .and_then(|c| c.to_str().ok())
            .map(str::to_owned);
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, body, cookie)
    }

    /// Industry answers ticket `n` with `view`.
    fn shows(&self, n: u64, view: Value) {
        self.industry
            .set(Method::GET, &format!("/obeya/f/acme/ticket/{n}"), 200, view);
    }

    fn made(&self, cid: &str) {
        let mut chats = self.chats.lock().unwrap();
        if !chats.iter().any(|c| c == cid) {
            chats.push(cid.to_owned());
        }
    }

    /// Opens the chat about ticket `n`; its intro runs to its end.
    async fn open(&self, n: u64) -> String {
        let r = self.call(Method::GET, &format!("{F}/t/{n}"), None).await;
        assert_eq!(r.0, 200, "{}", r.1);
        let cid = r.1["chat"]["cid"].as_str().unwrap().to_owned();
        self.made(&cid);
        self.app.settled().await;
        cid
    }

    /// A new chat of the wizard's, where the person says `text`.
    async fn wizard(&self, text: &str) -> String {
        let r = self
            .call(Method::POST, &format!("{F}/chats"), Some(json!({})))
            .await;
        assert_eq!(r.0, 201, "{}", r.1);
        let cid = r.1["chat"]["cid"].as_str().unwrap().to_owned();
        self.made(&cid);
        self.say(&cid, text).await;
        cid
    }

    /// The person says `text` in chat `cid`; the turn runs to its end.
    async fn say(&self, cid: &str, text: &str) {
        let got = self
            .call(Method::GET, &format!("{F}/chats/{cid}"), None)
            .await;
        let version = got.1["chat"]["version"].clone();
        let r = self
            .call(
                Method::POST,
                &format!("{F}/chats/{cid}/say"),
                Some(json!({"text": text, "version": version})),
            )
            .await;
        assert_eq!(r.0, 202, "{}", r.1);
        self.app.settled().await;
    }

    /// Every request's body so far, as text, each chat's id and its
    /// helper's name written as the chat's place in [`Room::chats`].
    fn bodies(&self) -> Vec<String> {
        assert_eq!(self.ear.left(), 0, "every scripted answer was asked for");
        let person = self.app.stores.person("alice").unwrap();
        let mut names: Vec<(String, String)> = Vec::new();
        for (i, cid) in self.chats.lock().unwrap().iter().enumerate() {
            let chat = person.chat("acme", cid).unwrap().unwrap();
            names.push((cid.clone(), format!("<chat {}>", i + 1)));
            names.push((chat.helper, format!("<helper {}>", i + 1)));
        }
        self.ear
            .heard()
            .into_iter()
            .map(|h| {
                let mut body = String::from_utf8(h.body).unwrap();
                for (from, to) in &names {
                    body = body.replace(from.as_str(), to);
                }
                body
            })
            .collect()
    }
}

/// Industry's view of #457, which the person may change.
fn view_457(actions: Value) -> Value {
    let mut v = view(457, "queued", "Assigned to be worked on", actions);
    v["title"] = json!("Faster first load of the console");
    v["text"] = json!(TEXT);
    v["walk"]["may_change"] = json!(true);
    v
}

// ------------------------------------------- the turn asks as it asked

#[tokio::test]
async fn a_wizards_turn_asks_as_before() {
    // The wizard's rules, the person's other chats, a first line and the
    // wizard's whole tool set; then a draft, shown in the next turn.
    let room = Room::new().await;
    room.ear.answer(says("#457 waits in the backlog."));
    room.open(457).await;
    room.ear.answer(calling(
        Some("Here is a draft."),
        json!([call("d1", "draft_ticket", &json!({"kind": "idea", "title": "Export the release notes",
                                                  "body": "## What\n\nRelease notes as a file.\n\n## Done when\n\nThey download."}))]),
    ));
    room.ear
        .answer(says("Here is a draft. File it when it reads right."));
    let cid = room.wizard("A way to export the release notes").await;
    room.ear.answer(says("Noted."));
    room.say(&cid, "Make it a weekly digest").await;
    holds("wizard.jsonl", &room.bodies());
}

#[tokio::test]
async fn a_tickets_turn_asks_as_before() {
    // A ticket's row and the brief; a helper's lines with a change and
    // with choices; a note; and a failed line, which is left out.
    let room = Room::new().await;
    room.shows(457, view_457(json!([])));
    room.ear.answer(calling(
        None,
        json!([call(
            "e1",
            "propose_change",
            &json!({"number": 457, "body": CHANGED})
        )]),
    ));
    room.ear.answer(says(
        "Press Change the ticket to have it load in one second.",
    ));
    let cid = room.open(457).await;
    room.ear.answer(calling(
        None,
        json!([call(
            "o1",
            "offer_choices",
            &json!({"choices": ["Keep it", "Drop it"]})
        )]),
    ));
    room.ear.answer(says("Which do you want?"));
    room.say(&cid, "Is there anything to decide").await;
    // An answer that spends the day's tokens: the next line is a note.
    room.ear
        .answer(says_costing("It is kept as it is.", 2_000_000));
    room.say(&cid, "Keep it").await;
    room.say(&cid, "One more thing").await;
    // A day on, the session has ended too.
    room.clock.fetch_add(decide::DAY_MS + 1, Ordering::SeqCst);
    room.sign_in().await;
    room.ear.answer((503, "{}".to_owned()));
    room.say(&cid, "And now").await;
    room.ear.answer(says("It waits in the backlog."));
    room.say(&cid, "Where does it stand").await;
    holds("ticket.jsonl", &room.bodies());
}

#[tokio::test]
async fn a_second_round_asks_as_before() {
    // No words and four calls: arguments as text and as an object, a
    // number written as 1.0, a call with no id and a name no tool has, a
    // result too long, and a fourth call refused. Then the last round's
    // tools.
    let room = Room::new().await;
    let many: Vec<Value> = (0..3000)
        .map(|i| json!({"kind": format!("act{i}"), "enabled": true, "why": null}))
        .collect();
    room.shows(457, view_457(json!(many)));
    room.ear.answer(calling(
        None,
        json!([
            {"id": "r1", "type": "function", "function": {"name": "list_tickets", "arguments": "{\"words\": \"console\", \"limit\": 1.0}"}},
            {"id": "r2", "type": "function", "function": {"name": "read_ticket", "arguments": {"number": 457}}},
            {"type": "function", "function": {"name": "open_the_door", "arguments": "{}"}},
            call("r4", "offer_choices", &json!({"choices": ["Yes"]})),
        ]),
    ));
    room.ear.answer(calling(
        Some("Looking further."),
        json!([call("r5", "list_tickets", &json!({}))]),
    ));
    room.ear.answer(says("Two tickets wait."));
    room.wizard("What is in the backlog").await;
    holds("round.jsonl", &room.bodies());
}

#[tokio::test]
async fn an_answer_sent_back_asks_as_before() {
    let room = Room::new().await;
    room.ear.answer(says(
        "Press \"Lift the hold\" to put #431 back in the line.",
    ));
    room.ear
        .answer(says("#431 waits for a person to lift its hold."));
    room.wizard("What about 431").await;
    holds("sent-back.jsonl", &room.bodies());
}

#[tokio::test]
async fn an_intro_asks_as_before() {
    // #418 is frozen by its epic, in the current release.
    let room = Room::new().await;
    room.shows(
        418,
        view(418, "question", "Waiting on an answer", json!([])),
    );
    room.ear.answer(says("#418 waits on an answer."));
    room.open(418).await;
    holds("intro.jsonl", &room.bodies());
}

#[tokio::test]
async fn a_catch_up_asks_as_before() {
    let room = Room::new().await;
    room.ear.answer(says("It waits for the epic."));
    let cid = room.open(418).await;
    room.ear.answer(calling(
        None,
        json!([call("k1", "keep_for_later", &json!({}))]),
    ));
    room.ear.answer(says(&decide::kept_said(418, "question")));
    room.say(&cid, "Change it so it counts per account").await;
    let mut t = tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 419 {
            row["state"]["kind"] = json!("in_review");
        }
    }
    room.industry
        .set(Method::GET, "/obeya/f/acme/tickets", 200, t);
    room.ear.answer(says(
        "What you asked while it was frozen: it counts per account.",
    ));
    let r = room.call(Method::GET, &format!("{F}/tickets"), None).await;
    assert_eq!(r.0, 200, "{}", r.1);
    room.app.settled().await;
    holds("catch-up.jsonl", &room.bodies());
}

#[tokio::test]
async fn a_shaped_turn_asks_as_before() {
    // The plugin's section between Obeya's rules and the chat's data, in
    // an epic's chat with its tickets.
    let room = Room::new().await;
    let grill = "## Interview until nothing is assumed\n\nAsk one question at a time.";
    room.industry.set(
        Method::GET,
        "/obeya/f/acme/skills",
        200,
        json!({"api": 1, "chat": "obeya", "skills": [
            {"plugin": "specs", "label": "Spec interview", "commit": "0123456789abcdef0123456789abcdef01234567",
             "id": "grill", "about": "Interview", "chats": ["obeya"], "text": grill,
             "sha256": obeya::hex(&obeya::sha256(grill.as_bytes()))}]}),
    );
    room.shows(
        415,
        view(415, "queued", "Assigned to be worked on", json!([])),
    );
    room.ear.answer(says("The epic waits for its two tickets."));
    room.open(415).await;
    holds("shaped.jsonl", &room.bodies());
}

#[test]
fn every_tool_is_written_as_before() {
    let mut sets = vec![json!(tools::schemas()).to_string()];
    for kind in [ChatKind::Wizard, ChatKind::Ticket, ChatKind::Epic] {
        sets.push(json!(tools::schemas_for(kind)).to_string());
        sets.push(json!(tools::last_schemas(kind)).to_string());
    }
    holds("tools.jsonl", &sets);
}

// ------------------------------------- the port's types, written again

/// `s` for the life of the test, as a tool spec holds its words.
fn kept(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

fn kept_texts(v: &Value) -> &'static [&'static str] {
    let words: Vec<&'static str> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|w| kept(w.as_str().unwrap()))
        .collect();
    Box::leak(words.into_boxed_slice())
}

/// A recorded message read back as the port's.
fn message_of(m: &Value) -> Message {
    let content = || m["content"].as_str().map(str::to_owned);
    match m["role"].as_str().unwrap() {
        "system" => Message::System(content().unwrap()),
        "user" => Message::User(content().unwrap()),
        "assistant" => Message::Assistant {
            text: content(),
            calls: m["tool_calls"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| ToolCall {
                    id: c["id"].as_str().unwrap().to_owned(),
                    name: c["function"]["name"].as_str().unwrap().to_owned(),
                    args: Args::parse(c["function"]["arguments"].as_str().unwrap()),
                })
                .collect(),
        },
        "tool" => Message::Tool {
            call: m["tool_call_id"].as_str().unwrap().to_owned(),
            result: Shown::new(content().unwrap()),
        },
        other => panic!("a recorded role {other}"),
    }
}

/// A recorded tool read back as the port's.
fn spec_of(t: &Value) -> ToolSpec {
    let f = &t["function"];
    ToolSpec {
        name: kept(f["name"].as_str().unwrap()),
        about: kept(f["description"].as_str().unwrap()),
        takes: fields_of(&f["parameters"]),
    }
}

fn fields_of(o: &Value) -> Fields {
    Fields {
        fields: o["properties"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, p)| (kept(name), param_of(p)))
            .collect(),
        required: kept_texts(&o["required"]),
    }
}

fn param_of(p: &Value) -> Param {
    let about = p.get("description").map(|d| kept(d.as_str().unwrap()));
    let size = |key: &str| {
        p.get(key)
            .map(|n| usize::try_from(n.as_u64().unwrap()).unwrap())
    };
    match p["type"].as_str().unwrap() {
        "integer" => Param::Number,
        "string" => Param::Text {
            one_of: p.get("enum").map(kept_texts),
            about,
        },
        "array" if p["items"]["type"] == "string" => Param::Texts {
            min: size("minItems"),
            max: size("maxItems"),
        },
        "array" => {
            let keys: Vec<&String> = p.as_object().unwrap().keys().collect();
            let at = |k: &str| keys.iter().position(|x| *x == k);
            Param::Objects {
                fields: fields_of(&p["items"]),
                max: size("maxItems"),
                about,
                max_first: at("maxItems") < at("items"),
            }
        }
        other => panic!("a recorded type {other}"),
    }
}

/// Every request recorded from v0.6.3, read back as the port's messages
/// and tools, is written again byte for byte: by the adapter's `request`,
/// and through the converters the old trait takes.
#[test]
fn every_recorded_request_is_written_again_from_the_ports_types() {
    let g = Gateway::new(URL, POOL, Secret::new(GATEWAY_KEY), MODEL).unwrap();
    let mut seen = 0;
    for name in [
        "wizard.jsonl",
        "ticket.jsonl",
        "round.jsonl",
        "sent-back.jsonl",
        "intro.jsonl",
        "catch-up.jsonl",
        "shaped.jsonl",
    ] {
        for (i, line) in text(name).lines().enumerate() {
            let v: Value = serde_json::from_str(line).unwrap();
            let messages: Vec<Message> = v["messages"]
                .as_array()
                .unwrap()
                .iter()
                .map(message_of)
                .collect();
            let tools: Vec<ToolSpec> = v["tools"]
                .as_array()
                .into_iter()
                .flatten()
                .map(spec_of)
                .collect();
            let got = String::from_utf8(g.request(&messages, &tools)).unwrap();
            assert!(
                got == line,
                "{name}, request {}\n got: {got}\nwant: {line}",
                i + 1
            );
            assert_eq!(
                json!(gateway::v1::messages(&messages)).to_string(),
                v["messages"].to_string(),
                "{name}, request {}",
                i + 1
            );
            if !tools.is_empty() {
                assert_eq!(
                    json!(gateway::v1::tools(&tools)).to_string(),
                    v["tools"].to_string(),
                    "{name}, request {}",
                    i + 1
                );
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 22, "every recorded request");
}

/// Each recorded tool set, read back as the port's tools, is written
/// again byte for byte through the converter.
#[test]
fn every_recorded_tool_set_is_written_again_from_the_ports_types() {
    for (i, line) in text("tools.jsonl").lines().enumerate() {
        let v: Value = serde_json::from_str(line).unwrap();
        let tools: Vec<ToolSpec> = v.as_array().unwrap().iter().map(spec_of).collect();
        let got = json!(gateway::v1::tools(&tools)).to_string();
        assert!(got == line, "tool set {}\n got: {got}\nwant: {line}", i + 1);
    }
}

// ------------------------------------------- the gateway's own contract

async fn gateway(ear: &Ear) -> Gateway {
    let base = stand_in(ear.clone()).await;
    Gateway::new(&format!("{base}/"), POOL, Secret::new(GATEWAY_KEY), MODEL).unwrap()
}

#[tokio::test]
async fn the_gateway_is_called_as_the_contract_says() {
    let ear = Ear::default();
    let g = gateway(&ear).await;
    ear.answer(says("Hello."));
    let messages = [json!({"role": "user", "content": "Hello"})];
    let a = g.ask(&messages, &[]).await.unwrap();
    assert_eq!(a.text.as_deref(), Some("Hello."));
    assert_eq!(a.tokens, 10);
    let tool = json!({"type": "function", "function": {"name": "keep_for_later", "description": "Keep it.",
                      "parameters": {"type": "object", "properties": {}, "required": [], "additionalProperties": false}}});
    ear.answer(says("Kept."));
    g.ask(&messages, std::slice::from_ref(&tool)).await.unwrap();
    let heard = ear.heard();
    assert_eq!(heard.len(), 2);
    for h in &heard {
        assert_eq!(h.method, "POST");
        assert_eq!(h.path, "/main/v1/chat/completions");
        assert_eq!(h.auth.as_deref(), Some(&*format!("Bearer {GATEWAY_KEY}")));
        assert_eq!(h.kind.as_deref(), Some("application/json"));
    }
    // No tools on offer leaves the field out.
    assert_eq!(
        String::from_utf8(heard[0].body.clone()).unwrap(),
        r#"{"model":"a-model-for-the-samples","stream":false,"max_tokens":3000,"temperature":0.2,"messages":[{"role":"user","content":"Hello"}]}"#
    );
    assert_eq!(
        String::from_utf8(heard[1].body.clone()).unwrap(),
        format!(
            r#"{{"model":"a-model-for-the-samples","stream":false,"max_tokens":3000,"temperature":0.2,"messages":[{{"role":"user","content":"Hello"}}],"tools":[{tool}]}}"#
        )
    );
}

#[tokio::test]
async fn busy_is_429_and_503_and_any_other_failure_is_other() {
    let ear = Ear::default();
    let g = gateway(&ear).await;
    let messages = [json!({"role": "user", "content": "Hello"})];
    for (status, want) in [
        (429, Failure::Busy),
        (503, Failure::Busy),
        (500, Failure::Other),
        (404, Failure::Other),
        (401, Failure::Other),
    ] {
        // The server's words, the key among them, go nowhere.
        ear.answer((status, json!({"error": GATEWAY_KEY}).to_string()));
        let got = g.ask(&messages, &[]).await;
        assert_eq!(got, Err(want), "{status}");
        assert!(!format!("{got:?}").contains(GATEWAY_KEY));
    }
    // A gateway that cannot be reached.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let away = Gateway::new(
        &format!("http://{addr}"),
        POOL,
        Secret::new(GATEWAY_KEY),
        MODEL,
    )
    .unwrap();
    assert_eq!(away.ask(&messages, &[]).await, Err(Failure::Other));
}

#[tokio::test]
async fn an_answer_over_a_mebibyte_is_an_empty_answer() {
    let ear = Ear::default();
    let g = gateway(&ear).await;
    let (_, small) = says("x");
    let big = small.replace("\"x\"", &format!("\"{}\"", "x".repeat(1 << 20)));
    ear.answer((200, big));
    let a = g
        .ask(&[json!({"role": "user", "content": "Hello"})], &[])
        .await
        .unwrap();
    assert_eq!(a, empty());
}

// ------------------------------------------- an answer's edges, read

fn empty() -> Answer {
    Answer {
        text: None,
        calls: vec![],
        tokens: gateway::USAGE_MISSING,
        cut: false,
    }
}

fn answer_of(message: Value, finish: &str, usage: Value) -> Vec<u8> {
    json!({"choices": [{"message": message, "finish_reason": finish}], "usage": usage})
        .to_string()
        .into_bytes()
}

fn calls_of(calls: Value) -> Vec<Call> {
    gateway::read(&answer_of(
        json!({"role": "assistant", "content": null, "tool_calls": calls}),
        "tool_calls",
        json!({"total_tokens": 7}),
    ))
    .calls
}

#[test]
fn an_unreadable_answer_is_empty_and_costs_what_a_missing_count_costs() {
    assert_eq!(gateway::USAGE_MISSING, 4000);
    for bytes in [&b"not json"[..], b"", b"{}", b"[]", br#"{"choices": []}"#] {
        assert_eq!(gateway::read(bytes), empty(), "{bytes:?}");
    }
}

#[test]
fn a_count_of_zero_or_none_counts_as_missing() {
    let message = json!({"role": "assistant", "content": "Hi"});
    for usage in [
        json!({"total_tokens": 0}),
        json!({}),
        json!({"total_tokens": "12"}),
        json!({"total_tokens": -3}),
    ] {
        let a = gateway::read(&answer_of(message.clone(), "stop", usage.clone()));
        assert_eq!(a.tokens, 4000, "{usage}");
        assert_eq!(a.text.as_deref(), Some("Hi"));
    }
    let a = gateway::read(&answer_of(message, "stop", json!({"total_tokens": 12})));
    assert_eq!(a.tokens, 12);
}

#[test]
fn an_answer_that_did_not_finish_is_cut() {
    let words = json!({"role": "assistant", "content": "Half a"});
    let usage = json!({"total_tokens": 7});
    for (finish, cut) in [
        ("stop", false),
        ("tool_calls", false),
        ("length", true),
        ("content_filter", true),
    ] {
        let a = gateway::read(&answer_of(words.clone(), finish, usage.clone()));
        assert_eq!(a.cut, cut, "{finish}");
    }
    // Nothing said is not cut: there is nothing to keep.
    let nothing = json!({"role": "assistant", "content": null});
    assert!(!gateway::read(&answer_of(nothing, "length", usage)).cut);
}

#[test]
fn seventeen_calls_keep_sixteen() {
    assert_eq!(gateway::CALLS_KEPT, 16);
    let many: Vec<Value> = (0..17)
        .map(|i| call(&format!("c{i}"), "list_tickets", &json!({})))
        .collect();
    let got = calls_of(json!(many));
    assert_eq!(got.len(), 16);
    assert_eq!(got[15].id, "c15");
}

#[test]
fn an_id_missing_empty_or_too_long_is_the_calls_place() {
    let long = "i".repeat(65);
    let ok = "i".repeat(64);
    let got = calls_of(json!([
        {"type": "function", "function": {"name": "a", "arguments": "{}"}},
        {"id": "", "type": "function", "function": {"name": "b", "arguments": "{}"}},
        {"id": long, "type": "function", "function": {"name": "c", "arguments": "{}"}},
        {"id": 7, "type": "function", "function": {"name": "d", "arguments": "{}"}},
        {"id": ok, "type": "function", "function": {"name": "e", "arguments": "{}"}},
    ]));
    let ids: Vec<&str> = got.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["call-0", "call-1", "call-2", "call-3", ok.as_str()]);
}

#[test]
fn a_name_too_long_or_not_text_is_empty() {
    let long = "n".repeat(65);
    let ok = "n".repeat(64);
    let got = calls_of(json!([
        {"id": "a", "type": "function", "function": {"name": long, "arguments": "{}"}},
        {"id": "b", "type": "function", "function": {"name": 3, "arguments": "{}"}},
        {"id": "c", "type": "function", "function": {"arguments": "{}"}},
        {"id": "d", "type": "function", "function": {"name": ok, "arguments": "{}"}},
    ]));
    let names: Vec<&str> = got.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["", "", "", ok.as_str()]);
}

#[test]
fn arguments_too_long_not_json_or_not_an_object_are_none() {
    let limit = 32 << 10;
    // `n` bytes of JSON: {"w":"…"} is 8 bytes more than its text.
    let text_of = |n: usize| json!({"w": "x".repeat(n - 8)}).to_string();
    let object_of = |n: usize| json!({"w": "x".repeat(n - 8)});
    let got = calls_of(json!([
        {"id": "a", "type": "function", "function": {"name": "f", "arguments": text_of(limit)}},
        {"id": "b", "type": "function", "function": {"name": "f", "arguments": text_of(limit + 1)}},
        {"id": "c", "type": "function", "function": {"name": "f", "arguments": object_of(limit)}},
        {"id": "d", "type": "function", "function": {"name": "f", "arguments": object_of(limit + 1)}},
        {"id": "e", "type": "function", "function": {"name": "f", "arguments": "not json"}},
        {"id": "f", "type": "function", "function": {"name": "f", "arguments": "[1, 2]"}},
        {"id": "g", "type": "function", "function": {"name": "f", "arguments": "\"words\""}},
        {"id": "h", "type": "function", "function": {"name": "f", "arguments": [1, 2]}},
        {"id": "i", "type": "function", "function": {"name": "f", "arguments": 12}},
        {"id": "j", "type": "function", "function": {"name": "f"}},
        {"id": "k", "type": "function", "function": {"name": "f", "arguments": "{\"number\": 1.0}"}},
        {"id": "l", "type": "function", "function": {"name": "f", "arguments": "{\"number\": 1.00}"}},
        {"id": "m", "type": "function", "function": {"name": "f", "arguments": "{\"number\": 1e2}"}},
        {"id": "n", "type": "function", "function": {"name": "f", "arguments": "{\"number\": 1}"}},
    ]));
    let read: Vec<(bool, String)> = got
        .iter()
        .map(|c| (c.args.get("w").is_some(), c.args.to_string()))
        .collect();
    assert!(read[0].0, "at the limit, read");
    assert!(read[2].0, "at the limit, read");
    for i in [1, 3, 4, 5, 6, 7, 8, 9] {
        assert_eq!(read[i].1, "{}", "call {i}");
    }
    // A number is read as a number, not kept as the model wrote it: one
    // with a fraction or an exponent stays a float and is written again
    // the shortest way (1.00 as 1.0, 1e2 as 100.0), never narrowed to a
    // whole number; one without stays whole.
    assert_eq!(read[10].1, r#"{"number":1.0}"#);
    assert_eq!(read[11].1, r#"{"number":1.0}"#);
    assert_eq!(read[12].1, r#"{"number":100.0}"#);
    assert_eq!(read[13].1, r#"{"number":1}"#);
}
