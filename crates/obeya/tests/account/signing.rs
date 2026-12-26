//! Which file a person who signs in meets.

use hyper::Method;
use obeya_core::answers::AccountSaid;
use obeya_core::outcomes::{Down, Fail};
use serde_json::json;

use crate::world::{Says, World, account};

fn half() -> AccountSaid {
    AccountSaid {
        account: Some("7".to_owned()),
        code_host: None,
    }
}

/// person-1 by the login alone, with a chat in acme, whom industry then
/// names an account: the world, their earlier cookie and the chat.
async fn person_1() -> (World, String, String) {
    let w = World::new();
    let (cookie, cid) = w.earlier("person-1", "acme").await;
    w.industry.is("one", "person-1", account("7"));
    (w, cookie, cid)
}

#[tokio::test]
async fn who_proves_an_earlier_file_keeps_it_under_any_login() {
    let (w, _, cid) = person_1().await;
    let cookie = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&cookie, "acme", &cid).await, 200);
    // They go by another login now, and nothing more is asked.
    w.industry.is("renamed", "person-9", account("7"));
    let asked = w.industry.asked.lock().unwrap().len();
    let cookie = w.sign_in("renamed").await.cookie();
    assert_eq!(w.industry.asked.lock().unwrap().len(), asked);
    assert_eq!(w.reads(&cookie, "acme", &cid).await, 200);
    // Somebody else has the login they had.
    w.industry.is("next", "person-1", account("8"));
    let next = w.sign_in("next").await.cookie();
    assert_eq!(w.reads(&next, "acme", &cid).await, 404);
}

#[tokio::test]
async fn the_door_goes_the_same_way() {
    let (w, _, cid) = person_1().await;
    let path = format!("/api/f/acme/chats/{cid}");
    assert_eq!(w.at_door("one", &path).await.status, 200);
    assert_eq!(w.numbered(), 1);
    w.industry.is("next", "person-1", account("8"));
    assert_eq!(w.at_door("next", &path).await.status, 404);
}

#[tokio::test]
async fn half_an_account_opens_nothing() {
    let (w, cookie, cid) = person_1().await;
    w.industry.is("half", "person-1", half());
    let r = w.sign_in("half").await;
    assert_eq!(r.status, 502, "{}", r.body);
    assert_eq!(w.numbered(), 0);
    // Whoever was in stays in.
    assert_eq!(w.reads(&cookie, "acme", &cid).await, 200);
}

#[tokio::test]
async fn without_an_account_a_file_that_has_one_stays_shut() {
    let (w, _, _) = person_1().await;
    w.sign_in("one").await.cookie();
    let r = w.sign_in("old-person-1").await;
    assert_eq!(r.status, 502, "{}", r.body);
}

/// What does not prove, and what is done then: 200 is a file of their own.
#[tokio::test(start_paused = true)]
async fn only_a_private_factory_that_answers_proves() {
    let down = |d: Down| Says::Fails(d.into());
    let mut words = Vec::new();
    for (what, says, status) in [
        ("public", Says::Reads("public"), 200),
        ("may not read", Says::MayNotRead, 200),
        ("hidden", Says::Hidden, 200),
        ("away", down(Down::Unreachable), 502),
        ("unreadable", Says::Fails(Fail::Unreadable), 502),
        ("late", Says::Nothing, 502),
        ("another's", Says::Names(account("8")), 502),
        ("nobody's", Says::Names(AccountSaid::default()), 502),
        ("half", Says::Names(half()), 502),
        ("over", down(Down::SignIn), 401),
    ] {
        let (w, cookie, cid) = person_1().await;
        w.industry.says("one", "acme", says);
        let r = w.sign_in("one").await;
        assert_eq!(r.status, status, "{what}: {}", r.body);
        let waits = w.logged("a sign-in waits");
        if status == 200 {
            let new = r.cookie();
            // Asked where the chat is, as who may read there: the file does
            // not have it.
            w.industry.says("one", "acme", Says::Reads("public"));
            assert_eq!(w.reads(&new, "acme", &cid).await, 404, "{what}");
            assert_eq!(w.numbered(), 1, "{what}: a file of their own");
        } else {
            assert_eq!(w.numbered(), 0, "{what}: nothing is made");
        }
        if status == 502 {
            words.push(r.body.clone());
            assert_eq!(waits.len(), 1, "{what}: {waits:?}");
            assert!(waits[0].contains("acme") && !waits[0].contains("person-1"));
        } else {
            assert!(waits.is_empty(), "{what}: {waits:?}");
        }
        // The earlier file is as it was, and so is who was in it.
        assert_eq!(w.reads(&cookie, "acme", &cid).await, 200, "{what}");
        w.industry.says("one", "acme", Says::Reads("private"));
        let new = w.sign_in("one").await.cookie();
        assert_eq!(
            w.reads(&new, "acme", &cid).await,
            200,
            "{what}: proved later"
        );
    }
    // Which reason it was is not said, nor that there is another file.
    let (w, _, _) = person_1().await;
    w.industry.is("half", "person-1", half());
    words.push(w.sign_in("half").await.body);
    words.dedup();
    assert_eq!(words.len(), 1, "{words:?}");
}

