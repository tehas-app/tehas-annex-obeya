//! A ticket's news goes by a yes of the session that is there, and not by
//! one that was said for who had the file before.

use std::time::Duration;

use hyper::Method;

use crate::world::{Says, World, account};

/// Three of the fixture's tickets that nobody works on, in the order that
/// their news comes.
const FIRST: u64 = 428;
const BETWEEN: u64 = 443;
const LAST: u64 = 444;

/// The chat of `cookie` about ticket `n`, opened, its first answer given.
async fn open(w: &World, cookie: &str, n: u64) -> String {
    let path = format!("/api/f/acme/t/{n}");
    let r = w.call(Method::GET, &path, None, cookie).await;
    assert_eq!(r.status, 200, "{}", r.body);
    w.app.settled().await;
    r.body["chat"]["cid"].as_str().unwrap().to_owned()
}

/// What the chat `cid` of `cookie` says, line by line.
async fn lines(w: &World, cookie: &str, cid: &str) -> Vec<String> {
    let path = format!("/api/f/acme/chats/{cid}");
    let r = w.call(Method::GET, &path, None, cookie).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let lines = r.body["lines"].as_array().unwrap();
    let text = |l: &serde_json::Value| l["text"].as_str().unwrap().to_owned();
    lines.iter().map(text).collect()
}

fn asked(w: &World, frame: &str) -> usize {
    let asked = w.industry.asked.lock().unwrap();
    asked.iter().filter(|(f, _)| f == frame).count()
}

#[tokio::test]
async fn a_yes_does_not_go_with_the_file_to_an_account() {
    let w = World::new();
    let (one, _) = w.earlier("person-1", "acme").await;
    let (two, _) = w.earlier("person-2", "acme").await;
    let (first, last) = (open(&w, &one, FIRST).await, open(&w, &one, LAST).await);
    open(&w, &two, BETWEEN).await;
    let page = "/api/f/acme/tickets";
    let r = w.call(Method::GET, page, None, &one).await;
    assert_eq!(r.status, 200, "{}", r.body);
    w.app.settled().await;
    let before = (lines(&w, &one, &first).await, lines(&w, &one, &last).await);
    // One piece of news: a chat of person-1's, one of person-2's, for whom
    // industry's answer takes a while, and another of person-1's.
    w.industry.says("old-person-2", "acme", Says::Waits);
    let asks = asked(&w, "old-person-2");
    for n in [FIRST, BETWEEN, LAST] {
        let mut moved = w.industry.moved.lock().unwrap();
        moved.insert(n, "in_review".to_owned());
    }
    w.call(Method::GET, page, None, &one).await;
    for _ in 0..5_000 {
        if asked(&w, "old-person-2") > asks {
            break;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert!(asked(&w, "old-person-2") > asks, "industry is asked");
    // Meanwhile the file goes to person-1's account, who may no longer read.
    w.industry.is("one", "person-1", account("7"));
    let one = w.sign_in("one").await.cookie();
    assert_eq!(w.numbered(), 1);
    w.industry.says("one", "acme", Says::MayNotRead);
    w.industry.yes.add_permits(20);
    w.app.settled().await;
    w.industry.says("one", "acme", Says::Reads("private"));
    assert_eq!(lines(&w, &one, &first).await.len(), before.0.len() + 1);
    assert_eq!(lines(&w, &one, &last).await, before.1);
}
