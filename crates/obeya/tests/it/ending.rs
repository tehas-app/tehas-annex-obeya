//! Industry as Obeya's parts ask it, through `App`: each of the port's
//! methods reaches the industry it was given, and what it hears there ends
//! a lost sign-in and forgets a lost reader, as `call` and `events` do.

use std::sync::Arc;

use hyper::Method;
use obeya::Fut;
use obeya::asks::{
    ApplyAsk, AsCame, ChangeAsk, Close, CloseReason, CommentAsk, FileAsk, MoveAsk, Place, Press,
    ReleaseKind, ReportAsk, Slot,
};
use obeya::industry::{Answer, Down, Fail, Hint, Industry, NOT_READER, On};
use obeya::memory::LocalMemory;
use obeya::session::Standing;
use obeya::store::Stores;
use obeya::web::App;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::common::{KEY, NOW, Script, TestDir, site};

/// An industry that answers every call with one status and body, as an
/// answer, not an outcome: only the port's reading makes it one. Its
/// stream is refused as that status would refuse it.
struct Says(u16, Value);

impl Industry for Says {
    fn call<'a>(
        &'a self,
        _method: Method,
        _path: &'a str,
        _session: Option<&'a str>,
        _body: Option<Value>,
    ) -> Fut<'a, Result<Answer, Down>> {
        Box::pin(async move {
            Ok(Answer {
                status: self.0,
                body: self.1.clone(),
            })
        })
    }

    fn events<'a>(
        &'a self,
        _session: &'a str,
        _factory: &'a str,
    ) -> Fut<'a, Result<mpsc::Receiver<Hint>, Down>> {
        Box::pin(async move {
            Err(match self.0 {
                401 => Down::SignIn,
                403 => Down::NotReader,
                _ => Down::Unreachable,
            })
        })
    }
}

const PERSON: [&str; 4] = ["take", "me", "sign_out", "access"];
const FACTORY: [&str; 20] = [
    "tickets",
    "releases",
    "ticket",
    "console",
    "flow",
    "may_report",
    "skills",
    "hints",
    "plan",
    "apply",
    "move_unit",
    "prepare",
    "release",
    "press",
    "close",
    "add_point",
    "change",
    "comment",
    "file",
    "report",
];

/// Asks `i` by the method named `name`, as `session` on acme; whether it
/// came to an outcome of `Down`.
async fn ask(i: &dyn Industry, name: &str, session: &str) -> Option<Down> {
    let on = On {
        session,
        factory: "acme",
    };
    let pin = AsCame::of(&json!({"issue": 431}));
    let text = |s: &str| s.to_owned();
    fn down<T>(r: Result<T, Fail>) -> Option<Down> {
        match r {
            Err(Fail::Down(d)) => Some(d),
            _ => None,
        }
    }
    match name {
        "take" => down(i.take("code", "verifier").await),
        "me" => down(i.me(session).await),
        "sign_out" => down(i.sign_out(session).await),
        "access" => down(i.access(on).await),
        "tickets" => down(i.tickets(on).await),
        "releases" => down(i.releases(on).await),
        "ticket" => down(i.ticket(on, 431).await),
        "console" => down(i.console(on, 431, Some(0)).await),
        "flow" => down(i.flow(on, 431).await),
        "may_report" => down(i.may_report(on).await),
        "skills" => down(i.skills(on).await),
        "hints" => i.hints(on).await.err(),
        "plan" => down(i.plan(on).await),
        "apply" => down(
            i.apply(
                on,
                &ApplyAsk {
                    basis: AsCame::of(&Value::Null),
                },
            )
            .await,
        ),
        "move_unit" => down(
            i.move_unit(
                on,
                &MoveAsk {
                    pin,
                    to: Place::Slot(Slot::Next),
                    at: None,
                    basis: None,
                },
            )
            .await,
        ),
        "prepare" => down(i.prepare(on, ReleaseKind::Minor).await),
        "release" => down(i.release(on, ReleaseKind::Patch).await),
        "press" => down(i.press(on, 431, &Press::Reply { text: text("Yes.") }).await),
        "close" => down(
            i.close(
                on,
                431,
                &Close {
                    reason: CloseReason::Completed,
                    of: None,
                    note: None,
                },
            )
            .await,
        ),
        "add_point" => down(i.add_point(on, 431, "One more point.").await),
        "change" => down(
            i.change(
                on,
                431,
                &ChangeAsk {
                    title: text("A title"),
                    body: text("A text."),
                },
            )
            .await,
        ),
        "comment" => down(
            i.comment(
                on,
                431,
                &CommentAsk {
                    text: text("A comment."),
                    answers_ask: false,
                },
            )
            .await,
        ),
        "file" => down(
            i.file(
                on,
                &FileAsk {
                    draft: text("d1"),
                    kind: text("idea"),
                    title: text("A title"),
                    body: text("A text."),
                    epic: None,
                    subs: Vec::new(),
                },
            )
            .await,
        ),
        "report" => down(
            i.report(
                on,
                &ReportAsk {
                    title: text("A title"),
                    expected: text("This."),
                    instead: text("That."),
                    body: text("The flow."),
                },
            )
            .await,
        ),
        other => panic!("no method {other}"),
    }
}

fn app(industry: Says, dir: &TestDir) -> App {
    let stores = Arc::new(Stores::open(&dir.path().join("state")).unwrap());
    let memory = Arc::new(LocalMemory::new(Arc::clone(&stores)));
    App::new(
        site(),
        Arc::new(industry),
        Arc::new(Script::default()),
        memory,
        stores,
        Some(obeya::Secret::new(KEY)),
    )
}

#[tokio::test]
async fn every_method_ends_a_lost_sign_in_but_the_one_without_a_session() {
    let dir = TestDir::new();
    let app = app(Says(401, json!({"error": "The session is over."})), &dir);
    for name in PERSON.iter().chain(FACTORY.iter()) {
        let id = app.sessions.start("alice", "frame-alice", NOW).unwrap();
        let heard = ask(&*app.industry, name, "frame-alice").await;
        if *name == "take" {
            assert_eq!(heard, None, "{name}");
            assert!(app.sessions.get(&id, NOW).is_some(), "{name}");
        } else {
            assert_eq!(heard, Some(Down::SignIn), "{name}");
            assert!(app.sessions.get(&id, NOW).is_none(), "{name}");
        }
    }
}

#[tokio::test]
async fn every_factory_method_forgets_a_lost_reader_and_the_person_stays() {
    let dir = TestDir::new();
    let app = app(Says(403, json!({ "error": NOT_READER })), &dir);
    let id = app.sessions.start("alice", "frame-alice", NOW).unwrap();
    let standing = Standing {
        can_read: true,
        can_file: true,
        allowed: true,
    };
    for name in PERSON.iter().chain(FACTORY.iter()) {
        app.sessions
            .keep_standing(&id, "acme", standing.clone(), NOW);
        let heard = ask(&*app.industry, name, "frame-alice").await;
        let kept = app.sessions.last_standing(&id, "acme");
        if PERSON.contains(name) {
            // No factory's route: a 403 there is a refusal or an answer.
            assert_eq!(heard, None, "{name}");
            assert_eq!(kept, Some(standing.clone()), "{name}");
        } else {
            assert_eq!(heard, Some(Down::NotReader), "{name}");
            assert_eq!(kept, None, "{name}");
        }
        assert!(app.sessions.get(&id, NOW).is_some(), "{name}");
    }
}
