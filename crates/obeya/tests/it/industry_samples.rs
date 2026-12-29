//! Industry's own answers, as its tests make them (`tests/industry-samples/`,
//! copied by its `refresh.sh`), read by Obeya's real client: the HTTP
//! client against a server that answers with the samples, the answer
//! types, the tickets and their releases, the stream, the fragment and the
//! config. The fixture answers in the same shapes. A field industry renames
//! or drops fails here, not in front of a person.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt as _, Either, Full};
use hyper::body::{Frame, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response};
use hyper_util::rt::TokioIo;
use obeya::config;
use obeya::fixture::{FixtureIndustry, World as FixtureWorld};
use obeya::web::App;
use obeya_adapters::industry::{self, http::HttpIndustry, link::Keeper, read};
use obeya_adapters::memory::LocalMemory;
use obeya_core::answers::{self, Access, Board, Comment, Console, EntryKind, Hint, ReleasesAnswer};
use obeya_core::asks::{
    AnswerAsk, ApplyAsk, AsCame, ChangeAsk, Choice, Close, CloseReason, CommentAsk, FileAsk,
    MoveAsk, Place, Press, PressKind, ReleaseKind, ReportAsk, SubAsk,
};
use obeya_core::bridge;
use obeya_core::decide::closing::{self, Field};
use obeya_core::decide::releases::Slot;
use obeya_core::decide::{self, releases::Places, state::Stage};
use obeya_core::outcomes::{Down, Fail, Refusal, Why};
use obeya_port::Secret;
use obeya_port::industry::{Industry, On};
use obeya_port::store::Act;
use obeya_port::store::Store;
use obeya_store::SqliteStore;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::common::{APIS_HEADER, APIS_SERVED, Script, TestDir};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/industry-samples");
const FACTORY: &str = "acme-web";
const KEY: &str = "k3y-of-industry-for-obeya-0123456789abcdef";
const LANDING: &str = "http://industry.example.org";
/// Industry's annex door for Obeya: the routes' prefix, the header Obeya
/// names itself with and the header its key rides in, written out here as
/// industry's door reads them, so a change on Obeya's side alone turns
/// these tests red.
const DOOR: &str = "/annex/obeya/";
const NAME_HEADER: &str = "x-industry-annex";
const KEY_HEADER: &str = "x-industry-annex-key";
/// Industry 2.0's key header, which industry's door refuses.
const KEY_HEADER_20: &str = "x-industry-obeya";