#[tokio::test]
async fn one_private_factory_is_enough() {
    let (w, cookie, cid) = person_1().await;
    w.chat(&cookie, "beta").await;
    w.industry
        .says("one", "beta", Says::Fails(Down::Unreachable.into()));
    let cookie = w.sign_in("one").await.cookie();
    assert_eq!(w.reads(&cookie, "acme", &cid).await, 200);
    assert!(w.logged("a sign-in waits").is_empty());
}

#[tokio::test]
async fn a_command_and_a_watched_ticket_are_asked_about_too() {
    for by_command in [true, false] {
        let w = World::new();
        w.industry.is("old", "person-1", AccountSaid::default());
        let cookie = w.sign_in("old").await.cookie();
        if by_command {
            let ask = json!({"name": "mine", "text": "Say it.", "shared": false});
            let r = w
                .call(Method::POST, "/api/f/beta/commands", Some(ask), &cookie)
                .await;
            assert!((200..300).contains(&r.status), "{}", r.body);
        } else {
            // Their file is there from the first thing kept in it on.
            let toured = "/api/f/acme/toured";
            let r = w.call(Method::POST, toured, Some(json!({})), &cookie);
            assert_eq!(r.await.status, 200);
            w.shared(
                "INSERT INTO watch (key, factory, issue, cid)
                 SELECT key, 'beta', 431, 'none' FROM people;",
            );
        }
        w.industry.asked.lock().unwrap().clear();
        w.industry.is("one", "person-1", account("7"));
        w.sign_in("one").await.cookie();
        let asked = w.industry.asked.lock().unwrap().clone();
        assert_eq!(asked, [("one".to_owned(), "beta".to_owned())]);
        assert_eq!(w.count("SELECT count(*) FROM people"), 1, "taken over");
        assert_eq!(w.numbered(), 1);
    }
}

#[tokio::test]
async fn a_factory_taken_out_of_the_settings_is_not_asked() {
    let (w, cookie, _) = person_1().await;
    w.chat(&cookie, "beta").await;
    for f in ["acme", "beta"] {
        w.industry
            .says("one", f, Says::Fails(Down::Unreachable.into()));
    }
    assert_eq!(w.sign_in("one").await.status, 502);
    // Whoever keeps the settings takes out what does not come back.
    let w = w.again(&["beta"]);
    w.industry.is("one", "person-1", account("7"));
    w.industry.says("one", "beta", Says::Hidden);
    w.sign_in("one").await.cookie();
    let asked = w.industry.asked.lock().unwrap().clone();
    assert_eq!(asked, [("one".to_owned(), "beta".to_owned())]);
}

#[tokio::test]
async fn an_industry_that_leaves_the_account_to_the_port_proves_nothing() {
    let w = World::bare();
    let (cookie, cid) = w.earlier("person-1", "acme").await;
    w.industry.is("one", "person-1", account("7"));
    assert_eq!(w.sign_in("one").await.status, 502);
    assert_eq!(w.numbered(), 0);
    assert_eq!(w.reads(&cookie, "acme", &cid).await, 200);
}

#[tokio::test]
async fn an_industry_that_names_no_account_is_logged_once() {
    let w = World::new();
    for login in ["person-1", "person-2"] {
        w.earlier(login, "acme").await;
    }
    let said = w.logged("no account is named");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(!said[0].contains("person-"));
}

/// Each later answer on somebody's access is held against the account that
/// their session was started for.
#[tokio::test]
async fn a_later_answer_for_another_account_ends_the_session() {
    for (what, was, says, status, stays) in [
        ("their own", account("7"), account("7"), 201, true),
        ("another's", account("7"), account("8"), 401, false),
        ("nobody's", account("7"), AccountSaid::default(), 201, true),
        ("half", account("7"), half(), 502, true),
        (
            "a new one",
            AccountSaid::default(),
            account("7"),
            401,
            false,
        ),
        (
            "none as before",
            AccountSaid::default(),
            AccountSaid::default(),
            201,
            true,
        ),
        ("half, of nobody", AccountSaid::default(), half(), 502, true),
    ] {
        let w = World::new();
        w.industry.is("one", "person-1", was);
        w.industry.says("one", "acme", Says::Names(says));
        let cookie = w.sign_in("one").await.cookie();
        let chats = "/api/f/acme/chats";
        let r = w.call(Method::POST, chats, Some(json!({})), &cookie).await;
        assert_eq!(r.status, status, "{what}: {}", r.body);
        let me = w.call(Method::GET, "/api/me", None, &cookie).await;
        assert_eq!(me.status == 200, stays, "{what}");
        // A clearing asks again before it takes anything away.
        if stays {
            w.chat(&cookie, "beta").await;
            w.industry.says("one", "beta", Says::Names(account("8")));
            let ask = json!({"confirm": "clear"});
            let r = w
                .call(Method::POST, "/api/history/clear", Some(ask), &cookie)
                .await;
            assert_eq!(r.status, 401, "{what}: {}", r.body);
        }
    }
}
