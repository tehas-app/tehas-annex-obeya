//! A shared command is somebody else's by whose file it is from, and not by
//! the login it shows.

use hyper::Method;
use serde_json::json;

use crate::world::{World, account};

#[tokio::test]
async fn a_command_of_the_one_before_with_a_login_is_not_the_next_ones() {
    let w = World::new();
    w.industry.is("one", "person-1", account("7"));
    w.industry.is("two", "person-1", account("8"));
    let one = w.sign_in("one").await.cookie();
    let ask = json!({"name": "check", "text": "Check it.", "shared": true});
    let path = "/api/f/acme/commands";
    let r = w.call(Method::POST, path, Some(ask), &one).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let two = w.sign_in("two").await.cookie();
    let named = |r: &crate::world::Got| {
        let all = r.body["commands"].as_array().unwrap().iter();
        all.filter(|c| c["name"] == "check").count()
    };
    for cookie in [&one, &two] {
        let r = w.call(Method::GET, "/api/f/acme/state", None, cookie).await;
        assert_eq!(named(&r), 1, "{}", r.body);
    }
    // The helper finds it for the next one too.
    let cid = w.chat(&two, "acme").await;
    let at = format!("/api/f/acme/chats/{cid}");
    let chat = w.call(Method::GET, &at, None, &two).await;
    let version = chat.body["chat"]["version"].clone();
    let ask = json!({"text": "/check", "files": [], "version": version});
    let r = w
        .call(Method::POST, &format!("{at}/say"), Some(ask), &two)
        .await;
    assert!((200..300).contains(&r.status), "{}", r.body);
    w.app.settled().await;
    let chat = w.call(Method::GET, &at, None, &two).await;
    assert!(
        !chat.body.to_string().contains("There is no command"),
        "{}",
        chat.body
    );
}