fn text(name: &str) -> String {
    std::fs::read_to_string(Path::new(DIR).join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn json_of(name: &str) -> Value {
    serde_json::from_str(&text(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A route's sample: its status and its body.
pub(crate) fn sample(name: &str) -> (u16, Value) {
    let v = json_of(name);
    let status = u16::try_from(v["status"].as_u64().expect("a status")).unwrap();
    (status, v["body"].clone())
}

pub(crate) fn body(name: &str) -> Value {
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
        let got = obeya_core::digest::hex(&obeya_core::digest::sha256(text(name).as_bytes()));
        assert_eq!(got, sum, "{name} was changed after it was copied");
        named.insert(name.to_owned());
    }
    let mut there: BTreeSet<String> = std::fs::read_dir(DIR)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json") || n.ends_with(".sse"))
        .collect();
    // Industry's records of the API versions, one folder for each API.
    for api in std::fs::read_dir(Path::new(DIR).join("api-versions")).unwrap() {
        let api = api.unwrap();
        let name = api.file_name().into_string().unwrap();
        for record in std::fs::read_dir(api.path()).unwrap() {
            let record = record.unwrap().file_name().into_string().unwrap();
            there.insert(format!("api-versions/{name}/{record}"));
        }
    }
    assert!(
        there.iter().any(|n| n.starts_with("api-versions/")),
        "industry's API records are here"
    );
    assert_eq!(there, named, "every sample is in the manifest, and no more");
}

#[test]
fn every_answer_reads_as_its_type() {
    let t: answers::Taken = answers::read(&body("take.json")).unwrap();
    assert!(!t.session.is_empty());
    let me: answers::Me = answers::read(&body("who.json")).unwrap();
    assert_eq!(me.login, "jules");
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
        ("act.answer.not-allowed.json", 409),
        ("act.answer.not-yours.json", 403),
        ("act.answer.nothing-waits.json", 409),
    ] {
        let (got, b) = sample(name);
        assert_eq!(got, status, "{name}");
        assert!(
            b["title"].as_str().is_some_and(|t| !t.is_empty()),
            "{name}: {b}"
        );
    }
    let r: ReleasesAnswer = answers::read(&body("releases.json")).unwrap();
    let ReleasesAnswer::Board(board) = r else {
        panic!("the board")
    };
    assert_eq!(
        board
            .slots
            .iter()
            .map(|s| s.slot.plan())
            .collect::<Vec<_>>(),
        Slot::ALL.map(Some)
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
            decide::state::BoardStage::of(s).is_some(),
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
        "ticket.stopped.json",
        "act.json",
    ] {
        let v: answers::View =
            answers::read(&body(name)).unwrap_or_else(|| panic!("{name} is not a view"));
        assert!(decide::state::stage(&v.state.kind).is_some(), "{name}");
        for a in &v.actions {
            assert!(
                PressKind::of(&a.kind).is_some() || a.kind == "close",
                "{name}: a press Obeya knows: {}",
                a.kind
            );
        }
    }
    // The progress line starts at Idea (D22), with no Prototype stage and
    // no skip mark: done once the ticket is in line, now while a ticket
    // not ready yet waits for its go-ahead, which is Obeya's Idea stage.
    for name in [
        "ticket.json",
        "ticket.running.json",
        "ticket.ready.json",
        "act.json",
        "act.close.json",
        "act.reply.json",
    ] {
        let b = body(name);
        let stages = b["progress"]["stages"].as_array().unwrap();
        let keys: Vec<&str> = stages.iter().map(|x| x["key"].as_str().unwrap()).collect();
        assert_eq!(
            keys,
            ["idea", "line", "plan", "prod", "review", "ship"],
            "{name}"
        );
        assert_eq!(stages[0]["name"], "Idea", "{name}");
        assert!(stages.iter().all(|x| x["mark"] != "skip"), "{name}");
        let idea = if b["state"]["kind"] == "not_ready" {
            "now"
        } else {
            "done"
        };
        assert_eq!(stages[0]["mark"], idea, "{name}");
    }
    // A Go press answers with the ticket after the press (industry #1715):
    // assigned, in line.
    let go = body("act.json");
    assert_eq!(go["state"]["kind"], "queued");
    assert_eq!(
        decide::state::stage("queued"),
        Some(decide::state::Stage::Queue)
    );
    assert_eq!(go["progress"]["detail"]["at"], 1);
    // A close (D15): the view with industry's sentence beside it, and its
    // press last among the actions with the ways it takes.
    let closed =
        read::close(200, body("act.close.json").to_string().as_bytes()).expect("a close reads");
    assert_eq!(
        closed.said,
        "#433 is closed as not planned. Its pull request #512 stays open."
    );
    assert!(closed.view.doc.fields().get("said").is_none());
    for name in ["ticket.json", "act.close.json"] {
        let b = body(name);
        let last = b["actions"].as_array().unwrap().last().unwrap().clone();
        assert_eq!(last["kind"], "close", "{name}");
        assert_eq!(last["text"], "Close", "{name}");
        assert_eq!(last["reasons"], json!(CloseReason::WORDS), "{name}");
    }
    let v: answers::View = answers::read(&body("ticket.json")).unwrap();
    let ask = v.millwright.ask.expect("an open ask");
    assert_eq!(ask.options, ["Per account", "Per address"]);
    // The person's comment would be taken as the answer (B10).
    assert!(ask.answers);
    // A person who may not read the factory: industry's words, which the
    // client knows it by.
    let (_, b) = sample("error.reader.json");
    assert_eq!(b["title"], industry::read::NOT_READER);
    let c: answers::Commented = answers::read(&body("comment.json")).unwrap();
    assert!(!c.url.is_empty());
    // A point added to a ticket's text, and its refusal while frozen (A13).
    let t: answers::TextAdded = answers::read(&body("text.json")).unwrap();
    assert!(t.ok && !t.url.is_empty());
    let (status, b) = sample("text.frozen.json");
    assert_eq!(status, 409);
    assert!(b["title"].as_str().is_some_and(|e| !e.is_empty()));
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
    assert_eq!(f.release.slot, Some(answers::SlotWord::Plan(Slot::Next)));
    let f: answers::Filed = answers::read(&body("file.problem.json")).unwrap();
    assert!(f.subs.is_empty());
    assert_eq!(f.epic, None);
    let mut no_epic = body("file.problem.json");
    no_epic.as_object_mut().unwrap().remove("epic");
    assert!(answers::read::<answers::Filed>(&no_epic).is_none());
    assert_eq!(f.release.slot, Some(answers::SlotWord::Plan(Slot::Backlog)));
    assert!(body("queue.json")["order"].is_object());
}

#[test]
fn a_renamed_or_missing_field_is_unreadable_not_empty() {
    let mut t = body("tickets.json");
    t["tickets"][0].as_object_mut().unwrap().remove("release");
    assert!(crate::common::tickets_in(&t, &Places::default()).is_none());
    let mut t = body("tickets.json");
    t["tickets"][1]["epic"] = json!(405);
    assert!(crate::common::tickets_in(&t, &Places::default()).is_none());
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
    let places = crate::common::places_in(&r);
    let (list, at) = crate::common::tickets_in(&body("tickets.json"), &places).unwrap();
    assert_eq!(at.as_deref(), Some("2026-11-18T12:00:00Z"));
    let by: BTreeMap<u64, decide::tickets::Ticket> = list.into_iter().map(|t| (t.n, t)).collect();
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
    let (list, _) = crate::common::tickets_in(&body("tickets.json"), &Places::default()).unwrap();
    assert!(list.iter().all(|t| t.release.is_none()));
    let (list, at) = crate::common::tickets_in(&body("tickets.unread.json"), &places).unwrap();
    assert!(list.is_empty() && at.is_none());
}

#[test]
fn a_ticket_in_a_plugins_phase_reads_by_its_name_and_frozen() {
    // The ticket answer, read as a library caller reads it (D32).
    let bytes = serde_json::to_vec(&body("ticket.phase.json")).unwrap();
    let t = read::ticket(200, &bytes).expect("reads");
    let state = &t.view.as_ref().expect("a view").state;
    assert_eq!(
        (state.kind.as_str(), state.phase.as_deref()),
        ("phase", Some("tehas:p-audit-review"))
    );
    assert_eq!(state.obeya_kind(), "tehas:p-audit-review");
    assert_eq!(state.stage_name(), "audit-review");
    assert!(state.own_frozen());
    // What a person reads names no label: only `state.phase` still has it.
    let mut d =
        obeya_core::answers::Verbatim::parse(body("ticket.phase.json").to_string().as_bytes())
            .expect("JSON");
    d.plain_view();
    let v = d.fields();
    let text = v.json();
    assert_eq!(text.matches("tehas:p-").count(), 1, "{text}");
    assert_eq!(v.at("state").text("says"), Some("In audit-review."));
    assert_eq!(
        v.at("progress")
            .at("stages")
            .item(3)
            .at("fact")
            .text("text"),
        Some("audit-review")
    );
    // The ticket list: #436 is kept, under no known stage, and frozen.
    let places = crate::common::places_in(&body("releases.json"));
    let (list, _) = crate::common::tickets_in(&body("tickets.phase.json"), &places).unwrap();
    let by: BTreeMap<u64, decide::tickets::Ticket> = list.into_iter().map(|t| (t.n, t)).collect();
    assert_eq!(by.len(), 7, "every ticket is read");
    let t = &by[&436];
    assert_eq!((t.stage, t.kind.as_str()), (None, "tehas:p-audit-review"));
    assert_eq!(decide::state::stage_name(&t.kind), "audit-review");
    assert!(t.frozen);
    assert_eq!(t.says, "In audit-review.");
    // The other tickets read as in tickets.json.
    assert_eq!(by[&406].stage, Some(Stage::Build));
    assert!(!by[&431].frozen);
}

/// A ticket whose closing pull requests industry could not read says so
/// with `changes_unread`, and draws none: Obeya reads the flag, so the page
/// says they cannot be read, never that there are none (OB-80). The other
/// recorded views say false; absent is false, and a flag that is not a
/// boolean makes the view unreadable. The sample is industry's own, of a
/// ticket in line (tehas-industry#1780).
#[test]
fn a_ticket_whose_pull_requests_were_not_read_says_so() {
    let name = "ticket.changes-unread.json";
    let bytes = serde_json::to_vec(&body(name)).unwrap();
    let v = read::ticket(200, &bytes)
        .expect("reads")
        .read()
        .expect("a view");
    assert!(v.read.changes_unread);
    // Its progress stands, with no pull request in it.
    let rows = v.doc.fields().at("progress").at("detail").at("rows");
    assert!(
        rows.items().is_some_and(|r| !r.is_empty()),
        "{}",
        rows.json()
    );
    let mut parts = rows
        .items()
        .into_iter()
        .flatten()
        .flat_map(|r| r.items().into_iter().flatten());
    assert!(
        parts.all(|p| p.text("kind") != Some("link")),
        "{}",
        rows.json()
    );
    for name in [
        "ticket.json",
        "ticket.running.json",
        "ticket.ready.json",
        "act.json",
    ] {
        let v: answers::View = answers::read(&body(name)).unwrap_or_else(|| panic!("{name}"));
        assert!(!v.changes_unread, "{name}");
    }
    let mut b = body("ticket.json");
    b.as_object_mut().unwrap().remove("changes_unread");
    assert!(
        !answers::read::<answers::View>(&b)
            .expect("reads")
            .changes_unread
    );
    b["changes_unread"] = json!("true");
    let bytes = serde_json::to_vec(&b).unwrap();
    assert!(matches!(
        read::ticket(200, &bytes).and_then(answers::Ticket::read),
        Err(Fail::Unreadable)
    ));
}

/// The kind and the data of each event of the stream sample, as its lines
/// say them.
fn events_of(sse: &str) -> Vec<(String, String)> {
    sse.split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .map(|b| {
            let (mut kind, mut data) = (String::new(), String::new());
            for line in b.lines() {
                if let Some(v) = line.strip_prefix("event:") {
                    kind = v.trim().to_owned();
                } else if let Some(v) = line.strip_prefix("data:") {
                    data.push_str(v.strip_prefix(' ').unwrap_or(v));
                }
            }
            (kind, data)
        })
        .collect()
}

#[test]
fn every_event_of_the_stream_is_one_obeya_knows() {
    let events = events_of(&text("events.sse"));
    let kinds: Vec<&str> = events.iter().map(|(k, _)| k.as_str()).collect();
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
    for (kind, data) in &events {
        assert!(answers::HINTS.contains(&kind.as_str()), "{kind}");
        let data: Value = serde_json::from_str(data).unwrap_or(Value::Null);
        assert!(!data.is_null(), "{kind}: its data reads");
    }
    let t: answers::TicketHint = serde_json::from_str(&events[1].1).unwrap();
    assert_eq!(t.issue, 432);
    let r: answers::RefillHint = serde_json::from_str(&events[5].1).unwrap();
    assert_eq!(r.tickets, [432]);
    assert!(
        r.release.starts_with("0.11 "),
        "the next release's title: {r:?}"
    );
}

/// The names Obeya passes on are the kit's, as its events.js lists them.
#[test]
fn the_factory_events_are_the_kits_names() {
    let kit = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendor/tehas/host/fun/kit/events.js"
    ))
    .expect("the kit's events.js");
    let list = kit
        .split_once("export const names = Object.freeze([")
        .and_then(|(_, rest)| rest.split_once("]);"))
        .expect("the kit's names")
        .0;
    let names: Vec<&str> = list
        .split(',')
        .map(|n| n.trim().trim_matches('"'))
        .filter(|n| !n.is_empty())
        .collect();
    assert_eq!(names, answers::FACTORY_EVENTS);
}

/// Each envelope of industry's stream is a factory event passed on as the
/// text it came as; the stream's other events read as before.
#[test]
fn each_envelope_of_the_stream_is_passed_on_as_it_came() {
    let mut envelopes = Vec::new();
    for (kind, data) in events_of(&text("events.envelopes.sse")) {
        match read::hint_of(&kind, data.as_bytes()) {
            Some(Hint::Factory { name, envelope }) => {
                assert_eq!(name, kind);
                assert_eq!(envelope, data, "{name}: as it came");
                let e: Value = serde_json::from_str(&envelope).unwrap();
                assert_eq!(e["event"], name);
                envelopes.push(name);
            }
            other => assert!(answers::HINTS.contains(&kind.as_str()), "{other:?}"),
        }
    }
    assert_eq!(
        envelopes,
        [
            "cycle.started",
            "cycle.parked",
            "cycle.ended",
            "factory.limit-changed",
            "factory.limit-changed"
        ]
    );
    // A name the kit does not list is passed over; an envelope that is
    // not one line of a JSON object is no hint: what cannot be read is
    // never passed on or rewritten (A6, OB-46).
    let one = r#"{"api":1,"event":"cycle.started"}"#;
    assert_eq!(
        read::hint_of("cycle.renamed", one.as_bytes()),
        Some(Hint::Other)
    );
    for bad in [
        "{\"api\":1,\n\"event\":\"cycle.started\"}",
        "[1]",
        "not json",
        "",
    ] {
        assert_eq!(
            read::hint_of("cycle.started", bad.as_bytes()),
            None,
            "{bad}"
        );
    }
}

/// tehas reserves the event subjects `plugin-<name>` and `annex-<name>`
/// and raises neither in 2.x (tehas#3294). Obeya knows no such name: an
/// event of either kind is passed over, even with an envelope that reads.
#[test]
fn the_reserved_plugin_and_annex_subjects_are_passed_over() {
    for kind in ["plugin-x", "annex-x"] {
        let one = format!(r#"{{"api":1,"event":"{kind}"}}"#);
        assert_eq!(
            read::hint_of(kind, one.as_bytes()),
            Some(Hint::Other),
            "{kind}"
        );
    }
}

/// Each envelope of industry's stream reaches the person's page through
/// Obeya's server byte for byte (D30): read by the real client over HTTP,
/// sent to the person's own pages and written on the live stream as one
/// frame, `event: <name>` and the envelope as its one `data:` line. The
/// sample's `id:` is industry's, for its own replay, and Obeya writes none.
#[tokio::test]
async fn each_envelope_reaches_the_page_byte_for_byte() {
    let base = serve(Arc::default(), Plays::Envelopes).await;
    let dir = TestDir::new();
    let stores: Arc<dyn Store> =
        Arc::new(SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap());
    let app = Arc::new(App::new(
        site(),
        Arc::new(HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap()),
        |i| Arc::new(Keeper::new(i)),
        Arc::new(Script::default()),
        Arc::new(LocalMemory::new(stores.clone())),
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
    let cookie = h["set-cookie"].to_str().unwrap().split(';').next().unwrap();
    let want: Vec<String> = events_of(&text("events.envelopes.sse"))
        .into_iter()
        .filter(|(kind, _)| answers::FACTORY_EVENTS.contains(&kind.as_str()))
        .map(|(kind, data)| format!("event: {kind}\ndata: {data}\n\n"))
        .collect();
    assert_eq!(want.len(), 5, "{want:?}");
    let req = Request::builder()
        .uri(format!("/api/f/{FACTORY}/live"))
        .header("host", "obeya.example.org")
        .header("cookie", cookie)
        .body(Full::new(Bytes::new()))
        .unwrap();
    let r = Arc::clone(&app).handle(req).await;
    assert_eq!(r.status(), 200);
    let mut body = r.into_body();
    // Industry's stream ends after the sample and Obeya asks again, so
    // the envelopes may come more than once: the first of each counts.
    let mut got: Vec<String> = Vec::new();
    let mut said = Vec::new();
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    while got.len() < want.len() {
        let Ok(Some(Ok(frame))) = tokio::time::timeout_at(until, body.frame()).await else {
            panic!("the stream ended or went quiet: {said:?}");
        };
        let Ok(data) = frame.into_data() else {
            continue;
        };
        let frame = String::from_utf8(data.to_vec()).expect("the stream is UTF-8");
        let named = frame
            .strip_prefix("event: ")
            .and_then(|f| f.split_once('\n'));
        if named.is_some_and(|(name, _)| answers::FACTORY_EVENTS.contains(&name)) {
            got.push(frame.clone());
        }
        said.push(frame);
    }
    assert_eq!(got, want);
}

/// Obeya's fragment is industry's sample whole, field for field and byte
/// for byte, but for the menu: Obeya's menu has been empty since
/// 2.0.0-rc.2, while industry's own sample still shows the one Obeya item
/// until tehas-app/tehas-industry#2528. Industry's reader takes an empty
/// menu as no entry: `find_map` in `crates/workshop/src/fragment.rs` at
/// tehas-industry v2.1 looks for the item of the exact id, label and url,
/// and an absent item simply leaves the dashboard without an Obeya line.
#[test]
fn obeyas_fragment_is_the_one_industry_takes_whole() {
    let want = json_of("fragment.json");
    // The sample still carries the item: id, label and the address the
    // pages left behind. Obeya sends no menu item to answer it.
    assert_eq!(want["menu"].as_array().unwrap().len(), 1);
    assert_eq!(want["menu"][0]["id"], "obeya");
    assert_eq!(want["menu"][0]["label"], "Obeya");
    assert_eq!(want["menu"][0]["url"], "http://obeya.tehas/f/acme-web/");
    assert_eq!(want["menu"][0]["open"], "page");
    let mut want_no_item = want.clone();
    want_no_item["menu"] = json!([]);
    let places = crate::common::places_in(&body("releases.json"));
    let (mut list, _) = crate::common::tickets_in(&body("tickets.json"), &places).unwrap();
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
    let got = bridge::fragment(FACTORY, 1_795_003_200_000, Some(&list));
    assert_eq!(serde_json::to_value(&got).unwrap(), want_no_item);
    // As bytes too: a `Value` compares its keys in any order, and the
    // sample is read in its own order. Everything but the item's list is
    // whole: the notes, the factory, the time, the field order.
    let bytes = serde_json::to_string(&want_no_item).unwrap();
    assert!(
        bytes.starts_with(r#"{"fragment":1,"factory":"acme-web","time":"#),
        "the sample is read in its order: {bytes}"
    );
    assert_eq!(serde_json::to_string(&got).unwrap(), bytes);
}

#[test]
fn the_config_industry_writes_is_one_obeya_starts_with() {
    let dir = TestDir::new();
    let path = dir.path().join("config.json");
    std::fs::write(&path, text("config.json")).unwrap();
    let c = config::load(&path).unwrap_or_else(|p| panic!("{p:?}"));
    assert_eq!(c.obeya.url, "http://obeya.tehas");
    assert!(c.factories.contains_key(FACTORY));
    // The versions it says are the ones each answer's header says.
    let said: Vec<String> = c
        .industry_apis
        .iter()
        .map(|(api, v)| format!("{api}={v}"))
        .collect();
    let mut header: Vec<&str> = APIS_SERVED.split(',').collect();
    header.sort_unstable();
    assert_eq!(said, header);
}

/// The unit's command line, the key's file and variable and the gateway
/// key's file are the ones the program reads: started as industry starts
/// it, with the key left out, it stops on the key alone.
#[test]
fn the_program_reads_what_obeya_create_installs() {
    let install = json_of("install.json");
    assert_eq!(install["key_variable"], obeya::secrets::OBEYA_KEY);
    let gateway = install["gateway_key_file"].as_str().unwrap();
    assert_eq!(
        Path::new(gateway).file_name().and_then(|n| n.to_str()),
        Some(obeya::secrets::GATEWAY_KEY_FILE)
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
    let key = secrets.join(obeya::secrets::GATEWAY_KEY_FILE);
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
        .env_remove(obeya::secrets::OBEYA_KEY)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(78), "{err}");
    let problems: Vec<&str> = err.lines().collect();
    assert_eq!(problems.len(), 1, "the key alone is missing: {err}");
    assert!(problems[0].contains(obeya::secrets::OBEYA_KEY), "{err}");
}

// ------------------------------------------------- over HTTP, end to end

/// What the stand-in industry heard of one call: its method, its path with
/// the query, `Host`, whether it carried the key and a session, its
/// content type and its body's bytes.
#[derive(Clone, Debug)]
struct Asked {
    method: String,
    path: String,
    host: String,
    keyed: bool,
    session: bool,
    content_type: Option<String>,
    body: Vec<u8>,
    /// The names of the industry headers it carried, `x-industry-*`.
    industry_headers: Vec<String>,
}

type Heard = Arc<Mutex<Vec<Asked>>>;

/// What the stand-in says in the API versions header of each answer from
/// now on, or that it sends none.
type Says = Arc<Mutex<Option<String>>>;

/// What the stand-in answers: each route its sample, the same with the
/// stream of event envelopes for the stream, or one answer to every call,
/// at once or after a wait, or one stream that sends its start and then
/// stays open, or nothing at all.
#[derive(Clone)]
enum Plays {
    Samples,
    Envelopes,
    One { status: u16, body: Bytes, sse: bool },
    Late { wait: Duration, body: Bytes },
    Open { start: Bytes },
    Never,
}

/// A body that sends `start` and then stays open: an industry that stops
/// writing without closing the stream.
struct Open(Option<Bytes>);

impl hyper::body::Body for Open {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.0.take() {
            Some(b) => Poll::Ready(Some(Ok(Frame::data(b)))),
            None => Poll::Pending,
        }
    }
}

/// The sample that answers `method path`, as industry's routes would.
fn route(method: &Method, path: &str) -> Option<&'static str> {
    // Industry serves Obeya at its annex door alone: any other path is
    // nothing.
    let path = path.strip_prefix(DOOR)?;
    let f = format!("f/{FACTORY}/");
    let rest = path.strip_prefix(&f);
    Some(match (method.as_str(), path, rest) {
        ("POST", "take", _) => "take.json",
        ("GET", "who", _) => "who.json",
        ("GET", p, _) if p == format!("who?factory={FACTORY}") => "who.factory.json",
        ("GET", "who?factory=acme-api", _) => "who.not-on.json",
        ("GET", "serves", _) => "serves.json",
        ("POST", "signout", _) => "signout.json",
        ("GET", "f/acme-api/tickets", _) => "error.not-on.json",
        ("GET", _, Some("tickets")) => "tickets.json",
        ("GET", _, Some("releases")) => "releases.json",
        ("GET", _, Some("queue")) => "queue.json",
        ("GET", _, Some("ticket/431")) => "ticket.json",
        ("GET", _, Some("ticket/406")) => "ticket.running.json",
        ("GET", _, Some("ticket/433")) => "ticket.ready.json",
        ("GET", _, Some("ticket/999")) => "ticket.missing.json",
        ("GET", _, Some("ticket/401")) => "error.session.json",
        ("GET", _, Some("keyless")) => "error.key.json",
        ("GET", _, Some("ticket/403")) => "error.reader.json",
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

/// The stand-in's answer to `req`, with the API versions header `says`
/// holds, as industry's door puts it on every answer.
async fn answer(
    req: Request<Incoming>,
    heard: Heard,
    plays: Plays,
    says: Says,
) -> Result<Response<Either<Full<Bytes>, Open>>, Infallible> {
    let apis = says.lock().unwrap().clone();
    let mut answer = played(req, heard, plays).await?;
    if let Some(v) = apis {
        answer.headers_mut().insert(APIS_HEADER, v.parse().unwrap());
    }
    Ok(answer)
}

async fn played(
    req: Request<Incoming>,
    heard: Heard,
    plays: Plays,
) -> Result<Response<Either<Full<Bytes>, Open>>, Infallible> {
    let method = req.method().clone();
    let path = req
        .uri()
        .path_and_query()
        .map_or(String::new(), |p| p.as_str().to_owned());
    let header = |name: &str| {
        req.headers()
            .get(name)
            .and_then(|h| h.to_str().ok())
            .map(str::to_owned)
    };
    let host = header("host").unwrap_or_default();
    // As industry's door: the annex names itself, its key is in the annex
    // key header, and 2.0's header is no key at all.
    let keyed = header(NAME_HEADER).as_deref() == Some("obeya")
        && header(KEY_HEADER).as_deref() == Some(KEY)
        && header(KEY_HEADER_20).is_none();
    let session = req.headers().contains_key(industry::http::SESSION_HEADER);
    let content_type = header("content-type");
    let industry_headers = req
        .headers()
        .keys()
        .map(|n| n.as_str().to_owned())
        .filter(|n| n.starts_with("x-industry-"))
        .collect();
    let body = req
        .into_body()
        .collect()
        .await
        .map(|b| b.to_bytes().to_vec())
        .unwrap_or_default();
    heard.lock().unwrap().push(Asked {
        method: method.to_string(),
        path: path.clone(),
        host,
        keyed,
        session,
        content_type,
        body,
        industry_headers,
    });
    let r = match plays {
        Plays::Never => std::future::pending().await,
        Plays::Open { start } => {
            return Ok(Response::builder()
                .header("content-type", "text/event-stream")
                .body(Either::Right(Open(Some(start))))
                .unwrap());
        }
        Plays::One { status, body, sse } => Response::builder()
            .status(status)
            .header(
                "content-type",
                if sse {
                    "text/event-stream"
                } else {
                    "application/json"
                },
            )
            .body(Full::new(body)),
        Plays::Late { wait, body } => {
            tokio::time::sleep(wait).await;
            Response::builder()
                .header("content-type", "application/json")
                .body(Full::new(body))
        }
        Plays::Samples | Plays::Envelopes => match route(&method, &path) {
            Some(name) if name.ends_with(".sse") => {
                let name = match plays {
                    Plays::Envelopes => "events.envelopes.sse",
                    _ => name,
                };
                Response::builder()
                    .header("content-type", "text/event-stream")
                    .body(Full::new(Bytes::from(text(name))))
            }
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
        },
    };
    Ok(r.unwrap().map(Either::Left))
}

/// The stand-in industry: a server answering with the samples. Its address.
async fn stand_in(heard: Heard) -> String {
    serve(heard, Plays::Samples).await
}

/// A stand-in industry that plays `plays`, from an industry this Obeya
/// fits. Its address.
async fn serve(heard: Heard, plays: Plays) -> String {
    serve_saying(
        heard,
        plays,
        Arc::new(Mutex::new(Some(APIS_SERVED.to_owned()))),
    )
    .await
}

/// A stand-in industry that plays `plays`, and says the API versions
/// `says` holds at each answer. Its address.
async fn serve_saying(heard: Heard, plays: Plays, says: Says) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let (heard, plays, says) = (Arc::clone(&heard), plays.clone(), Arc::clone(&says));
            tokio::spawn(async move {
                let svc = service_fn(move |req| {
                    answer(req, Arc::clone(&heard), plays.clone(), Arc::clone(&says))
                });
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
    let t = i.take("code", "verifier").await.unwrap();
    let s = t.session.as_str();
    let on = On {
        session: s,
        factory: FACTORY,
    };
    let Ok(Access::Granted(st)) = i.access(on).await else {
        panic!("a standing");
    };
    assert!(st.can_read);
    let off = On {
        session: s,
        factory: "acme-api",
    };
    assert_eq!(i.access(off).await, Ok(Access::NotServed));
    // A session industry no longer knows is a sign-in, whatever the route.
    assert_eq!(
        i.ticket(on, 401).await.map(drop),
        Err(Fail::Down(Down::SignIn))
    );
    // A factory the person may not read is that, not a sign-in.
    assert_eq!(
        i.ticket(on, 403).await.map(drop),
        Err(Fail::Down(Down::NotReader))
    );
    let mut rx = i.hints(on).await.unwrap();
    let mut hints = Vec::new();
    while let Some(h) = rx.recv().await {
        hints.push(h);
    }
    assert!(
        matches!(
            hints.as_slice(),
            [
                Hint::Queue,
                Hint::Ticket(432),
                Hint::Queue,
                Hint::Tickets,
                Hint::Releases,
                Hint::Refill(_),
                Hint::SignedOut,
            ]
        ),
        "{hints:?}"
    );
    for a in heard.lock().unwrap().iter() {
        assert_eq!(a.host, "industry.example.org", "{} {}", a.method, a.path);
        assert!(a.keyed, "{} {} carries the key", a.method, a.path);
    }
    let sessioned: Vec<bool> = heard.lock().unwrap().iter().map(|h| h.session).collect();
    assert!(!sessioned[0], "take carries no session");
    assert!(sessioned[1..].iter().all(|s| *s));
}

fn site() -> config::Config {
    let mut s = crate::common::site();
    s.workshop.landing = LANDING.to_owned();
    s.obeya.attachments = false;
    s.factories = [FACTORY, "acme-api"]
        .map(|f| (f.to_owned(), config::Factory { dashboard: None }))
        .into_iter()
        .collect();
    s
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
    let stores: Arc<dyn Store> =
        Arc::new(SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap());
    let app = Arc::new(App::new(
        site(),
        Arc::new(HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap()),
        |i| Arc::new(Keeper::new(i)),
        Arc::new(Script::default()),
        Arc::new(LocalMemory::new(stores.clone())),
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
    assert_eq!(b["login"], "jules");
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
        Some(json!({"text": "Per account.", "answers_ask": false})),
        c,
    )
    .await;
    assert_eq!(status, 409, "{b}");
    assert_eq!(b["ask"]["options"], json!(["Per account", "Per address"]));
    let (status, b, _) = call(
        &app,
        Method::POST,
        &format!("{api}/t/432/comment"),
        Some(json!({"text": "It fails.", "answers_ask": false})),
        c,
    )
    .await;
    assert_eq!(status, 200, "{b}");

    // A factory Obeya is on for, but industry is not.
    let (status, _, _) = call(&app, Method::GET, "/api/f/acme-api/state", None, c).await;
    assert_eq!(status, 404);

    // Nothing Obeya says names the tracker.
    for a in heard.lock().unwrap().iter() {
        assert!(!a.path.contains("github"), "{}", a.path);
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
    let stores: Arc<dyn Store> =
        Arc::new(SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap());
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
        |i| Arc::new(Keeper::new(i)),
        model,
        Arc::new(LocalMemory::new(stores.clone())),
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
        .filter(|a| a.method == "POST" && a.path.ends_with("/text"))
        .map(|a| (a.path.clone(), a.keyed, a.session))
        .collect();
    assert_eq!(
        sent,
        [
            (format!("{DOOR}f/{FACTORY}/ticket/432/text"), true, true),
            (format!("{DOOR}f/{FACTORY}/ticket/433/text"), true, true),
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

/// How an answer came out, in words, to compare the fixture's with
/// industry's.
fn came<T>(r: &Result<T, Fail>, of: fn(&T) -> &'static str) -> String {
    match r {
        Ok(t) => of(t).to_owned(),
        Err(Fail::Refused(f)) => format!("{:?}, said: {}", f.why, f.said.is_some()),
        Err(other) => format!("{other:?}"),
    }
}

fn plain<T>(_: &T) -> &'static str {
    "yes"
}

fn viewed(t: &answers::Ticket) -> &'static str {
    if t.view.is_some() {
        "a view"
    } else {
        "no view"
    }
}

fn boarded(b: &Board) -> &'static str {
    match b {
        Board::Read(_) => "read",
        Board::NotPlanned { .. } => "not planned",
    }
}

fn granted(a: &Access) -> &'static str {
    match a {
        Access::Granted(_) => "granted",
        Access::NotServed => "not served",
        Access::Hidden => "hidden",
    }
}

fn commented(c: &Comment) -> &'static str {
    match c {
        Comment::Posted(_) => "posted",
        Comment::AskWaits(_) => "ask waits",
        Comment::OnWay => "on way",
    }
}

/// Asks `$ask` of the fixture `$fx` as `$on`, and of industry answering
/// sample `$name`: the same outcome through the port's decoders, and the
/// fixture's answer, as it would go on the wire, in the sample's status
/// and shape.
macro_rules! like {
    ($wrong:ident, $fx:expr, $on:expr, $name:expr, |$i:ident, $o:ident| $ask:expr, $of:expr) => {{
        let ours = {
            let $i = $fx;
            let $o = $on;
            $ask.await
        };
        let theirs = {
            let $i = &playing($name).await;
            let $o = ON;
            $ask.await
        };
        let (got, want) = (came(&ours, $of), came(&theirs, $of));
        if got != want {
            $wrong.push(format!("{}: {got} where industry's is {want}", $name));
        }
        let (status, sample) = sample($name);
        match $fx.0.last_answer() {
            Some((s, bytes)) => {
                let body: Value = serde_json::from_slice(&bytes).unwrap_or_default();
                if s != status {
                    $wrong.push(format!("{}: {s} where industry answers {status}", $name));
                }
                same_shape(&body, &sample, $name, &mut $wrong);
            }
            None => $wrong.push(format!("{}: the fixture answered nothing", $name)),
        }
    }};
}

#[tokio::test]
async fn the_fixture_answers_in_industrys_shapes() {
    let world = Arc::new(FixtureWorld::new());
    let fx = &FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "fixture",
        factory: obeya::fixture::FACTORY,
    };
    let mut wrong = Vec::new();
    let by = obeya::fixture::LOGIN.to_owned();
    let answer = |k: u32, by: &str| {
        Press::Answer(AnswerAsk {
            choice: Choice::Option(k),
            by: by.to_owned(),
        })
    };
    let (recorded, not_yours, nothing_waits) = (answer(1, &by), answer(1, "bea"), answer(9, &by));
    let stale = ApplyAsk {
        basis: AsCame::of(json!("0000")),
    };
    let merge = CommentAsk {
        text: "Merge it.".into(),
        answers_ask: false,
        key: None,
    };
    let fine = CommentAsk {
        text: "Fine.".into(),
        answers_ask: false,
        key: None,
    };
    let change = ChangeAsk {
        title: "Ticket page shows who asked".into(),
        body: "## What\n\nTicket page shows who asked, and when.".into(),
    };
    let close = |reason| Close {
        reason,
        of: None,
        note: None,
    };
    let (not_planned, completed) = (
        close(CloseReason::NotPlanned),
        close(CloseReason::Completed),
    );
    like!(wrong, fx, on, "take.json", |i, _o| i.take("c", "v"), plain);
    like!(wrong, fx, on, "who.json", |i, o| i.me(o.session), plain);
    like!(
        wrong,
        fx,
        on,
        "who.factory.json",
        |i, o| i.access(o),
        granted
    );
    like!(wrong, fx, on, "tickets.json", |i, o| i.tickets(o), plain);
    like!(
        wrong,
        fx,
        on,
        "releases.json",
        |i, o| i.releases(o),
        boarded
    );
    like!(
        wrong,
        fx,
        on,
        "ticket.json",
        |i, o| i.ticket(o, 431),
        viewed
    );
    like!(
        wrong,
        fx,
        on,
        "ticket.missing.json",
        |i, o| i.ticket(o, 99999),
        viewed
    );
    like!(wrong, fx, on, "plan.json", |i, o| i.plan(o), plain);
    like!(
        wrong,
        fx,
        on,
        "apply.stale.json",
        |i, o| i.apply(o, &stale),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "comment.ask.json",
        |i, o| i.comment(o, 435, &merge),
        commented
    );
    like!(
        wrong,
        fx,
        on,
        "comment.json",
        |i, o| i.comment(o, 432, &fine),
        commented
    );
    like!(
        wrong,
        fx,
        on,
        "text.json",
        |i, o| i.add_point(o, 444, "An empty list says what to do next."),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "text.frozen.json",
        |i, o| i.add_point(o, 428, "The scope step says what is left out."),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "change.json",
        |i, o| i.change(o, 443, &change),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "act.close.json",
        |i, o| i.close(o, 424, &not_planned),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "act.close.refused.json",
        |i, o| i.close(o, 440, &completed),
        plain
    );
    // An answer to #418's question (D26): by its word, as the person; as
    // another; and a word the question does not offer.
    like!(
        wrong,
        fx,
        on,
        "act.answer.recorded.json",
        |i, o| i.press(o, 418, &recorded),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "act.answer.not-yours.json",
        |i, o| i.press(o, 418, &not_yours),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "act.answer.nothing-waits.json",
        |i, o| i.press(o, 418, &nothing_waits),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "signout.json",
        |i, o| i.sign_out(o.session),
        plain
    );
    // The fixture's tickets read as industry's do, every one.
    let (Ok(Board::Read(board)), Ok(tickets)) = (fx.releases(on).await, fx.tickets(on).await)
    else {
        panic!("the fixture's board and tickets read");
    };
    let (list, _) = decide::tickets::tickets_from(&tickets, &Places::from_releases(&board.read));
    assert_eq!(list.len(), tickets.tickets.len());
    assert!(
        list.iter()
            .filter(|t| !t.is_epic)
            .all(|t| t.release.is_some()),
        "every ticket has its release"
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The fixture's factory kept by labels alone (D25) answers in industry's
/// shapes too: its tickets and a ticket's view as industry's, no releases
/// as industry's 404, and a press refused as industry refuses one. Industry
/// records no sample of such a factory yet, so the values are checked in
/// tests/it/fixture.rs and the shapes here.
#[tokio::test]
async fn the_fixture_kept_by_labels_alone_answers_in_industrys_shapes() {
    let world = Arc::new(FixtureWorld::new());
    world.reset(
        obeya::fixture::Sample {
            unplanned: false,
            presses: true,
            changes: true,
            managed: false,
            rolling: obeya::fixture::Rolling::Off,
            plugins: obeya::fixture::Plugins::None,
            blueprint: obeya::fixture::Blueprint::Off,
            left_out: false,
        },
        0,
    );
    let fx = &FixtureIndustry(Arc::clone(&world));
    let on = On {
        session: "fixture",
        factory: obeya::fixture::FACTORY,
    };
    let retry = Press::AsCame {
        kind: PressKind::Retry,
        act: AsCame::of(json!({"kind": "retry"})),
    };
    let completed = Close {
        reason: CloseReason::Completed,
        of: None,
        note: None,
    };
    let mut wrong = Vec::new();
    like!(wrong, fx, on, "tickets.json", |i, o| i.tickets(o), plain);
    like!(
        wrong,
        fx,
        on,
        "ticket.json",
        |i, o| i.ticket(o, 431),
        viewed
    );
    like!(
        wrong,
        fx,
        on,
        "releases.unplanned.json",
        |i, o| i.releases(o),
        boarded
    );
    like!(
        wrong,
        fx,
        on,
        "act.refused.json",
        |i, o| i.press(o, 431, &retry),
        plain
    );
    like!(
        wrong,
        fx,
        on,
        "act.refused.json",
        |i, o| i.close(o, 455, &completed),
        plain
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ------------------------------------------------ the port's named methods

/// The person and the factory every named method below is asked as.
const ON: On<'static> = On {
    session: "s3ss10n-of-the-person",
    factory: FACTORY,
};

/// Industry answering `status` and `body` to every call, and what it heard.
async fn answering(status: u16, body: &[u8], sse: bool) -> (HttpIndustry, Heard) {
    let heard: Heard = Arc::default();
    let plays = Plays::One {
        status,
        body: Bytes::copy_from_slice(body),
        sse,
    };
    let base = serve(Arc::clone(&heard), plays).await;
    let i = HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap();
    (i, heard)
}

/// Industry answering `status` and `body` to every call, as the tests of
/// other modules ask it.
pub(crate) async fn saying(status: u16, body: &[u8]) -> HttpIndustry {
    answering(status, body, false).await.0
}

/// Industry answering every call with sample `name`.
async fn playing(name: &str) -> HttpIndustry {
    let (status, b) = sample(name);
    answering(status, b.to_string().as_bytes(), false).await.0
}

/// The refusal in `r`, or a panic that says what came instead.
fn refusal<T: std::fmt::Debug>(r: Result<T, Fail>) -> Refusal {
    match r {
        Err(Fail::Refused(f)) => f,
        other => panic!("not a refusal: {other:?}"),
    }
}

fn why<T: std::fmt::Debug>(r: Result<T, Fail>) -> Why {
    refusal(r).why
}

/// The sentence of sample `name`.
fn said_in(name: &str) -> Option<String> {
    sample(name).1["title"].as_str().map(str::to_owned)
}

fn start() -> Press {
    Press::AsCame {
        kind: PressKind::Start,
        act: AsCame::of(json!({"kind": "start"})),
    }
}

fn not_planned() -> Close {
    Close {
        reason: CloseReason::NotPlanned,
        of: None,
        note: None,
    }
}

#[test]
fn the_asks_words_are_decides() {
    assert_eq!(PressKind::ALL.map(PressKind::word), PressKind::WORDS);
    for w in PressKind::WORDS {
        assert_eq!(PressKind::of(w).map(PressKind::word), Some(w));
        assert!(!PressKind::gone(w), "{w}");
    }
    // A press that left is known by its word and is no press (D53).
    assert!(PressKind::gone("refine") && PressKind::of("refine").is_none());
    assert!(!PressKind::gone("nudge") && !PressKind::gone("close"));
    assert_eq!(CloseReason::ALL.map(CloseReason::word), CloseReason::WORDS);
    for w in CloseReason::WORDS {
        assert_eq!(CloseReason::of(w).map(CloseReason::word), Some(w));
    }
    for w in ["current", "next", "backlog"] {
        assert_eq!(Slot::of(w).map(Slot::word), Some(w));
    }
    for w in ["minor", "patch"] {
        assert_eq!(ReleaseKind::of(w).map(ReleaseKind::word), Some(w));
    }
    // An answer's word, written back exactly as industry lists it (D26).
    for w in ["option:1", "option:2", "option:12", "update", "end"] {
        assert_eq!(Choice::of(w).map(Choice::word).as_deref(), Some(w));
    }
    for w in [
        "option:0",
        "option:01",
        "option:",
        "option:x",
        "option:-1",
        "Option:1",
        "retry",
        "retry-text",
        "park",
        "Update this issue",
        "",
    ] {
        assert_eq!(Choice::of(w), None, "{w}");
    }
    for w in ["", "live", "Next", "major", "close", "withdraw"] {
        assert!(Slot::of(w).is_none() && ReleaseKind::of(w).is_none(), "{w}");
        assert!(
            PressKind::of(w).is_none() && CloseReason::of(w).is_none(),
            "{w}"
        );
    }
}

#[test]
fn a_refusal_as_the_fakes_play_it() {
    let r = Refusal::new(
        Why::Conflict,
        Some("The releases changed since the plan was made."),
    );
    assert_eq!(r.to_string(), "was refused (Conflict)");
    assert_eq!(
        r.said.as_deref(),
        Some("The releases changed since the plan was made.")
    );
    assert_eq!(
        r.sentence_or("That is not allowed."),
        "The releases changed since the plan was made."
    );
    let r = Refusal::new(Why::Failed, None);
    assert_eq!(r.to_string(), "was refused (Failed)");
    assert_eq!(
        Refusal::new(Why::Late, None).to_string(),
        "was refused (Late)"
    );
    assert_eq!(
        r.sentence_or("That is not allowed."),
        "That is not allowed."
    );
    assert_eq!(Fail::from(Down::SignIn), Fail::Down(Down::SignIn));
}

/// The logbook kinds Obeya names, as industry writes them, so a renamed
/// word fails here.
#[test]
fn the_logbook_kinds_are_industrys_words() {
    assert_eq!(
        [
            EntryKind::Opened,
            EntryKind::Closed,
            EntryKind::Reopened,
            EntryKind::Question
        ]
        .map(EntryKind::word),
        ["opened", "closed", "reopened", "question"]
    );
}

/// Each named method on industry's own answers, over HTTP: what each reads
/// as, and each route's own answers beside the status table.
#[tokio::test]
async fn each_named_method_reads_industrys_samples() {
    let t = playing("take.json").await.take("c", "v").await.unwrap();
    assert!(!t.session.is_empty());
    let r = playing("take.refused.json").await.take("c", "v").await;
    assert_eq!(why(r), Why::Denied);

    assert_eq!(
        playing("who.json").await.me("s").await.unwrap().login,
        "jules"
    );
    for (name, d) in [
        ("error.session.json", Down::SignIn),
        // Obeya's own key refused: signing in again would not mend it.
        ("error.key.json", Down::Unreachable),
    ] {
        assert_eq!(
            playing(name).await.me("s").await,
            Err(Fail::Down(d)),
            "{name}"
        );
        assert_eq!(
            playing(name).await.tickets(ON).await,
            Err(Fail::Down(d)),
            "{name}"
        );
    }
    assert!(
        playing("signout.json")
            .await
            .sign_out("s")
            .await
            .unwrap()
            .signed_out
    );

    match playing("who.factory.json").await.access(ON).await {
        Ok(Access::Granted(st)) => assert!(st.can_read && st.can_file && st.allowed),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        playing("who.not-on.json").await.access(ON).await,
        Ok(Access::NotServed)
    );
    // The reader rule: who?factory= is no factory's route, so its 403 is
    // the person hidden from the factory, never a standing to forget.
    assert_eq!(
        playing("error.reader.json").await.access(ON).await,
        Ok(Access::Hidden)
    );

    let list = playing("tickets.json").await.tickets(ON).await.unwrap();
    assert_eq!((list.factory.as_str(), list.tickets.len()), (FACTORY, 6));
    let list = playing("tickets.unread.json")
        .await
        .tickets(ON)
        .await
        .unwrap();
    assert!(list.tickets.is_empty() && list.generated_at.is_none());
    let r = playing("error.reader.json").await.tickets(ON).await;
    assert_eq!(r, Err(Fail::Down(Down::NotReader)));
    let r = playing("error.not-on.json").await.tickets(ON).await;
    let r = refusal(r);
    assert_eq!(
        (r.why, r.said),
        (Why::Missing, said_in("error.not-on.json"))
    );

    for name in [
        "releases.json",
        "releases.prepared.json",
        "releases.rolling.json",
        "releases.unread.json",
    ] {
        let Ok(Board::Read(a)) = playing(name).await.releases(ON).await else {
            panic!("{name} is a board");
        };
        assert_eq!(
            a.doc.fields().json(),
            body(name).to_string(),
            "{name}: the document whole"
        );
        let unread = matches!(a.read, ReleasesAnswer::Unread(_));
        assert_eq!(unread, name == "releases.unread.json", "{name}");
    }

    for (name, n) in [
        ("ticket.json", 431),
        ("ticket.running.json", 406),
        ("ticket.ready.json", 433),
    ] {
        let t = playing(name).await.ticket(ON, n).await.unwrap();
        assert_eq!(t.doc.fields().json(), body(name).to_string(), "{name}");
        assert_eq!(t.view.as_ref().map(|v| v.issue), Some(n), "{name}");
        assert_eq!(t.read().unwrap().read.issue, n, "{name}");
    }
    let r = playing("ticket.missing.json").await.ticket(ON, 999).await;
    assert_eq!(why(r), Why::Missing);

    let c = playing("session.json")
        .await
        .console(ON, 406, None)
        .await
        .unwrap();
    let Console::Piece(p) = c else {
        panic!("a piece: {c:?}")
    };
    assert_eq!(
        (p.run.as_str(), p.offset, p.next, p.size),
        ("work-406-2", 0, 212, Some(212))
    );
    assert!(decide::console::session_piece(&Console::Piece(p)).is_some());

    let a = playing("plan.json").await.plan(ON).await.unwrap();
    assert_eq!(
        (a.read.moved, a.doc.fields().json()),
        (1, body("plan.json").to_string())
    );
    let apply = ApplyAsk {
        basis: AsCame::of(json!("b-1")),
    };
    assert!(
        playing("apply.json")
            .await
            .apply(ON, &apply)
            .await
            .unwrap()
            .read
            .ok
    );
    let r = refusal(playing("apply.stale.json").await.apply(ON, &apply).await);
    assert_eq!(
        (r.why, r.said),
        (Why::Conflict, said_in("apply.stale.json"))
    );
    let to = MoveAsk {
        pin: AsCame::of(json!({"issue": 431})),
        to: Place::Slot(Slot::Next),
        at: None,
        basis: None,
    };
    let a = playing("move.json").await.move_unit(ON, &to).await.unwrap();
    assert!(a.read.ok && a.read.said.starts_with("#431"));

    let a = playing("prepare.json")
        .await
        .prepare(ON, ReleaseKind::Minor)
        .await;
    assert!(a.unwrap().read.ok);
    let a = playing("release.json")
        .await
        .release(ON, ReleaseKind::Minor)
        .await;
    assert!(a.unwrap().read.ok);
    for name in [
        "prepare.refused.json",
        "release.refused.json",
        "release.gained.json",
    ] {
        let i = playing(name).await;
        for r in [
            i.prepare(ON, ReleaseKind::Patch).await,
            i.release(ON, ReleaseKind::Patch).await,
        ] {
            let r = refusal(r);
            assert_eq!((r.why, r.said), (Why::Conflict, said_in(name)), "{name}");
        }
    }

    let a = playing("act.json")
        .await
        .press(ON, 432, &start())
        .await
        .unwrap();
    assert_eq!(
        (a.read.issue, a.doc.fields().json()),
        (432, body("act.json").to_string())
    );
    let r = refusal(
        playing("act.refused.json")
            .await
            .press(ON, 406, &start())
            .await,
    );
    assert_eq!(
        (r.why, r.said),
        (Why::Conflict, said_in("act.refused.json"))
    );
    // An answer (D26): the view after it, its answer waiting by its word
    // and read back as the question's label; in words too.
    let ask = Press::Answer(AnswerAsk {
        choice: Choice::Option(1),
        by: "jules".to_owned(),
    });
    // An answer in words waits by no word of the question's, so it has no
    // label (Obeya sends none yet).
    for (name, label) in [
        ("act.answer.recorded.json", Some("Adopt all")),
        ("act.answer.words.json", None),
    ] {
        let a = playing(name).await.press(ON, 434, &ask).await.unwrap();
        assert_eq!(a.doc.fields().json(), body(name).to_string(), "{name}");
        let w = a.read.waiting().unwrap();
        assert_eq!(
            (w.kind, w.label, w.stale),
            (PressKind::Answer, label, false),
            "{name}"
        );
        assert_eq!(
            a.read
                .question
                .as_ref()
                .unwrap()
                .choice_of(decide::blueprint::END_SESSION),
            Some(Choice::End)
        );
    }
    for (name, why) in [
        ("act.answer.not-allowed.json", Why::Conflict),
        ("act.answer.not-yours.json", Why::Forbidden),
        ("act.answer.nothing-waits.json", Why::Conflict),
    ] {
        let r = refusal(playing(name).await.press(ON, 434, &ask).await);
        assert_eq!((r.why, r.said), (why, said_in(name)), "{name}");
    }
    // A stopped ticket's view reads; its stop's answers are not Obeya's yet.
    let v = playing("ticket.stopped.json")
        .await
        .ticket(ON, 435)
        .await
        .unwrap()
        .read()
        .unwrap();
    assert!(v.read.question.is_none());
    // A withdraw's answer is not the view a press answers: unreadable.
    let r = playing("withdraw.json")
        .await
        .press(ON, 432, &start())
        .await;
    assert_eq!(r, Err(Fail::Unreadable));

    let c = playing("act.close.json")
        .await
        .close(ON, 433, &not_planned())
        .await
        .unwrap();
    assert_eq!(
        c.said,
        "#433 is closed as not planned. Its pull request #512 stays open."
    );
    assert!(c.view.doc.fields().get("said").is_none());
    let mut want = body("act.close.json");
    want.as_object_mut().unwrap().remove("said");
    assert_eq!(c.view.doc.fields().json(), want.to_string());
    // A close answered with the view alone, as any other press, is
    // unreadable: industry 2.0 always says its sentence.
    let c = playing("ticket.json")
        .await
        .close(ON, 431, &not_planned())
        .await;
    assert_eq!(c, Err(Fail::Unreadable));
    let r = playing("act.close.refused.json")
        .await
        .close(ON, 406, &not_planned())
        .await;
    let r = refusal(r);
    assert_eq!(
        (r.why, r.said),
        (Why::Conflict, said_in("act.close.refused.json"))
    );

    let t = playing("text.json")
        .await
        .add_point(ON, 432, "A point.")
        .await
        .unwrap();
    assert!(t.ok && !t.url.is_empty());
    let r = refusal(
        playing("text.frozen.json")
            .await
            .add_point(ON, 433, "A point.")
            .await,
    );
    assert_eq!(
        (r.why, r.said),
        (Why::Conflict, said_in("text.frozen.json"))
    );

    let ask = ChangeAsk {
        title: "A title".to_owned(),
        body: "A text.".to_owned(),
    };
    assert!(
        playing("change.json")
            .await
            .change(ON, 432, &ask)
            .await
            .unwrap()
            .changed
    );

    let ask = CommentAsk {
        text: "A comment.".to_owned(),
        answers_ask: false,
        key: None,
    };
    let c = playing("comment.json")
        .await
        .comment(ON, 432, &ask)
        .await
        .unwrap();
    assert!(
        matches!(c, Comment::Posted(ref p) if !p.url.is_empty()),
        "{c:?}"
    );
    let c = playing("comment.ask.json")
        .await
        .comment(ON, 431, &ask)
        .await
        .unwrap();
    let Comment::AskWaits(w) = c else {
        panic!("the millwright's ask: {c:?}")
    };
    assert_eq!(w.ask.question, "Per account or per address?");

    let ask = FileAsk {
        draft: "o0123abcdc1".to_owned(),
        kind: "idea".to_owned(),
        title: "A title".to_owned(),
        body: "A text.".to_owned(),
        epic: None,
        subs: Vec::new(),
    };
    let f = playing("file.json").await.file(ON, &ask).await.unwrap();
    assert_eq!((f.subs.len(), f.epic), (2, Some(f.number)));
    let f = playing("file.problem.json")
        .await
        .file(ON, &ask)
        .await
        .unwrap();
    assert_eq!((f.subs.len(), f.epic), (0, None));

    let k = playing("skills.json").await.skills(ON).await.unwrap();
    assert!(decide::skills::skills_hold(&k));
    // A 404 is a refusal like any other, in industry's words.
    let r = playing("skills.missing.json").await.skills(ON).await;
    assert_eq!(why(r), Why::Missing);
}

/// The stream of hints, framed by the adapter and read by the decoders: the
/// same hints whether read over HTTP or one event at a time.
#[tokio::test]
async fn the_hints_are_obeyas_kinds() {
    let sse = text("events.sse");
    let (i, heard) = answering(200, sse.as_bytes(), true).await;
    let mut rx = i.hints(ON).await.unwrap();
    let mut over_http = Vec::new();
    while let Some(h) = rx.recv().await {
        over_http.push(h);
    }
    let one_by_one: Vec<Hint> = sse
        .split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .map(|b| read::hint(format!("{b}\n\n").as_bytes()).expect("an event"))
        .collect();
    assert_eq!(over_http, one_by_one);
    assert!(
        matches!(
            over_http.as_slice(),
            [
                Hint::Queue,
                Hint::Ticket(432),
                Hint::Queue,
                Hint::Tickets,
                Hint::Releases,
                Hint::Refill(r),
                Hint::SignedOut,
            ] if r.tickets == [432] && r.release.starts_with("0.11 ")
        ),
        "{over_http:?}"
    );
    let a = heard.lock().unwrap()[0].clone();
    assert_eq!(
        (a.method.as_str(), a.path.as_str()),
        ("GET", "/annex/obeya/f/acme-web/events")
    );
    assert!(a.keyed && a.session && a.body.is_empty());
    // A comment is no hint; a kind Obeya does not act on, `chat` among
    // them, is passed on as one it passes over. A ticket event whose data
    // does not read still re-reads the list, as `Tickets`: the event said
    // something changed, and no ticket number is claimed that Obeya could
    // not read (F7). A refill whose data does not read is no hint: a
    // release it guessed is worth nothing, unlike a list re-read (A6,
    // OB-46).
    assert_eq!(read::hint(b": keep\n\n"), None);
    assert_eq!(
        read::hint(b"event: chat\ndata: {\"issue\": 431}\n\n"),
        Some(Hint::Other)
    );
    assert_eq!(
        read::hint(b"event: ticket\ndata: not json\n\n"),
        Some(Hint::Tickets)
    );
    assert_eq!(
        read::hint(b"event: ticket\ndata: {}\n\n"),
        Some(Hint::Tickets)
    );
    assert_eq!(read::hint(b"event: refill\ndata: {}\n\n"), None);
}

/// A call reaches industry's annex door and names the annex beside its
/// key, read off the wire as industry's door reads the request head: the
/// path under `/annex/obeya/`, `x-industry-annex: obeya`, the key in
/// `x-industry-annex-key`, and no `x-industry-obeya` at all.
#[tokio::test]
async fn a_call_reaches_the_annex_door_with_the_name_and_the_key() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let heard = tokio::spawn(async move {
        let (mut conn, _) = listener.accept().await.unwrap();
        let mut head = Vec::new();
        let mut chunk = [0u8; 4096];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = conn.read(&mut chunk).await.unwrap();
            assert!(n > 0, "the head ended early");
            head.extend_from_slice(&chunk[..n]);
        }
        let body = body("who.json").to_string();
        let answer = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
             {APIS_HEADER}: {APIS_SERVED}\r\n\
             content-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        conn.write_all(answer.as_bytes()).await.unwrap();
        String::from_utf8(head).unwrap().to_ascii_lowercase()
    });
    let i = HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap();
    let me = i.me(ON.session).await;
    let head = heard.await.unwrap();
    assert!(
        head.starts_with(&format!("get {DOOR}who http/1.1\r\n")),
        "{head}"
    );
    assert!(
        head.contains(&format!("\r\n{NAME_HEADER}: obeya\r\n")),
        "{head}"
    );
    assert!(
        head.contains(&format!("\r\n{KEY_HEADER}: {KEY}\r\n")),
        "{head}"
    );
    assert!(!head.contains(KEY_HEADER_20), "{head}");
    assert_eq!(me.map(|m| m.login), Ok("jules".to_owned()));
}

/// What each named method sends is what its caller sends today, byte for
/// byte: method, path and query, `Host`, the key, the session, the content
/// type and the body. Each `json!` below is copied from its caller at the
/// fork (web/api.rs, web/chat.rs, decide::closing::close_request), with the inputs
/// the page or the helper gives it.
#[tokio::test]
async fn each_named_method_sends_todays_bytes() {
    let (i, heard) = answering(
        404,
        br#"{"error":"There is nothing here by that name."}"#,
        false,
    )
    .await;
    let mut want: Vec<(&str, String, bool, Option<Value>)> = Vec::new();
    let f = |rest: &str| format!("{DOOR}f/{FACTORY}/{rest}");

    let (code, verifier) = ("c0de", "v3r1f1er");
    let _ = i.take(code, verifier).await;
    want.push((
        "POST",
        format!("{DOOR}take"),
        false,
        Some(json!({"code": code, "verifier": verifier})),
    ));
    let _ = i.me(ON.session).await;
    want.push(("GET", format!("{DOOR}who"), true, None));
    let _ = i.sign_out(ON.session).await;
    want.push(("POST", format!("{DOOR}signout"), true, Some(json!({}))));
    let _ = i.access(ON).await;
    want.push(("GET", format!("{DOOR}who?factory={FACTORY}"), true, None));

    let _ = i.tickets(ON).await;
    want.push(("GET", f("tickets"), true, None));
    let _ = i.releases(ON).await;
    want.push(("GET", f("releases"), true, None));
    let _ = i.ticket(ON, 431).await;
    want.push(("GET", f("ticket/431"), true, None));
    let _ = i.console(ON, 406, Some(212)).await;
    want.push(("GET", f("ticket/406/session?offset=212"), true, None));
    let _ = i.console(ON, 406, None).await;
    want.push(("GET", f("ticket/406/session"), true, None));
    let _ = i.flow(ON, 431).await;
    want.push(("GET", f("ticket/431/debug"), true, None));
    let _ = i.may_report(ON).await;
    want.push(("GET", f("report"), true, None));
    let _ = i.skills(ON).await;
    want.push(("GET", f("skills"), true, None));
    let _ = i.hints(ON).await;
    want.push(("GET", f("events"), true, None));

    let _ = i.plan(ON).await;
    want.push(("POST", f("releases/plan"), true, Some(json!({}))));
    // web/api.rs, releases/apply: the page's basis as it came.
    for body in [json!({"basis": "b-1"}), json!({}), json!({"basis": 7})] {
        let _ = i
            .apply(
                ON,
                &ApplyAsk {
                    basis: AsCame::of(body["basis"].clone()),
                },
            )
            .await;
        want.push((
            "POST",
            f("releases/apply"),
            true,
            Some(json!({"basis": body["basis"]})),
        ));
    }
    // web/api.rs, releases/move: at and basis only when given.
    for body in [
        json!({"pin": {"issue": 431}, "to": "next", "at": 2, "basis": "b-1"}),
        json!({"pin": {"epic": 405}, "to": "backlog"}),
        json!({"pin": {"issue": 432, "x": [1.5]}, "to": "current", "at": "2", "basis": 3}),
    ] {
        let to = body["to"].as_str().unwrap_or("");
        let ask = MoveAsk {
            pin: AsCame::of(body["pin"].clone()),
            to: Place::Slot(Slot::of(to).unwrap()),
            at: body["at"].as_u64(),
            basis: body["basis"].as_str().map(str::to_owned),
        };
        let _ = i.move_unit(ON, &ask).await;
        let mut today = json!({"pin": body["pin"], "to": to});
        if let Some(at) = body["at"].as_u64() {
            today["at"] = json!(at);
        }
        if let Some(b) = body["basis"].as_str() {
            today["basis"] = json!(b);
        }
        want.push(("POST", f("releases/move"), true, Some(today)));
    }
    // web/chat.rs, choose: the stored offer's pin and release, as they came.
    let (pin, to) = (obeya_port::store::Pin::Epic(405), "next".to_owned());
    let ask = MoveAsk {
        pin: AsCame::of(json!(pin)),
        to: Place::AsCame(AsCame::of(json!(to))),
        at: None,
        basis: None,
    };
    let _ = i.move_unit(ON, &ask).await;
    want.push((
        "POST",
        f("releases/move"),
        true,
        Some(json!({"pin": pin, "to": to})),
    ));
    for (kind, rest) in [
        (ReleaseKind::Minor, "prepare"),
        (ReleaseKind::Patch, "release"),
    ] {
        if rest == "prepare" {
            let _ = i.prepare(ON, kind).await;
        } else {
            let _ = i.release(ON, kind).await;
        }
        let kind = kind.word();
        want.push((
            "POST",
            f(&format!("releases/{rest}")),
            true,
            Some(json!({"kind": kind})),
        ));
    }

    // web/chat.rs, press_sent: a reply carries the person's words alone;
    // any other press goes as it came, the helper's offer as stored.
    let text = "Per account, please.";
    let _ = i
        .press(
            ON,
            434,
            &Press::Reply {
                text: text.to_owned(),
            },
        )
        .await;
    want.push((
        "POST",
        f("ticket/434/act"),
        true,
        Some(json!({"kind": "reply", "text": text})),
    ));
    let page = json!({"kind": "hold", "reason": "Waits on the design.", "extra": [1, 2.5, null]});
    let press = Press::AsCame {
        kind: PressKind::Hold,
        act: AsCame::of(page.clone()),
    };
    let _ = i.press(ON, 431, &press).await;
    want.push(("POST", f("ticket/431/act"), true, Some(page.clone())));
    let mut offer = Act::of("answer");
    offer.choice = Some("Per account".to_owned());
    let press = Press::AsCame {
        kind: PressKind::Answer,
        act: AsCame::of(json!(offer)),
    };
    let _ = i.press(ON, 431, &press).await;
    want.push(("POST", f("ticket/431/act"), true, Some(json!(offer))));
    // An answer to a question (D26), new with industry 2.0: the issue, the
    // choice's word and who answers, as industry's contract writes it.
    for (choice, word) in [
        (Choice::Option(2), "option:2"),
        (Choice::Update, "update"),
        (Choice::End, "end"),
    ] {
        let ask = AnswerAsk {
            choice,
            by: "jules".to_owned(),
        };
        let _ = i.press(ON, 434, &Press::Answer(ask)).await;
        want.push((
            "POST",
            f("ticket/434/act"),
            true,
            Some(json!({"issue": 434, "choice": word, "by": "jules"})),
        ));
    }
    // decide::closing::close_request, its checked request, and the bytes it sent
    // at the fork.
    for (asked, close, today) in [
        (
            closing::Asked {
                reason: Some("duplicate"),
                note: Field::Is("  Same as #431. "),
                of: Field::Is(431),
            },
            Close {
                reason: CloseReason::Duplicate,
                of: Some(431),
                note: Some("Same as #431.".to_owned()),
            },
            json!({"kind": "close", "reason": "duplicate", "of": 431, "note": "Same as #431."}),
        ),
        (
            closing::Asked {
                reason: Some("not_planned"),
                note: Field::Missing,
                of: Field::Missing,
            },
            not_planned(),
            json!({"kind": "close", "reason": "not_planned"}),
        ),
        (
            closing::Asked {
                reason: Some("completed"),
                note: Field::Is("Done in #512."),
                of: Field::Missing,
            },
            Close {
                reason: CloseReason::Completed,
                of: None,
                note: Some("Done in #512.".to_owned()),
            },
            json!({"kind": "close", "reason": "completed", "note": "Done in #512."}),
        ),
    ] {
        assert_eq!(closing::close_request(433, &asked), Ok(close.clone()));
        let _ = i.close(ON, 433, &close).await;
        want.push(("POST", f("ticket/433/act"), true, Some(today)));
    }
    // web/chat.rs, add_text and change_text.
    let point = "A point for the text.";
    let _ = i.add_point(ON, 432, point).await;
    want.push((
        "POST",
        f("ticket/432/text"),
        true,
        Some(json!({"append": point})),
    ));
    let (title, body) = ("A title", "A text,\non two lines.");
    let ask = ChangeAsk {
        title: title.to_owned(),
        body: body.to_owned(),
    };
    let _ = i.change(ON, 432, &ask).await;
    want.push((
        "POST",
        f("ticket/432/change"),
        true,
        Some(json!({"title": title, "body": body})),
    ));
    // web/api.rs, comment and remove with log.
    for body in [
        json!({"answers_ask": true}),
        json!({}),
        json!({"answers_ask": "true"}),
    ] {
        let text = "A comment.";
        let ask = CommentAsk {
            text: text.to_owned(),
            answers_ask: body["answers_ask"] == json!(true),
            key: None,
        };
        let _ = i.comment(ON, 432, &ask).await;
        let today = json!({"text": text, "answers_ask": body["answers_ask"] == json!(true)});
        want.push(("POST", f("ticket/432/comment"), true, Some(today)));
    }
    // web/api/chats.rs, remove with log: the removal's key beside the text.
    let ask = CommentAsk {
        text: "A comment.".to_owned(),
        answers_ask: false,
        key: Some("chat-removal c1".to_owned()),
    };
    let _ = i.comment(ON, 432, &ask).await;
    want.push((
        "POST",
        f("ticket/432/comment"),
        true,
        Some(json!({"text": "A comment.", "answers_ask": false, "key": "chat-removal c1"})),
    ));
    // web/api.rs, file: the draft, its kept sub-tickets, and its epic or null.
    for (epic, subs) in [
        (Some(405), vec![("A part", "Its text."), ("Another", "")]),
        (None, vec![]),
    ] {
        let ask = FileAsk {
            draft: "o0123abcdc1".to_owned(),
            kind: "idea".to_owned(),
            title: "A title".to_owned(),
            body: "A text.".to_owned(),
            epic,
            subs: subs
                .iter()
                .map(|(t, b)| SubAsk {
                    title: (*t).to_owned(),
                    body: (*b).to_owned(),
                })
                .collect(),
        };
        let _ = i.file(ON, &ask).await;
        let subs: Vec<Value> = subs
            .iter()
            .map(|(t, b)| json!({"title": t, "body": b}))
            .collect();
        let today = json!({
            "draft": "o0123abcdc1",
            "kind": "idea", "title": "A title", "body": "A text.", "epic": epic, "subs": subs,
        });
        want.push(("POST", f("file"), true, Some(today)));
    }
    // web/api.rs, report: each part masked already.
    let ask = ReportAsk {
        title: "The board is empty".to_owned(),
        expected: "The releases.".to_owned(),
        instead: "Nothing.".to_owned(),
        body: "# Debug output\n".to_owned(),
    };
    let _ = i.report(ON, &ask).await;
    let today = json!({"title": ask.title, "expected": ask.expected, "instead": ask.instead, "body": ask.body});
    want.push(("POST", f("report"), true, Some(today)));

    let heard = heard.lock().unwrap().clone();
    assert_eq!(heard.len(), want.len(), "one call each");
    for (a, (method, path, session, body)) in heard.iter().zip(&want) {
        let at = format!("{method} {path}");
        assert_eq!((a.method.as_str(), &a.path), (*method, path), "{at}");
        assert_eq!(a.host, "industry.example.org", "{at}");
        assert!(a.keyed, "{at} carries the key");
        assert_eq!(a.session, *session, "{at}: a session");
        match body {
            // The raw bytes, so the keys' order is today's too.
            Some(b) => {
                assert_eq!(String::from_utf8_lossy(&a.body), b.to_string(), "{at}");
                assert_eq!(
                    &serde_json::from_slice::<Value>(&a.body).unwrap(),
                    b,
                    "{at}"
                );
                assert_eq!(a.content_type.as_deref(), Some("application/json"), "{at}");
            }
            None => {
                assert!(a.body.is_empty(), "{at} sends no body");
                assert_eq!(a.content_type, None, "{at}");
            }
        }
    }
    in_obeyas_record(&heard);
}

/// The lines of industry's record of `api` at the version this Obeya
/// needs (`NEEDS`), as `refresh.sh` copied it from industry.
fn record_at_needs(api: &str) -> BTreeSet<String> {
    let (_, version) = industry::needs::NEEDS
        .iter()
        .find(|(name, _)| *name == api)
        .unwrap_or_else(|| panic!("this Obeya needs no {api}"));
    text(&format!("api-versions/{api}/{version}.txt"))
        .lines()
        .map(str::to_owned)
        .collect()
}

/// A route as industry's record writes it: no query, the factory as
/// `<factory>` and a ticket's number as `<n>`.
fn as_recorded(path: &str) -> String {
    let path = path.split('?').next().unwrap_or("");
    let mut out = Vec::new();
    let mut after_f = false;
    for part in path.split('/') {
        out.push(if after_f {
            "<factory>"
        } else if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
            "<n>"
        } else {
            part
        });
        after_f = part == "f";
    }
    out.join("/")
}

/// Each route the calls in `heard` asked, and each industry header they
/// carried, beside the one each answer says the served versions in, is in
/// industry's record of its obeya API at the version this Obeya needs. A
/// call to a route or a header that industry added in a later minor turns
/// this red until `NEEDS` moves with it.
fn in_obeyas_record(heard: &[Asked]) {
    let record = record_at_needs("obeya");
    let mut asked: BTreeSet<String> = heard
        .iter()
        .map(|a| format!("route {} {}", a.method, as_recorded(&a.path)))
        .collect();
    asked.extend(
        heard
            .iter()
            .flat_map(|a| a.industry_headers.iter())
            .chain([&APIS_HEADER.to_owned()])
            .map(|h| format!("header {h}")),
    );
    let missing: Vec<&String> = asked.iter().filter(|l| !record.contains(*l)).collect();
    assert!(missing.is_empty(), "not in industry's record: {missing:?}");
    assert!(asked.len() >= 20, "every method was asked: {asked:?}");
}

/// The records `refresh.sh` copied are industry's own: one for each API
/// this Obeya needs at the version it needs it, the headers Obeya names in
/// the obeya record, and the gateway's route and key header in the gateway
/// record. Industry, at the commit the samples come from, serves the
/// newest record of each API, and that fits what this Obeya needs. The
/// config industry writes says versions that each have their record here;
/// industry writes its sample config with the APIs an earlier release
/// served, so the fit is held to the records, not to that sample.
#[test]
fn obeyas_needs_are_in_industrys_records() {
    let obeya = record_at_needs("obeya");
    for header in [
        NAME_HEADER,
        KEY_HEADER,
        industry::http::SESSION_HEADER,
        APIS_HEADER,
    ] {
        assert!(obeya.contains(&format!("header {header}")), "{header}");
    }
    let gateway = record_at_needs("gateway");
    for line in [
        "gateway-route ANY /<pool>/v1/<path>",
        "gateway-header authorization",
    ] {
        assert!(gateway.contains(line), "{line}");
    }
    let mut newest: BTreeMap<String, obeya_core::decide::apis::ApiVersion> = BTreeMap::new();
    for api in std::fs::read_dir(Path::new(DIR).join("api-versions")).unwrap() {
        let api = api.unwrap().path();
        let name = api.file_name().unwrap().to_str().unwrap().to_owned();
        for record in std::fs::read_dir(&api).unwrap() {
            let record = record.unwrap().path();
            let version = record
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap()
                .parse()
                .unwrap();
            let at = newest.entry(name.clone()).or_insert(version);
            *at = (*at).max(version);
        }
    }
    assert_eq!(
        obeya_core::decide::apis::fits(&newest, industry::needs::NEEDS),
        Ok(())
    );
    let c = json_of("config.json");
    let served: BTreeMap<String, obeya_core::decide::apis::ApiVersion> = c["industry_apis"]
        .as_object()
        .expect("industry writes industry_apis")
        .iter()
        .map(|(api, v)| (api.clone(), v.as_str().unwrap().parse().unwrap()))
        .collect();
    for (api, version) in &served {
        let record = Path::new(DIR).join(format!("api-versions/{api}/{version}.txt"));
        assert!(record.is_file(), "{}", record.display());
    }
}

/// Every yes of industry's samples, each with its method's decoder: the
/// decoder made to say only whether it read.
type Decode = fn(u16, &[u8]) -> Result<(), Fail>;

fn decoders() -> Vec<(&'static str, Decode)> {
    vec![
        ("take.json", |s, b| read::take(s, b).map(drop)),
        ("who.json", |s, b| read::me(s, b).map(drop)),
        ("signout.json", |s, b| read::sign_out(s, b).map(drop)),
        ("who.factory.json", |s, b| read::access(s, b).map(drop)),
        ("tickets.json", |s, b| read::tickets(s, b).map(drop)),
        ("releases.json", |s, b| read::releases(s, b).map(drop)),
        ("tickets.left-out.json", |s, b| {
            read::tickets(s, b).map(drop)
        }),
        ("releases.left-out.json", |s, b| {
            read::releases(s, b).map(drop)
        }),
        ("ticket.json", |s, b| read::ticket(s, b)?.read().map(drop)),
        ("session.json", |s, b| read::console(s, b).map(drop)),
        ("plan.json", |s, b| read::plan(s, b).map(drop)),
        ("apply.json", |s, b| read::apply(s, b).map(drop)),
        ("move.json", |s, b| read::move_unit(s, b).map(drop)),
        ("prepare.json", |s, b| read::release_pressed(s, b).map(drop)),
        ("release.json", |s, b| read::release_pressed(s, b).map(drop)),
        ("act.json", |s, b| read::press(s, b).map(drop)),
        ("act.close.json", |s, b| read::close(s, b).map(drop)),
        ("text.json", |s, b| read::add_point(s, b).map(drop)),
        ("change.json", |s, b| read::change(s, b).map(drop)),
        ("comment.json", |s, b| read::comment(s, b).map(drop)),
        ("file.json", |s, b| read::file(s, b).map(drop)),
        ("skills.json", |s, b| read::skills(s, b).map(drop)),
    ]
}

/// The fields of a view Obeya requires.
const VIEW_FIELDS: [&str; 12] = [
    "issue",
    "title",
    "url",
    "state",
    "lock",
    "question",
    "actions",
    "logbook",
    "text",
    "walk",
    "millwright",
    "pending",
];

/// Each field a yes's type requires, dropped in turn, makes the answer
/// unreadable, never an empty one; any other field may go.
#[test]
fn a_field_dropped_from_a_yes_is_unreadable_not_empty() {
    let required: BTreeMap<&str, Vec<&str>> = [
        ("take.json", vec!["session"]),
        ("who.json", vec!["login"]),
        ("signout.json", vec!["signed_out"]),
        (
            "who.factory.json",
            vec!["login", "can_read", "can_file", "visibility", "allowed"],
        ),
        (
            "tickets.json",
            vec!["factory", "managed", "generatedAt", "tickets"],
        ),
        ("releases.json", vec!["slots", "basis"]),
        // `left_out` is optional: without it, nothing was left out.
        (
            "tickets.left-out.json",
            vec!["factory", "managed", "generatedAt", "tickets"],
        ),
        ("releases.left-out.json", vec!["slots", "basis"]),
        ("ticket.json", VIEW_FIELDS.to_vec()),
        (
            "session.json",
            vec!["run", "live", "offset", "next", "size", "text"],
        ),
        ("plan.json", vec!["plan", "moved", "urgent"]),
        ("apply.json", vec!["ok", "said", "moved"]),
        ("move.json", vec!["ok", "said"]),
        ("prepare.json", vec!["ok", "said", "version", "pull"]),
        ("release.json", vec!["ok", "said", "version", "pull"]),
        ("act.json", VIEW_FIELDS.to_vec()),
        ("act.close.json", [&VIEW_FIELDS[..], &["said"]].concat()),
        ("text.json", vec!["ok", "url"]),
        ("change.json", vec!["number", "changed"]),
        ("comment.json", vec!["url"]),
        (
            "file.json",
            vec!["number", "url", "subs", "epic", "release"],
        ),
        ("skills.json", vec!["api", "chat", "skills"]),
    ]
    .into_iter()
    .collect();
    for (name, decode) in decoders() {
        let whole = body(name);
        assert_eq!(decode(200, whole.to_string().as_bytes()), Ok(()), "{name}");
        let mut unreadable = Vec::new();
        for key in whole.as_object().unwrap().keys() {
            let mut less = whole.clone();
            less.as_object_mut().unwrap().remove(key);
            match decode(200, less.to_string().as_bytes()) {
                Ok(()) => {}
                Err(Fail::Unreadable) => unreadable.push(key.as_str()),
                Err(other) => panic!("{name} without {key}: {other:?}"),
            }
        }
        let mut want = required[name].clone();
        want.sort_unstable();
        unreadable.sort_unstable();
        assert_eq!(unreadable, want, "{name}: the fields it requires");
        // Not JSON at all, or not an object, reads as nothing.
        for junk in [&b"not json"[..], b"[]", b"null"] {
            assert_eq!(decode(200, junk), Err(Fail::Unreadable), "{name}");
        }
    }
    // A piece of the console without its run is no piece; one with none is
    // that nothing has a console. A size that does not read makes the whole
    // console unreadable, never a piece with a silent none for its size
    // (A6, OB-46).
    assert!(read::console(200, br#"{"live": true}"#).is_err());
    assert_eq!(
        read::console(200, br#"{"run": null}"#),
        Ok(Console::NoRun(answers::NoRun { run: () }))
    );
    let mut s = body("session.json");
    s["size"] = json!("212");
    assert_eq!(
        read::console(200, s.to_string().as_bytes()),
        Err(Fail::Unreadable)
    );
    // A close's sentence is text, never anything else.
    let mut c = body("act.close.json");
    for said in [json!(7), Value::Null] {
        c["said"] = said;
        assert_eq!(
            read::close(200, c.to_string().as_bytes()),
            Err(Fail::Unreadable)
        );
    }
}

/// Each yes re-statused reads by the status table, with the sentence kept
/// when the body has one; two routes answer some statuses by their own
/// rules.
#[test]
fn statuses_read_by_name() {
    let table = [
        (400, Why::Invalid),
        (403, Why::Forbidden),
        (404, Why::Missing),
        (409, Why::Conflict),
        (413, Why::TooLarge),
        (500, Why::Failed),
        (502, Why::Failed),
        (504, Why::Late),
        (600, Why::Failed),
        (999, Why::Failed),
        (302, Why::Other),
        (204, Why::Other),
        (418, Why::Other),
    ];
    for (name, decode) in decoders() {
        let bytes = body(name).to_string();
        for (status, want) in table {
            let own = matches!((name, status), ("who.factory.json", 403 | 404));
            let got = decode(status, bytes.as_bytes());
            if own {
                assert_eq!(got, Ok(()), "{name} at {status}: its route's own answer");
            } else {
                let r = refusal(got);
                assert_eq!((r.why, r.said.clone()), (want, None), "{name} at {status}");
                assert_eq!(r.to_string(), format!("was refused ({want:?})"), "{name}");
            }
        }
    }
    assert_eq!(
        read::access(403, body("who.factory.json").to_string().as_bytes()),
        Ok(Access::Hidden)
    );
    assert_eq!(
        read::access(404, body("who.factory.json").to_string().as_bytes()),
        Ok(Access::NotServed)
    );
    // The sentence is kept, whatever the status.
    for name in [
        "act.refused.json",
        "act.answer.nothing-waits.json",
        "apply.stale.json",
        "text.frozen.json",
        "error.not-on.json",
    ] {
        let bytes = sample(name).1.to_string();
        for (status, want) in table {
            let r = refusal(read::press(status, bytes.as_bytes()));
            assert_eq!((r.why, r.said), (want, said_in(name)), "{name} at {status}");
        }
    }
    // 401: a person's call signs in again, unless Obeya's own key was
    // refused; the code of a take, the one call without a session, was not
    // taken.
    let session = sample("error.session.json").1.to_string();
    let key = sample("error.key.json").1.to_string();
    assert_eq!(
        read::me(401, session.as_bytes()),
        Err(Fail::Down(Down::SignIn))
    );
    assert_eq!(
        read::access(401, session.as_bytes()),
        Err(Fail::Down(Down::SignIn))
    );
    assert_eq!(
        read::press(401, session.as_bytes()),
        Err(Fail::Down(Down::SignIn))
    );
    assert_eq!(
        read::press(401, key.as_bytes()),
        Err(Fail::Down(Down::Unreachable))
    );
    assert_eq!(
        read::sign_out(401, key.as_bytes()),
        Err(Fail::Down(Down::Unreachable))
    );
    assert_eq!(why(read::take(401, session.as_bytes())), Why::Denied);
    assert_eq!(why(read::take(401, key.as_bytes())), Why::Denied);
    // 403 with industry's reader sentence is a factory the person may not
    // read, on a factory's route alone; any other 403 is a refusal.
    let reader = sample("error.reader.json").1.to_string();
    assert_eq!(
        read::tickets(403, reader.as_bytes()),
        Err(Fail::Down(Down::NotReader))
    );
    assert_eq!(
        read::skills(403, reader.as_bytes()),
        Err(Fail::Down(Down::NotReader))
    );
    assert_eq!(why(read::me(403, reader.as_bytes())), Why::Forbidden);
    assert_eq!(read::access(403, reader.as_bytes()), Ok(Access::Hidden));
    let other = json!({"error": "Not yours."}).to_string();
    assert_eq!(why(read::tickets(403, other.as_bytes())), Why::Forbidden);
    // A factory that plans no releases is an empty plan when the board is
    // read; a press on its releases is no Obeya there.
    let none = sample("releases.unplanned.json").1.to_string();
    assert_eq!(
        read::releases(404, none.as_bytes()),
        Ok(Board::NotPlanned {
            said: read::NO_RELEASES.to_owned()
        })
    );
    assert_eq!(why(read::plan(404, none.as_bytes())), Why::Missing);
    assert_eq!(
        why(read::release_pressed(404, none.as_bytes())),
        Why::Missing
    );
    assert_eq!(why(read::releases(404, other.as_bytes())), Why::Missing);
    // A comment's 409 is the millwright's ask when it names one, and a
    // refusal in industry's words when not.
    let ask = sample("comment.ask.json").1.to_string();
    assert!(matches!(
        read::comment(409, ask.as_bytes()),
        Ok(Comment::AskWaits(_))
    ));
    let r = refusal(read::comment(
        409,
        sample("act.refused.json").1.to_string().as_bytes(),
    ));
    assert_eq!(
        (r.why, r.said),
        (Why::Conflict, said_in("act.refused.json"))
    );
    assert_eq!(why(read::comment(400, ask.as_bytes())), Why::Invalid);
}

/// Industry's sentence is a problem's title: a body that is no problem
/// says nothing under a refusal's status, though it has a title of its
/// own, as a ticket does.
#[test]
fn a_title_is_a_sentence_only_in_a_problem() {
    let ticket = body("ticket.json");
    assert!(ticket["title"].is_string(), "the ticket has its own title");
    let bytes = ticket.to_string();
    for status in [400, 403, 404, 409, 413] {
        let r = refusal(read::press(status, bytes.as_bytes()));
        assert_eq!(r.said, None, "ticket.json at {status}");
        let r = refusal(read::comment(status, bytes.as_bytes()));
        assert_eq!(r.said, None, "ticket.json at {status}");
    }
}

/// Of a problem, Obeya reads the title: an `error` beside it that says
/// something else is never the sentence.
#[test]
fn a_problem_says_its_title_not_its_error() {
    let problem = json!({
        "type": "urn:tehas:industry:conflict",
        "title": "The title is the sentence.",
        "status": 409,
        "error": "The error is not.",
    })
    .to_string();
    let r = refusal(read::press(409, problem.as_bytes()));
    assert_eq!(
        (r.why, r.said.as_deref()),
        (Why::Conflict, Some("The title is the sentence."))
    );
}

/// A keyed comment's 409 whose sentence says a press of the key is on its
/// way reads as that, never as a refusal or as posted; the same 409 with
/// another sentence stays a refusal. Industry's body as its keyed route
/// answers it: a conflict problem whose title is the sentence.
#[test]
fn a_comment_whose_key_is_on_its_way_reads_as_on_way() {
    let said = "The comment with that key is already on its way.";
    let on_way = json!({
        "type": "urn:tehas:industry:conflict",
        "title": said,
        "status": 409,
        "error": said,
    })
    .to_string();
    assert_eq!(read::comment(409, on_way.as_bytes()), Ok(Comment::OnWay));
    let other = json!({
        "type": "urn:tehas:industry:conflict",
        "title": "Something else.",
        "status": 409,
    })
    .to_string();
    assert_eq!(why(read::comment(409, other.as_bytes())), Why::Conflict);
    // Under any other status the sentence is a refusal, as it is not
    // industry's on its way answer.
    assert_eq!(why(read::comment(400, on_way.as_bytes())), Why::Invalid);
}

/// A problem with no title says nothing: its `error` is no fallback for
/// the sentence.
#[test]
fn a_problem_with_no_title_says_nothing_of_its_error() {
    let problem = json!({
        "type": "urn:tehas:industry:conflict",
        "status": 409,
        "error": "The error is not the sentence.",
    })
    .to_string();
    let r = refusal(read::press(409, problem.as_bytes()));
    assert_eq!((r.why, r.said), (Why::Conflict, None));
}

/// A body whose type is a string that does not start with industry's
/// prefix is no problem of industry's, so its title says nothing, even
/// when the prefix is inside the type.
#[test]
fn a_type_not_of_industry_says_nothing_with_a_title() {
    for kind in [
        "about:blank",
        "https://example.org/urn:tehas:industry:conflict",
    ] {
        let problem = json!({
            "type": kind,
            "title": "The title is not industry's.",
            "status": 409,
        })
        .to_string();
        let r = refusal(read::press(409, problem.as_bytes()));
        assert_eq!((r.why, r.said), (Why::Conflict, None), "{kind}");
    }
}

/// A refusal is not read as a board (the owner's answer A10, hard rule
/// 4): industry's board under any status but a yes, and each refusal
/// sample on the releases route, is a `Why` and industry's sentence, and
/// nothing of the body beside them.
#[test]
fn a_refusal_is_not_read_as_a_board() {
    let board = body("releases.json").to_string();
    for (status, want) in [
        (400, Why::Invalid),
        (404, Why::Missing),
        (409, Why::Conflict),
        (500, Why::Failed),
        (503, Why::Failed),
        (504, Why::Late),
        (418, Why::Other),
    ] {
        assert_eq!(
            refusal(read::releases(status, board.as_bytes())),
            Refusal::new(want, None),
            "{status}"
        );
    }
    for name in [
        "error.not-on.json",
        "act.refused.json",
        "apply.stale.json",
        "prepare.refused.json",
        "release.refused.json",
    ] {
        let (status, b) = sample(name);
        let r = refusal(read::releases(status, b.to_string().as_bytes()));
        assert_eq!(r.said, said_in(name), "{name}");
        assert_ne!(r.why, Why::Other, "{name}");
    }
}

/// The limits on what industry sends: an answer over 4 MiB, an event over
/// 256 KiB, the plugin skills after 10 seconds. Each is industry out of
/// reach (unheard, as the ask went out), or the stream's end.
#[tokio::test]
async fn industrys_limits_hold_at_the_named_methods() {
    let big = format!(r#"{{"login": "{}"}}"#, "a".repeat(4 << 20));
    let (i, _) = answering(200, big.as_bytes(), false).await;
    assert_eq!(i.me("s").await, Err(Fail::Down(Down::Unheard)));
    // The stream stays open after the long event, so only the limit ends
    // it: without one, the second `recv` would wait.
    let start = format!(
        "event: tickets\ndata: {{}}\n\nevent: queue\ndata: {}",
        "x".repeat(300 << 10)
    );
    let base = serve(
        Arc::default(),
        Plays::Open {
            start: Bytes::from(start),
        },
    )
    .await;
    let i = HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap();
    let mut rx = i.hints(ON).await.unwrap();
    assert_eq!(rx.recv().await, Some(Hint::Tickets));
    let end = tokio::time::timeout(Duration::from_secs(10), rx.recv()).await;
    assert_eq!(end, Ok(None), "the stream ends at an event too long");
}

/// An industry that takes the call and never answers is out of reach
/// after 60 seconds, for a named method (unheard, as the ask went out) and
/// for the stream.
#[tokio::test(start_paused = true)]
async fn an_industry_that_never_answers_is_out_of_reach_in_a_minute() {
    let limit = Duration::from_secs(60);
    let heard: Heard = Arc::default();
    let base = serve(heard.clone(), Plays::Never).await;
    let i = HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap();
    let from = tokio::time::Instant::now();
    let me = tokio::time::timeout(limit + Duration::from_secs(1), i.me("s")).await;
    assert_eq!(me, Ok(Err(Fail::Down(Down::Unheard))));
    assert!(from.elapsed() >= limit, "{:?}", from.elapsed());
    // Asked once: the adapter does not retry (R6).
    assert_eq!(heard.lock().unwrap().len(), 1);
    let from = tokio::time::Instant::now();
    let hints = tokio::time::timeout(limit + Duration::from_secs(1), i.hints(ON)).await;
    assert!(
        matches!(hints, Ok(Err(Down::Unreachable))),
        "the stream is out of reach"
    );
    assert!(from.elapsed() >= limit, "{:?}", from.elapsed());
}

/// An answer the factory did not take in time, whose connection was lost
/// after it went out, whose body was cut short, or that industry did not
/// answer within Obeya's wait, may be recorded (D26): none reads as a
/// refusal or as industry out of reach. Nothing listening is out of reach.
#[tokio::test]
async fn an_answer_that_may_be_recorded_says_so() {
    let ask = Press::Answer(AnswerAsk {
        choice: Choice::Update,
        by: "jules".to_owned(),
    });
    let (i, heard) = answering(
        504,
        br#"{"error":"The factory did not answer in time."}"#,
        false,
    )
    .await;
    let r = refusal(i.press(ON, 434, &ask).await);
    assert_eq!(r.why, Why::Late);
    assert_eq!(heard.lock().unwrap().len(), 1);
    // A stand-in that reads the ask and closes the connection unanswered.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            use tokio::io::AsyncReadExt as _;
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).await;
            drop(stream);
        }
    });
    let i = HttpIndustry::new(&format!("http://{addr}"), LANDING, Secret::new(KEY)).unwrap();
    assert_eq!(
        i.press(ON, 434, &ask).await.map(drop),
        Err(Fail::Down(Down::Unheard))
    );
    // A stand-in that answers a status and cuts the body short.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\n{APIS_HEADER}: {APIS_SERVED}\r\ncontent-length: 100\r\n\r\n{{\"n\""
            );
            let _ = stream.write_all(head.as_bytes()).await;
            drop(stream);
        }
    });
    let i = HttpIndustry::new(&format!("http://{addr}"), LANDING, Secret::new(KEY)).unwrap();
    assert_eq!(
        i.press(ON, 434, &ask).await.map(drop),
        Err(Fail::Down(Down::Unheard))
    );
    // A stand-in that reads the ask and never answers, past Obeya's wait.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((mut stream, _)) = listener.accept().await {
            use tokio::io::AsyncReadExt as _;
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).await;
            held.push(stream);
        }
    });
    let i = HttpIndustry::new(&format!("http://{addr}"), LANDING, Secret::new(KEY))
        .unwrap()
        .waiting_at_most(std::time::Duration::from_millis(300));
    assert_eq!(
        i.press(ON, 434, &ask).await.map(drop),
        Err(Fail::Down(Down::Unheard))
    );
    // Nothing listens on a port just let go: the ask never went out.
    let gone = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = gone.local_addr().unwrap();
    drop(gone);
    let i = HttpIndustry::new(&format!("http://{addr}"), LANDING, Secret::new(KEY)).unwrap();
    assert_eq!(
        i.press(ON, 434, &ask).await.map(drop),
        Err(Fail::Down(Down::Unreachable))
    );
}

