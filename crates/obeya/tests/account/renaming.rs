//! A person who signs in under a new login goes by it everywhere at once.

use http_body_util::BodyExt as _;
use hyper::Method;
use serde_json::Value;

use crate::world::{World, account};

/// The login that the fixture's tickets are by.
const AUTHOR: &str = "alice";

/// A ticket of theirs, which waits on nobody, and how it then stands:
/// waiting for a yes, of who made it alone.
const TICKET: u64 = 428;
const WAITS: &str = "not_ready";

#[tokio::test]
async fn an_open_session_goes_by_the_new_login() {
    let w = World::new();
    w.industry.is("one", "person-1", account("7"));
    w.industry.is("later", AUTHOR, account("7"));
    w.industry.is("two", "person-2", account("8"));
    let one = w.sign_in("one").await.cookie();
    let two = w.sign_in("two").await.cookie();
    let page = "/api/f/acme/tickets";
    let r = w.call(Method::GET, page, None, &two).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let mut live = w.live(&one).await;
    let later = w.sign_in("later").await.cookie();
    for (cookie, login) in [(&one, AUTHOR), (&later, AUTHOR), (&two, "person-2")] {
        let me = w.call(Method::GET, "/api/me", None, cookie).await;
        assert_eq!(me.body["login"], login);
    }
    // The stream that was open tells them of what is theirs.
    let waits = WAITS.to_owned();
    w.industry.moved.lock().unwrap().insert(TICKET, waits);
    let r = w.call(Method::GET, page, None, &two).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let needs = async {
        loop {
            let frame = live.frame().await.unwrap().unwrap();
            let said = frame.into_data().unwrap();
            let said = std::str::from_utf8(&said).unwrap().to_owned();
            let data = said.lines().find_map(|l| l.strip_prefix("data: "));
            let news: Value = data.map_or(Value::Null, |d| serde_json::from_str(d).unwrap());
            if news["kind"] == "needs" {
                return news["needs"].clone();
            }
        }
    };
    let limit = std::time::Duration::from_secs(30);
    let needs = tokio::time::timeout(limit, needs).await.unwrap();
    let needs = needs.as_array().unwrap();
    assert!(needs.iter().any(|n| n["n"] == TICKET), "{needs:?}");
}
