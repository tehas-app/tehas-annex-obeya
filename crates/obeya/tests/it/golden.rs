//! The fixture's answers pinned byte for byte (OB-104): for every typed
//! writer of `fixture.rs` that answers industry's routes, its answer in
//! each sample where it answers, as committed files in
//! `tests/golden/fixture/`. A file is `{"status":N,"body":B}`, where B is
//! the fixture's body exactly as it went on the wire. A case named after
//! one of `tests/industry-samples/` answers what that sample answers; the
//! rest are the fixture's own samples (`fixture::Sample`) and refusals.
//!
//! The pins hold a move of the fixture's code (OB-62b) to the same bytes.
//! A change that means to change an answer regenerates them with
//! [`REGENERATE`] and shows the change in its diff.

use std::path::Path;
use std::sync::Arc;

use obeya::fixture::{self, Blueprint, FixtureIndustry, Plugins, Rolling, Sample, World};
use obeya_core::asks::{
    AnswerAsk, ApplyAsk, AsCame, ChangeAsk, Choice, Close, CloseReason, CommentAsk, FileAsk,
    MoveAsk, Place, Press, PressKind, ReleaseKind, ReportAsk, SubAsk,
};
use obeya_core::decide::releases::Slot;
use obeya_port::industry::{Industry, On};
use serde_json::{Value, json};

use crate::common::NOW;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/fixture");
const REGENERATE: &str = "OBEYA_GOLDEN=write cargo test --locked -p obeya --test it golden";

const ON: On<'static> = On {
    session: "fixture",
    factory: fixture::FACTORY,
};

/// Every pinned case, in the order of the port's methods.
const CASES: [&str; 81] = [
    // the person
    "take",
    "who",
    "who.factory",
    "signout",
    "error.not-on",
    // the factory's records
    "tickets",
    "tickets.left-out",
    "tickets.phase",
    "tickets.labels",
    "releases",
    "releases.left-out",
    "releases.rolling",
    "releases.prepared",
    "releases.no-presses",
    "releases.unplanned",
    "releases.unread",
    "releases.board-refused",
    "ticket",
    "ticket.missing",
    "ticket.running",
    "ticket.planning",
    "ticket.shipped",
    "ticket.review",
    "ticket.ready",
    "ticket.queued",
    "ticket.epic",
    "ticket.question",
    "ticket.changes-unread",
    "ticket.left-out",
    "ticket.phase",
    "ticket.plugin",
    "ticket.blueprint",
    "ticket.blueprint-stale",
    "ticket.labels",
    "session",
    "session.offset",
    "session.none",
    "session.missing",
    "activity",
    "activity.running",
    "activity.planning",
    "activity.pressed",
    "activity.missing",
    "report.can",
    "report.can.false",
    "skills",
    "skills.none",
    "skills.down",
    // the releases
    "plan",
    "apply",
    "apply.stale",
    "move",
    "move.refused",
    "prepare",
    "prepare.refused",
    "release",
    "release.refused",
    "release.gained",
    // a ticket
    "act",
    "act.hold",
    "act.hold.refused",
    "act.answer.recorded",
    "act.answer.not-yours",
    "act.answer.nothing-waits",
    "act.answer.words",
    "act.reply",
    "act.pending.refused",
    "act.refused",
    "act.close",
    "act.close.refused",
    "act.close.duplicate",
    "text",
    "text.frozen",
    "change",
    "comment",
    "comment.ask",
    "file",
    "file.problem",
    "file.epic",
    "report",
    "report.refused",
];

/// The plain sample, as `/fixture/reset` plays it with no words.
fn plain() -> Sample {
    Sample {
        unplanned: false,
        presses: true,
        changes: true,
        managed: true,
        rolling: Rolling::Off,
        plugins: Plugins::None,
        blueprint: Blueprint::Off,
        left_out: false,
    }
}

/// A fresh world playing `sample`, on the tests' clock.
fn world(sample: Sample) -> (Arc<World>, FixtureIndustry) {
    let w = Arc::new(World::new().with_clock(|| NOW));
    w.reset(sample, NOW);
    let fx = FixtureIndustry(Arc::clone(&w));
    (w, fx)
}

fn as_came(kind: PressKind, act: Value) -> Press {
    Press::AsCame {
        kind,
        act: AsCame::of(act),
    }
}

fn answer(choice: Choice, by: &str) -> Press {
    Press::Answer(AnswerAsk {
        choice,
        by: by.to_owned(),
    })
}