/// Industry answering every call with the plugin skills after `wait`.
async fn slow(wait: Duration) -> HttpIndustry {
    let plays = Plays::Late {
        wait,
        body: Bytes::from(body("skills.json").to_string()),
    };
    let base = serve(Arc::default(), plays).await;
    HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap()
}

#[tokio::test(start_paused = true)]
async fn the_plugin_skills_wait_ten_seconds_at_most() {
    let late = slow(Duration::from_secs(11)).await.skills(ON).await;
    assert_eq!(late, Err(Fail::Down(Down::Unreachable)));
    let k = slow(Duration::from_secs(9)).await.skills(ON).await;
    assert!(k.is_ok());
}

/// Industry 2.0 always sends these fields inside an answer, so one left out
/// makes the answer unreadable, never one of an older industry (rule 4).
/// One that is there and does not read is unreadable with it (A6, OB-46),
/// never a silent none.
#[test]
fn a_field_industry_always_sends_left_out_is_unreadable() {
    let tickets = |v: &Value| read::tickets(200, v.to_string().as_bytes());
    for key in ["pulls", "preview"] {
        let mut t = body("tickets.json");
        t["tickets"][0].as_object_mut().unwrap().remove(key);
        assert_eq!(tickets(&t), Err(Fail::Unreadable), "a row without {key}");
    }
    let mut t = body("tickets.json");
    t["tickets"][0]["preview"] = json!({"state": 3});
    assert_eq!(
        tickets(&t),
        Err(Fail::Unreadable),
        "a row whose preview does not read"
    );
}

