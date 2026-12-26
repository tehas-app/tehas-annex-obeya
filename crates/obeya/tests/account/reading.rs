//! What Obeya reads of the account in industry's answers, over a real
//! socket, and which of its industries answer it.

use std::path::{Path, PathBuf};

use obeya::claim::Named;
use obeya_adapters::industry::http::HttpIndustry;
use obeya_core::answers::{Access, AccountSaid, Me};
use obeya_core::outcomes::{Down, Fail};
use obeya_port::Secret;
use obeya_port::industry::{Industry as _, On};
use obeya_port::store::Account;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use crate::world::{KEY, samples};

/// The header in which industry's door says what it serves, and a value
/// that this Obeya fits.
const APIS_HEADER: &str = "x-industry-apis";
const APIS_SERVED: &str = "obeya=2.2,view-list=2.0,a2ui=2.0,gateway=2.0";

const ON: On<'static> = On {
    session: "frame-person-1",
    factory: "acme",
};

/// Industry over a socket, which answers every ask with `status` and `body`.
async fn answering(status: u16, body: &Value) -> HttpIndustry {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let body = body.to_string();
    tokio::spawn(async move {
        while let Ok((mut conn, _)) = listener.accept().await {
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(conn.read_u8().await.unwrap());
            }
            let answer = format!(
                "HTTP/1.1 {status} X\r\n{APIS_HEADER}: {APIS_SERVED}\r\nconnection: close\r\n\
                 content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            );
            conn.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    HttpIndustry::new(&base, "http://industry.example.org", Secret::new(KEY)).unwrap()
}

fn sample(name: &str) -> Value {
    let text = std::fs::read_to_string(samples().join(name)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn account() -> Named {
    Named::Account(Account::read("github.com", "1").unwrap())
}

/// `v` with `with` in place of its account and code host.
fn naming(v: &Value, with: &Value) -> Value {
    let mut v = v.clone();
    let doc = v.as_object_mut().unwrap();
    doc.remove("account");
    doc.remove("code_host");
    doc.extend(with.as_object().unwrap().clone());
    v
}

#[tokio::test]
async fn both_answers_name_the_account() {
    let (me, on) = (sample("who.json"), sample("who.factory.json"));
    for (with, want) in [
        (
            json!({"account": "1", "code_host": "github.com"}),
            account(),
        ),
        // An industry before `obeya` 2.2.
        (json!({}), Named::Nobody),
        (json!({"account": "1"}), Named::Unclear),
        (json!({"code_host": "github.com"}), Named::Unclear),
        (
            json!({"account": 1, "code_host": "github.com"}),
            Named::Unclear,
        ),
        (json!({"account": null, "code_host": null}), Named::Unclear),
        (
            json!({"account": "1", "code_host": ["github.com"]}),
            Named::Unclear,
        ),
        (
            json!({"account": "", "code_host": "github.com"}),
            Named::Unclear,
        ),
    ] {
        let i = answering(200, &naming(&me, &with)).await;
        let said = i.me(ON.session).await.unwrap();
        assert_eq!(said.login, "jules");
        assert_eq!(Named::of(&said.said), want, "who, {with}");
        let i = answering(200, &naming(&on, &with)).await;
        let (access, said) = i.access_named(ON).await.unwrap();
        assert!(matches!(access, Access::Granted(st) if st.can_read));
        assert_eq!(Named::of(&said), want, "who of a factory, {with}");
        // The answer without the name reads as it does.
        assert!(matches!(i.access(ON).await, Ok(Access::Granted(_))));
    }
    // The samples as they are.
    let i = answering(200, &on).await;
    assert_eq!(Named::of(&i.access_named(ON).await.unwrap().1), account());
}

#[tokio::test]
async fn an_answer_that_is_no_yes_names_nobody() {
    for (status, body) in [
        (401, json!({"error": "over"})),
        (403, json!({"error": "no"})),
        (404, json!({"error": "no"})),
        (500, json!({"error": "failed"})),
        (200, json!({"account": "1", "code_host": "github.com"})),
    ] {
        let i = answering(status, &body).await;
        let plain = i.access(ON).await;
        let named = i.access_named(ON).await;
        match (plain, named) {
            (Ok(a), Ok((b, said))) => {
                assert_eq!(format!("{a:?}"), format!("{b:?}"), "{status}");
                assert_eq!(said, AccountSaid::default(), "{status}");
            }
            (Err(a), Err(b)) => assert_eq!(a, b, "{status}"),
            (a, b) => panic!("{status}: {a:?} and {b:?}"),
        }
    }
    let i = answering(401, &json!({"error": "over"})).await;
    assert_eq!(
        i.access_named(ON).await.err(),
        Some(Fail::Down(Down::SignIn))
    );
}

fn rust_files(of: &Path, into: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(of).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, into);
        } else if p.extension().is_some_and(|x| x == "rs") {
            into.push(p);
        }
    }
}

/// An industry of the program that left the account to the port's default
/// would name nobody, and nobody's file would ever come to their account.
#[test]
fn every_industry_of_the_program_names_the_account_itself() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for c in std::fs::read_dir(crates).unwrap() {
        let src = c.unwrap().path().join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    let mut found = Vec::new();
    for f in files.iter().filter(|f| !f.ends_with("tests.rs")) {
        let text = std::fs::read_to_string(f).unwrap();
        for part in text.split("\nimpl Industry for ").skip(1) {
            let name = part.split_whitespace().next().unwrap().to_owned();
            let body = part.split("\n}\n").next().unwrap();
            assert!(body.contains("fn access_named<"), "{name} names nobody");
            found.push(name);
        }
    }
    found.sort();
    assert_eq!(found, ["Ending", "FixtureIndustry", "HttpIndustry"]);
}

#[test]
fn a_person_without_an_account_reads_as_before() {
    let me: Me = serde_json::from_value(json!({"login": "jules"})).unwrap();
    assert_eq!(me.said, AccountSaid::default());
}