fn close(reason: CloseReason) -> Close {
    Close {
        reason,
        of: None,
        note: None,
    }
}

fn filing(title: &str, epic: Option<u64>, subs: &[&str]) -> FileAsk {
    FileAsk {
        draft: "d1".to_owned(),
        kind: "feature".to_owned(),
        title: title.to_owned(),
        body: format!("## What\n\n{title}."),
        epic,
        subs: subs
            .iter()
            .map(|t| SubAsk {
                title: (*t).to_owned(),
                body: format!("## What\n\n{t}."),
            })
            .collect(),
    }
}

fn report(title: &str) -> ReportAsk {
    ReportAsk {
        title: title.to_owned(),
        expected: "The board shows the release.".to_owned(),
        instead: "The board stayed empty.".to_owned(),
        body: "{}".to_owned(),
    }
}

/// The fixture's answer in case `name`: its status and its body's bytes.
async fn asked(name: &str) -> (u16, Vec<u8>) {
    let sample = match name {
        "tickets.left-out" | "releases.left-out" | "ticket.left-out" => Sample {
            left_out: true,
            ..plain()
        },
        "tickets.phase" | "ticket.phase" | "ticket.plugin" | "skills" => Sample {
            plugins: Plugins::Sample,
            ..plain()
        },
        "skills.down" => Sample {
            plugins: Plugins::Down,
            ..plain()
        },
        "tickets.labels" | "ticket.labels" | "act.refused" => Sample {
            managed: false,
            ..plain()
        },
        "releases.rolling" => Sample {
            rolling: Rolling::On,
            ..plain()
        },
        "releases.prepared" | "release.gained" => Sample {
            rolling: Rolling::Rolled,
            ..plain()
        },
        "releases.no-presses" => Sample {
            presses: false,
            ..plain()
        },
        "releases.unplanned" => Sample {
            unplanned: true,
            ..plain()
        },
        "ticket.changes-unread" => Sample {
            changes: false,
            ..plain()
        },
        "ticket.blueprint" | "act.answer.words" | "act.reply" | "act.pending.refused" => Sample {
            blueprint: Blueprint::On,
            ..plain()
        },
        "ticket.blueprint-stale" => Sample {
            blueprint: Blueprint::Stale,
            ..plain()
        },
        _ => plain(),
    };
    let (w, fx) = world(sample);
    let o = ON;
    let by = fixture::LOGIN;
    // Each ask's own outcome is what the port read; the pin is the bytes
    // the fixture sent, so the outcome itself is not looked at.
    match name {
        "take" => drop(fx.take("c", "v").await),
        "who" => drop(fx.me(o.session).await),
        "who.factory" => drop(fx.access(o).await),
        "signout" => drop(fx.sign_out(o.session).await),
        "error.not-on" => {
            let other = On {
                session: "fixture",
                factory: "other-web",
            };
            drop(fx.tickets(other).await);
        }
        "tickets" | "tickets.left-out" | "tickets.phase" | "tickets.labels" => {
            drop(fx.tickets(o).await);
        }
        "releases"
        | "releases.left-out"
        | "releases.rolling"
        | "releases.prepared"
        | "releases.no-presses"
        | "releases.unplanned" => {
            drop(fx.releases(o).await);
        }
        "releases.unread" => {
            w.set_releases_down(true);
            drop(fx.releases(o).await);
        }
        "releases.board-refused" => {
            w.set_board_refused(true);
            drop(fx.releases(o).await);
        }
        "ticket" | "ticket.labels" => drop(fx.ticket(o, 431).await),
        "ticket.missing" => drop(fx.ticket(o, 99999).await),
        "ticket.running" => drop(fx.ticket(o, 427).await),
        "ticket.planning" => drop(fx.ticket(o, 429).await),
        "ticket.shipped" => drop(fx.ticket(o, 409).await),
        "ticket.review" => drop(fx.ticket(o, 435).await),
        "ticket.ready" => drop(fx.ticket(o, 425).await),
        "ticket.queued" => drop(fx.ticket(o, 432).await),
        "ticket.epic" => drop(fx.ticket(o, 412).await),
        "ticket.question" | "ticket.plugin" => drop(fx.ticket(o, 418).await),
        "ticket.changes-unread" => drop(fx.ticket(o, fixture::CHANGES_UNREAD).await),
        "ticket.left-out" => drop(fx.ticket(o, fixture::ROW_UNREAD).await),
        "ticket.phase" => drop(fx.ticket(o, 457).await),
        "ticket.blueprint" | "ticket.blueprint-stale" => {
            drop(fx.ticket(o, fixture::BLUEPRINTED).await);
        }
        "session" => drop(fx.console(o, 427, None).await),
        "session.offset" => drop(fx.console(o, 427, Some(40)).await),
        "session.none" => drop(fx.console(o, 432, None).await),
        "session.missing" => drop(fx.console(o, 99999, None).await),
        "activity" => drop(fx.flow(o, 431).await),
        "activity.running" => drop(fx.flow(o, 427).await),
        "activity.planning" => drop(fx.flow(o, 429).await),
        "activity.pressed" => {
            drop(
                fx.press(o, 425, &as_came(PressKind::Start, json!({"kind": "start"})))
                    .await,
            );
            drop(fx.flow(o, 425).await);
        }
        "activity.missing" => drop(fx.flow(o, 99999).await),
        "report.can" => drop(fx.may_report(o).await),
        "report.can.false" => {
            w.set_debug(true, false);
            drop(fx.may_report(o).await);
        }
        "skills" | "skills.none" | "skills.down" => drop(fx.skills(o).await),
        "plan" => drop(fx.plan(o).await),
        "apply" => {
            drop(fx.plan(o).await);
            let (_, bytes) = w.last_answer().expect("the fixture planned");
            let plan: Value = serde_json::from_slice(&bytes).expect("a plan");
            let basis = ApplyAsk {
                basis: AsCame::of(plan["plan"]["basis"].clone()),
            };
            drop(fx.apply(o, &basis).await);
        }
        "apply.stale" => {
            let stale = ApplyAsk {
                basis: AsCame::of(json!("0000")),
            };
            drop(fx.apply(o, &stale).await);
        }
        "move" | "move.refused" => {
            let (pin, to) = if name == "move" {
                (json!({"issue": 432}), Slot::Next)
            } else {
                (json!({"epic": 415}), Slot::Current)
            };
            let ask = MoveAsk {
                pin: AsCame::of(pin),
                to: Place::Slot(to),
                at: Some(0),
                basis: None,
            };
            drop(fx.move_unit(o, &ask).await);
        }
        "prepare" => drop(fx.prepare(o, ReleaseKind::Patch).await),
        "prepare.refused" => {
            drop(fx.prepare(o, ReleaseKind::Patch).await);
            drop(fx.prepare(o, ReleaseKind::Minor).await);
        }
        "release" => {
            drop(fx.prepare(o, ReleaseKind::Patch).await);
            drop(fx.release(o, ReleaseKind::Patch).await);
        }
        "release.refused" => drop(fx.release(o, ReleaseKind::Patch).await),
        "release.gained" => {
            // The rolled bump's release gains back the ticket that moved
            // on, before the bump is released.
            let ask = MoveAsk {
                pin: AsCame::of(json!({"issue": 440})),
                to: Place::Slot(Slot::Current),
                at: None,
                basis: None,
            };
            drop(fx.move_unit(o, &ask).await);
            drop(fx.release(o, ReleaseKind::Patch).await);
        }
        "act" => drop(
            fx.press(o, 425, &as_came(PressKind::Start, json!({"kind": "start"})))
                .await,
        ),
        "act.hold" => {
            let hold = as_came(PressKind::Hold, json!({"kind": "hold", "reason": "Later."}));
            drop(fx.press(o, 432, &hold).await);
        }
        "act.hold.refused" => {
            drop(
                fx.press(o, 427, &as_came(PressKind::Hold, json!({"kind": "hold"})))
                    .await,
            );
        }
        "act.answer.recorded" => drop(fx.press(o, 418, &answer(Choice::Option(1), by)).await),
        "act.answer.not-yours" => {
            drop(fx.press(o, 418, &answer(Choice::Option(1), "bea")).await);
        }
        "act.answer.nothing-waits" => {
            drop(fx.press(o, 418, &answer(Choice::Option(9), by)).await);
        }
        "act.answer.words" => {
            drop(
                fx.press(o, fixture::BLUEPRINTED, &answer(Choice::Update, by))
                    .await,
            );
        }
        "act.reply" | "act.pending.refused" => {
            let reply = Press::Reply {
                text: "Show the release too.".to_owned(),
            };
            drop(fx.press(o, fixture::BLUEPRINTED, &reply).await);
            if name == "act.pending.refused" {
                drop(fx.press(o, fixture::BLUEPRINTED, &reply).await);
            }
        }
        "act.refused" => {
            drop(
                fx.press(o, 431, &as_came(PressKind::Retry, json!({"kind": "retry"})))
                    .await,
            );
        }
        "act.close" => drop(fx.close(o, 424, &close(CloseReason::NotPlanned)).await),
        "act.close.refused" => drop(fx.close(o, 440, &close(CloseReason::Completed)).await),
        "act.close.duplicate" => {
            let dup = Close {
                reason: CloseReason::Duplicate,
                of: Some(432),
                note: Some("Same.".to_owned()),
            };
            drop(fx.close(o, 446, &dup).await);
        }
        "text" => drop(
            fx.add_point(o, 444, "An empty list says what to do next.")
                .await,
        ),
        "text.frozen" => {
            drop(
                fx.add_point(o, 428, "The scope step says what is left out.")
                    .await,
            );
        }
        "change" => {
            let change = ChangeAsk {
                title: "Ticket page shows who asked".into(),
                body: "## What\n\nTicket page shows who asked, and when.".into(),
            };
            drop(fx.change(o, 443, &change).await);
        }
        "comment" => {
            let fine = CommentAsk {
                text: "Fine.".into(),
                answers_ask: false,
                key: None,
            };
            drop(fx.comment(o, 432, &fine).await);
        }
        "comment.ask" => {
            let merge = CommentAsk {
                text: "Merge it.".into(),
                answers_ask: false,
                key: None,
            };
            drop(fx.comment(o, 435, &merge).await);
        }
        "file" => {
            let ask = filing("Search results page", None, &["Search index", "Search box"]);
            drop(fx.file(o, &ask).await);
        }
        "file.problem" => {
            drop(
                fx.file(o, &filing("Footer hides the send button", None, &[]))
                    .await,
            );
        }
        "file.epic" => {
            let ask = filing(
                "Ticket wizard asks about scope",
                Some(412),
                &["Scope help text"],
            );
            drop(fx.file(o, &ask).await);
        }
        "report" => drop(fx.report(o, &report("The board is empty")).await),
        "report.refused" => {
            w.set_debug(true, false);
            drop(fx.report(o, &report("The board is empty")).await);
        }
        other => panic!("no such case: {other}"),
    }
    w.last_answer()
        .unwrap_or_else(|| panic!("{name}: the fixture answered nothing"))
}