/// A field added inside 2.x: industry's answers only gain optional fields
/// within a major (tehas 2.1 adds a skill's tools and a course's `entry`),
/// so every decoder reads an answer with a field it does not know, in every
/// object, as it reads the sample. Only Obeya's own config refuses one.
#[test]
fn an_answer_with_a_field_added_later_still_reads() {
    fn widen(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.values_mut().for_each(widen);
                m.insert("added_in_a_later_2x".into(), json!({"any": [1, "two"]}));
            }
            Value::Array(a) => a.iter_mut().for_each(widen),
            _ => {}
        }
    }
    for (name, decode) in decoders() {
        let (status, mut b) = sample(name);
        decode(status, b.to_string().as_bytes())
            .unwrap_or_else(|e| panic!("{name}: the sample: {e:?}"));
        widen(&mut b);
        decode(status, b.to_string().as_bytes())
            .unwrap_or_else(|e| panic!("{name}: an added field made it unreadable: {e:?}"));
    }
}

/// A pin still names exactly one unit: an added key is left unread, but
/// neither or both of `issue` and `epic` does not read.
#[test]
fn a_pin_names_exactly_one_unit() {
    use obeya_core::answers::Pin;
    let pin = |v: Value| serde_json::from_value::<Pin>(v);
    assert_eq!(
        pin(json!({"issue": 7, "later": true})).unwrap(),
        Pin::Issue(7)
    );
    assert_eq!(pin(json!({"epic": 9})).unwrap(), Pin::Epic(9));
    assert!(pin(json!({"issue": 7, "epic": 9})).is_err());
    assert!(pin(json!({"later": true})).is_err());
    assert!(pin(json!({"issue": "7"})).is_err());
}

