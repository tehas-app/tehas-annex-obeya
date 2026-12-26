//! An earlier file goes to an account that was first met under its login, and
//! to nobody who took that login later.

use hyper::Method;
use obeya_core::answers::AccountSaid;
use obeya_core::outcomes::Down;
use serde_json::json;

use crate::world::{Got, Says, World, account};

const CID: &str = "h2j4k6m8n";
const NEXT_CID: &str = "h2j4k6m8p";

/// person-1 has the chat `CID` from before accounts and is not back yet.
/// Account 8 was met as person-2, and has the login person-1 now.
async fn a_login_changed_hands() -> World {
    let w = World::raised(&[("person-1", CID, "Wombats walk at dusk.")]);
    w.industry.is("mate", "person-2", account("8"));
    w.sign_in("mate").await.cookie();
    w.industry.is("mate-now", "person-1", account("8"));
    w
}

async fn comes(w: &World, frame: &str) -> String {
    let r: Got = w.sign_in(frame).await;
    r.cookie()
}

/// The file is as it was, for its login: once the other one goes by theirs
/// again, it opens.
async fn nothing_is_lost(w: &World) {
    comes(w, "mate").await;
    let old = comes(w, "old-person-1").await;
    assert_eq!(w.reads(&old, "acme", CID).await, 200);
}

#[tokio::test]
async fn whoever_takes_a_login_later_meets_nothing_of_who_had_it() {
    let w = a_login_changed_hands().await;
    // They may read the private factory, so it would prove them.
    let asked = w.industry.asked.lock().unwrap().len();
    for _ in 0..3 {
        let mate = comes(&w, "mate-now").await;
        assert_eq!(w.reads(&mate, "acme", CID).await, 404);
        let list = w.call(Method::GET, "/api/f/acme/state", None, &mate).await;
        assert_eq!(list.body["chats"], json!([]));
    }
    assert_eq!(w.numbered(), 1);
    // What the three reads of a chat asked, and no factory about the file.
    let now = w.industry.asked.lock().unwrap().len();
    assert!(now - asked <= 3, "{} asks", now - asked);
    nothing_is_lost(&w).await;
}

#[tokio::test]
async fn whoever_clears_their_own_chats_first_meets_nothing_either() {
    let w = World::raised(&[("person-1", CID, "Wombats walk at dusk.")]);
    w.industry.is("mate", "person-2", account("8"));
    let mate = comes(&w, "mate").await;
    w.chat(&mate, "acme").await;
    w.industry.is("mate-now", "person-1", account("8"));
    let mate = comes(&w, "mate-now").await;
    assert_eq!(w.reads(&mate, "acme", CID).await, 404);
    let ask = json!({"confirm": "clear"});
    let r = w.call(Method::POST, "/api/history/clear", Some(ask), &mate);
    assert_eq!(r.await.status, 200);
    for _ in 0..2 {
        let mate = comes(&w, "mate-now").await;
        assert_eq!(w.reads(&mate, "acme", CID).await, 404);
    }
    nothing_is_lost(&w).await;
}

/// Not proved at first and then renamed: back under the first login they
/// may still prove it, in letters of any case.
#[tokio::test]
async fn whoever_comes_back_to_their_first_login_gets_their_file() {
    let w = World::raised(&[("person-1", CID, "Wombats walk at dusk.")]);
    let may_not = |frame: &str| w.industry.says(frame, "acme", Says::MayNotRead);
    w.industry.is("one", "person-1", account("7"));
    may_not("one");
    comes(&w, "one").await;
    w.industry.is("renamed", "person-9", account("7"));
    comes(&w, "renamed").await;
    w.industry.is("back", "Person-1", account("7"));
    may_not("back");
    comes(&w, "back").await;
    w.industry.says("back", "acme", Says::Reads("private"));
    let one = comes(&w, "back").await;
    assert_eq!(w.reads(&one, "acme", CID).await, 200);
}

/// A sign-in that is told to try again meets nobody: it notes no first
/// login, neither a right one nor a wrong one.
#[tokio::test]
async fn a_sign_in_that_is_put_off_is_no_first_one() {
    let w = World::raised(&[
        ("person-1", CID, "Wombats walk at dusk."),
        ("person-2", NEXT_CID, "Emus run at dawn."),
    ]);
    w.industry.is("early", "person-1", account("8"));
    w.industry
        .says("early", "acme", Says::Fails(Down::Unreachable.into()));
    assert_eq!(w.sign_in("early").await.status, 502);
    assert_eq!(
        w.count("SELECT count(*) FROM people WHERE met IS NOT NULL"),
        0
    );
    w.industry.is("now", "person-2", account("8"));
    let now = comes(&w, "now").await;
    assert_eq!(w.reads(&now, "acme", NEXT_CID).await, 200);
    assert_eq!(w.reads(&now, "acme", CID).await, 404);
}

/// An industry that names no account for a while changes no first login.
#[tokio::test]
async fn a_while_without_accounts_makes_nobody_the_first() {
    let w = World::raised(&[
        ("person-1", CID, "Wombats walk at dusk."),
        ("person-2", NEXT_CID, "Emus run at dawn."),
    ]);
    w.industry.is("mate", "person-3", account("8"));
    w.industry.is("two", "person-2", account("7"));
    w.industry.says("two", "acme", Says::MayNotRead);
    for frame in ["mate", "two"] {
        comes(&w, frame).await;
    }
    // As who goes by the login alone, both meet what the login has.
    for frame in ["mate-old", "two-old"] {
        let login = if frame == "two-old" {
            "person-2"
        } else {
            "person-1"
        };
        w.industry.is(frame, login, AccountSaid::default());
    }
    assert_eq!(w.sign_in("mate-old").await.status, 200);
    // Whose login shows on a file with an account is told to come again.
    assert_eq!(w.sign_in("two-old").await.status, 502);
    w.industry.is("mate-now", "person-1", account("8"));
    let mate = comes(&w, "mate-now").await;
    assert_eq!(w.reads(&mate, "acme", CID).await, 404);
    w.industry.says("two", "acme", Says::Reads("private"));
    let two = comes(&w, "two").await;
    assert_eq!(w.reads(&two, "acme", NEXT_CID).await, 200);
}

/// A file that opens and does not read ends the sign-in of whoever has the
/// login now, and who keeps the store is told, without a name.
#[tokio::test]
async fn an_earlier_file_that_does_not_read_is_said_in_the_log() {
    let w = World::raised(&[("person-1", CID, "Wombats walk at dusk.")]);
    for file in std::fs::read_dir(w.state().join("people")).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|x| x == "db") {
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch("DROP TABLE recent;").unwrap();
        }
    }
    w.industry.is("one", "person-1", account("7"));
    let r = w.sign_in("one").await;
    assert_eq!(r.status, 500, "{}", r.body);
    let said = w.logged("a sign-in failed");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(!said[0].contains("person-1") && !said[0].contains('7'));
}