/// A pin's file: the status, and the body's bytes as they came.
fn pinned(status: u16, body: &[u8]) -> Vec<u8> {
    let mut file = format!("{{\"status\":{status},\"body\":").into_bytes();
    file.extend_from_slice(body);
    file.extend_from_slice(b"}\n");
    file
}

fn path_of(name: &str) -> std::path::PathBuf {
    Path::new(DIR).join(format!("{name}.json"))
}

#[tokio::test(start_paused = true)]
async fn the_fixture_answers_as_its_pins() {
    let write = std::env::var("OBEYA_GOLDEN").is_ok_and(|v| v == "write");
    let names = CASES;
    let mut wrong = Vec::new();
    if write {
        std::fs::create_dir_all(DIR).unwrap();
    }
    for name in names {
        let (status, body) = asked(name).await;
        let got = pinned(status, &body);
        let path = path_of(name);
        if write {
            std::fs::write(&path, &got).unwrap_or_else(|e| panic!("{name}: {e}"));
            continue;
        }
        match std::fs::read(&path) {
            Ok(want) if want == got => {}
            Ok(_) => wrong.push(format!("{name}: the fixture's answer is not its pin")),
            Err(e) => wrong.push(format!("{name}: {e}")),
        }
    }
    // Every file is a case's: a pin no case writes is a case lost.
    for entry in std::fs::read_dir(DIR).unwrap() {
        let file = entry.unwrap().file_name().into_string().unwrap();
        let stem = file.strip_suffix(".json").unwrap_or(&file);
        if !names.contains(&stem) {
            if write {
                std::fs::remove_file(Path::new(DIR).join(&file)).unwrap();
            } else {
                wrong.push(format!("{file}: no case pins it"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{}\nIf the change means to change these answers, regenerate the pins with\n  {REGENERATE}\nand read their diff.",
        wrong.join("\n")
    );
}

#[test]
fn every_case_is_named_once() {
    let mut names = CASES.to_vec();
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all);
}