// ------------------------------------- the ticket view's readers at the edge

/// A ticket's view as industry's answer brings it, read by the client.
fn doc_of(v: &Value) -> answers::Verbatim {
    read::ticket(200, &serde_json::to_vec(v).unwrap())
        .expect("reads")
        .doc
}

#[test]
fn the_recorded_tickets_progress_finish_and_presses_read() {
    for (name, doing) in [
        ("ticket.running.json", "At work"),
        ("ticket.ready.json", "Waiting for a person to merge"),
        ("ticket.json", "Stopped"),
        ("ticket.stopped.json", "Stopped"),
        ("ticket.phase.json", "In tehas:p-audit-review"),
    ] {
        let d = doc_of(&body(name));
        let p = d.progress();
        assert_eq!(p.doing.as_deref(), Some(doing), "{name}");
        assert_eq!(p.step, None, "{name}: ticks is null");
        assert_eq!(d.finished(), None, "{name}: not done");
        assert!(d.presses().is_empty(), "{name}: no press in its chat");
    }
}

#[test]
fn a_finished_tickets_span_is_read_from_its_view() {
    let rows = json!([[{"kind": "what", "text": "Shipped"}],
                      [{"kind": "took", "pre": "planning ", "seconds": 2460}, {"kind": "took", "pre": "production ", "seconds": 8760}, {"kind": "tokens", "count": 9}]]);
    let done = json!({"state": {"kind": "done"}, "progress": {"detail": {"rows": rows}}});
    let took = |took| Some(answers::Finished { took });
    assert_eq!(doc_of(&done).finished(), took(Some(11220)));
    let running = json!({"state": {"kind": "running"}, "progress": {"detail": {"rows": rows}}});
    assert_eq!(doc_of(&running).finished(), None);
    let none = json!({"state": {"kind": "done"}, "progress": {"detail": {"rows": [[{"kind": "what", "text": "Shipped"}]]}}});
    // Done with no spans is finished all the same, so it is asked once.
    assert_eq!(doc_of(&none).finished(), took(None));
    assert_eq!(
        doc_of(&json!({"state": {"kind": "done"}, "progress": null})).finished(),
        took(None)
    );
    assert_eq!(doc_of(&json!({"state": {"kind": 7}})).finished(), None);
}

#[test]
fn where_the_work_stands_is_read_never_guessed() {
    let v = json!({"progress": {"detail": {"ticks": {"at": 6, "total": 11}, "rows": [[
        {"kind": "what", "text": "Writing the code"}, {"kind": "round", "at": 2, "limit": 3, "stopped": false},
        {"kind": "since", "pre": "this step ", "at": 1_799_998_920}]]}}});
    let p = doc_of(&v).progress();
    assert_eq!(p.doing.as_deref(), Some("Writing the code"));
    assert_eq!(p.step, Some((6, 11)));
    assert_eq!(p.round, Some((2, Some(3))));
    assert_eq!(p.since, Some(1_799_998_920));
    let plan = json!({"progress": {"detail": {"ticks": null, "rows": [[
        {"kind": "what", "text": "Drafting the plan"}, {"kind": "value", "pre": "turn ", "value": "2", "post": ""}]]}}});
    let p = doc_of(&plan).progress();
    assert_eq!(p.doing.as_deref(), Some("Drafting the plan"));
    assert_eq!((p.turn, p.step), (Some(2), None));
    assert_eq!(
        doc_of(&json!({"progress": null})).progress(),
        decide::frozen::Progress::default()
    );
    let odd = json!({"progress": {"detail": {"ticks": {"at": 12, "total": 11}, "rows": [[{"kind": "what", "text": " "}]]}}});
    assert_eq!(doc_of(&odd).progress(), decide::frozen::Progress::default());
}

#[test]
fn everyones_presses_are_read_from_the_tickets_chat() {
    use decide::blueprint::Pressed;
    let view = json!({"chat": [
        {"kind": "press", "who": "bea", "at": 5},
        {"kind": "press", "who": "alice", "at": 6},
        {"kind": "press", "at": 8},
        {"kind": "press", "who": "dan", "at": "9"},
        {"kind": "say", "who": "carol", "at": 7}
    ]});
    assert_eq!(
        doc_of(&view).presses(),
        [
            Pressed {
                who: Some("bea".into()),
                at: 5
            },
            Pressed {
                who: Some("alice".into()),
                at: 6
            },
            Pressed { who: None, at: 8 },
        ]
    );
    assert!(doc_of(&json!({})).presses().is_empty());
}

// ------------------------------------- the API versions industry serves

/// A value of the API versions header that does not fit this Obeya:
/// industry serves its obeya API at a major below the one Obeya needs.
const MISFIT: &str = "obeya=1.0,view-list=2.0,a2ui=2.0,gateway=2.0";
/// The line Obeya writes the first time it hears [`MISFIT`].
const MISFIT_LINE: &str = "tehas-obeya: the served API versions are \
    \"obeya=1.0,view-list=2.0,a2ui=2.0,gateway=2.0\"; this Obeya needs \
    gateway=2.0,obeya=2.1: industry serves obeya 1.0, this Obeya needs obeya 2.1";
const DOWN: &str = "Obeya cannot reach the factory's records just now. Try again soon.";

/// Obeya as a person meets it, on a stand-in industry that says the API
/// versions `says` holds, signed in while it fits: the app and the
/// person's cookie.
async fn signed_in_saying(says: &Says, dir: &TestDir) -> (Arc<App>, String) {
    let base = serve_saying(Arc::default(), Plays::Samples, Arc::clone(says)).await;
    let stores: Arc<dyn Store> =
        Arc::new(SqliteStore::open(&dir.path().join("state"), obeya::clock::now_ms).unwrap());
    let app = Arc::new(App::new(
        site(),
        Arc::new(HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap()),
        |i| Arc::new(Keeper::new(i)),
        Arc::new(Script::default()),
        Arc::new(LocalMemory::new(stores.clone())),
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
    (app, cookie)
}

/// Industry upgraded under a running Obeya to versions that do not fit:
/// each read of the factory is Obeya's plain "not available", 502 with its
/// DOWN sentence, never a guess at the room. Versions that fit again read
/// again. The line it writes is counted by the test below, which runs this
/// one again with its output left uncaptured.
#[tokio::test]
async fn a_misfit_api_header_is_502_down_on_each_answer() {
    let says: Says = Arc::new(Mutex::new(Some(APIS_SERVED.to_owned())));
    let dir = TestDir::new();
    let (app, cookie) = signed_in_saying(&says, &dir).await;
    let c = Some(cookie.as_str());
    let tickets = format!("/api/f/{FACTORY}/tickets");
    *says.lock().unwrap() = Some(MISFIT.to_owned());
    for answer in ["first", "second"] {
        let (status, b, _) = call(&app, Method::GET, &tickets, None, c).await;
        assert_eq!((status, b["error"].as_str()), (502, Some(DOWN)), "{answer}");
    }
    *says.lock().unwrap() = Some(APIS_SERVED.to_owned());
    let (status, b, _) = call(&app, Method::GET, &tickets, None, c).await;
    assert_eq!(status, 200, "{b}");
}

/// The misfit above writes one line over its two answers, and the line
/// names what industry serves, what this Obeya needs and the misfit. The
/// test runs in this test program again, with its output uncaptured.
#[test]
fn a_misfit_api_header_is_logged_once_over_two_answers() {
    let name = "industry_samples::a_misfit_api_header_is_502_down_on_each_answer";
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}\n{err}");
    assert!(said.contains("1 passed"), "{said}");
    let lines: Vec<&str> = err
        .lines()
        .filter(|l| l.starts_with("tehas-obeya: the served API versions are"))
        .collect();
    assert_eq!(lines, [MISFIT_LINE], "{err}");
}

/// An answer with no API versions header is no older industry let
/// through: industry sends the header on every answer, so its absence is
/// a misfit. Each named method is unreadable, and the stream is out of
/// reach; once the header comes and fits, they read.
#[tokio::test]
async fn an_answer_without_the_api_header_is_a_misfit() {
    let says: Says = Arc::new(Mutex::new(None));
    let base = serve_saying(Arc::default(), Plays::Samples, Arc::clone(&says)).await;
    let i = HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap();
    assert_eq!(i.me(ON.session).await.map(drop), Err(Fail::Unreadable));
    assert_eq!(i.tickets(ON).await.map(drop), Err(Fail::Unreadable));
    assert_eq!(i.hints(ON).await.map(drop), Err(Down::Unreachable));
    *says.lock().unwrap() = Some(APIS_SERVED.to_owned());
    assert_eq!(
        i.me(ON.session).await.map(|m| m.login),
        Ok("jules".to_owned())
    );
    assert!(i.hints(ON).await.is_ok());
}

/// A refusal says the API versions too, and one that does not fit is a
/// misfit before it is a refusal: a 401 on a misfit is unreadable, not a
/// lost sign-in. So is a value that does not read, or one said twice.
#[tokio::test]
async fn a_misfit_comes_before_the_status_and_a_value_must_read() {
    for value in [
        MISFIT,
        "",
        "obeya=2.0, gateway=2.0",
        "obeya=2.0,gateway=2.0,obeya=2.0",
    ] {
        let says: Says = Arc::new(Mutex::new(Some(value.to_owned())));
        let plays = Plays::One {
            status: 401,
            body: Bytes::from(r#"{"error":"The session is over."}"#),
            sse: false,
        };
        let base = serve_saying(Arc::default(), plays, says).await;
        let i = HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap();
        assert_eq!(
            i.tickets(ON).await.map(drop),
            Err(Fail::Unreadable),
            "{value:?}"
        );
    }
    // The same 401 from an industry that fits still says to sign in.
    let (i, _) = answering(401, br#"{"error":"The session is over."}"#, false).await;
    assert_eq!(i.tickets(ON).await.map(drop), Err(Fail::Down(Down::SignIn)));
}

/// The stream opened by an industry whose versions do not fit is out of
/// reach, and is not read: the keeper asks again on its own policy, and
/// no hint of it reaches a page.
#[tokio::test]
async fn a_stream_opened_with_a_misfit_is_out_of_reach() {
    let says: Says = Arc::new(Mutex::new(Some(MISFIT.to_owned())));
    let base = serve_saying(Arc::default(), Plays::Samples, Arc::clone(&says)).await;
    let i = HttpIndustry::new(&base, LANDING, Secret::new(KEY)).unwrap();
    assert_eq!(i.hints(ON).await.map(drop), Err(Down::Unreachable));
    *says.lock().unwrap() = Some(APIS_SERVED.to_owned());
    let mut rx = i.hints(ON).await.expect("the stream opens once it fits");
    assert!(rx.recv().await.is_some(), "its hints come");
}
