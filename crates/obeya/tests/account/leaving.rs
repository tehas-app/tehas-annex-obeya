//! What a person removes goes out of the copy of the store from before too:
//! where a press could not reach it, it is done all the same and they hear how
//! long the copy is kept, and the next press goes on with it.

use hyper::Method;
use obeya_core::bridge::day_said;
use serde_json::{Value, json};

use crate::world::{Got, Says, World, account};

const CID: &str = "h2j4k6m8n";
const OTHER_CID: &str = "p3q5r7s9t";
const TEXT: &str = "Wombats walk at dusk.";
const OTHER_TEXT: &str = "Numbats nap at noon.";

/// person-1 and person-2, whose things are in the copy, and the cookies of
/// both.
async fn two() -> (World, String, String) {
    let w = World::raised(&[("person-1", CID, TEXT), ("person-2", OTHER_CID, OTHER_TEXT)]);
    let one = w.sign_in("old-person-1").await.cookie();
    let two = w.sign_in("old-person-2").await.cookie();
    for word in [CID, OTHER_CID, TEXT, OTHER_TEXT] {
        assert!(w.copy_holds(word), "{word}");
    }
    (w, one, two)
}

async fn removes(w: &World, cookie: &str, cid: &str) -> Got {
    let path = format!("/api/f/acme/chats/{cid}");
    let ask = json!({"log": false, "answers_ask": false});
    w.call(Method::DELETE, &path, Some(ask), cookie).await
}

async fn clears(w: &World, cookie: &str) -> Got {
    let ask = json!({"confirm": "clear"});
    let path = "/api/f/acme/history/clear";
    w.call(Method::POST, path, Some(ask), cookie).await
}

async fn unshares(w: &World, cookie: &str) -> Got {
    let ask = json!({"shared": false});
    let path = "/api/f/acme/commands/check";
    w.call(Method::PATCH, path, Some(ask), cookie).await
}

/// It is done, and they hear of the copy and its last day.
fn is_done_but_for_the_copy(w: &World, r: &Got, words: &str, it: &str) {
    assert_eq!(r.status, 200, "{}", r.body);
    let day = day_said(w.count("SELECT at FROM copied") + 30 * 86_400_000);
    let want = format!("{words} A safety copy may still hold {it} until {day}.");
    assert_eq!(r.body["notice"], want, "{}", r.body);
}

fn is_removed(w: &World, r: &Got) {
    is_done_but_for_the_copy(w, r, "The chat is removed.", "it");
    assert_eq!(r.body["removed"], true);
}

/// The chat is not here, and the copy may have something of theirs.
fn is_not_here(w: &World, r: &Got) {
    assert_eq!(r.status, 404, "{}", r.body);
    let day = day_said(w.count("SELECT at FROM copied") + 30 * 86_400_000);
    let want = format!(
        "This chat is not here. A safety copy may still hold something of yours until {day}."
    );
    assert_eq!(r.body, json!({"error": want, "notice": want}));
}

fn is_deleted(w: &World, r: &Got) {
    is_done_but_for_the_copy(w, r, "The command is removed.", "it");
    assert_eq!(r.body["removed"], true);
}

fn is_unshared(w: &World, r: &Got) {
    is_done_but_for_the_copy(w, r, "The command is no longer shared.", "it");
}

#[tokio::test]
async fn a_removed_chat_goes_out_of_the_copy_at_the_next_press() {
    let (w, one, _) = two().await;
    w.copy_is(0o400);
    is_removed(&w, &removes(&w, &one, CID).await);
    assert_eq!(w.reads(&one, "acme", CID).await, 404, "the chat is gone");
    is_not_here(&w, &removes(&w, &one, CID).await);
    assert!(w.copy_holds(CID));
    w.copy_is(0o600);
    assert_eq!(removes(&w, &one, CID).await.status, 404);
    assert!(!w.copy_holds(CID));
    assert_eq!(removes(&w, &one, "aaaaaaaaa").await.status, 404);
}

#[tokio::test]
async fn a_cleared_history_goes_out_of_the_copy_at_the_next_press() {
    let (w, one, _) = two().await;
    w.copy_is(0o400);
    is_done_but_for_the_copy(
        &w,
        &clears(&w, &one).await,
        "Your chats in acme are removed.",
        "them",
    );
    assert_eq!(w.reads(&one, "acme", CID).await, 404, "the chat is gone");
    is_done_but_for_the_copy(
        &w,
        &clears(&w, &one).await,
        "Your chats in acme are removed.",
        "them",
    );
    assert!(w.copy_holds(CID));
    w.copy_is(0o600);
    assert_eq!(clears(&w, &one).await.status, 200);
    assert!(!w.copy_holds(CID));
}

#[tokio::test]
async fn a_text_no_longer_shared_goes_out_of_the_copy_at_the_next_press() {
    let (w, one, _) = two().await;
    w.copy_is(0o400);
    is_unshared(&w, &unshares(&w, &one).await);
    is_unshared(&w, &unshares(&w, &one).await);
    // The same where the command itself is gone.
    w.forgets_command("person-1");
    is_unshared(&w, &unshares(&w, &one).await);
    let path = "/api/f/acme/commands/check";
    is_deleted(&w, &w.call(Method::DELETE, path, None, &one).await);
    assert!(w.copy_holds(TEXT));
    w.copy_is(0o600);
    assert_eq!(unshares(&w, &one).await.status, 404);
    assert!(!w.copy_holds(TEXT));
    let r = w.call(Method::DELETE, path, None, &one).await;
    assert_eq!(r.status, 404, "{}", r.body);
}

/// What is left of one person's is not another's to hear of, by any press.
#[tokio::test]
async fn nobody_hears_of_what_is_left_of_anothers() {
    let (w, one, two) = two().await;
    w.copy_is(0o400);
    is_removed(&w, &removes(&w, &two, OTHER_CID).await);
    is_unshared(&w, &unshares(&w, &two).await);
    assert_eq!(removes(&w, &one, "aaaaaaaaa").await.status, 404);
    let path = "/api/f/acme/commands/nothing";
    let r = w.call(Method::DELETE, path, None, &one).await;
    assert_eq!(r.status, 404, "{}", r.body);
    // Their press takes it out all the same, once it can.
    w.copy_is(0o600);
    assert_eq!(removes(&w, &one, "aaaaaaaaa").await.status, 404);
    assert!(!w.copy_holds(OTHER_CID) && !w.copy_holds(OTHER_TEXT));
    assert!(w.copy_holds(CID) && w.copy_holds(TEXT), "theirs stay");
}

/// Once something is gone that a copy which cannot be read may hold, it may
/// hold something of everybody's. Before that, all that the copy has is in
/// the store too.
#[tokio::test]
async fn a_copy_that_cannot_be_read_is_never_said_to_hold_nothing() {
    let (w, one, two) = two().await;
    w.copy_is(0o000);
    assert_eq!(removes(&w, &one, "aaaaaaaaa").await.status, 404);
    is_removed(&w, &removes(&w, &two, OTHER_CID).await);
    for cookie in [&one, &two] {
        is_not_here(&w, &removes(&w, cookie, "aaaaaaaaa").await);
    }
    w.copy_is(0o600);
    assert_eq!(removes(&w, &one, "aaaaaaaaa").await.status, 404);
}

/// The copy knows a file by the login it had. It is found there for the
/// account that the file has gone to.
#[tokio::test]
async fn what_was_there_before_an_account_goes_out_of_the_copy_too() {
    let (w, _, _) = two().await;
    w.industry.is("one", "person-1", account("7"));
    let one = w.sign_in("one").await.cookie();
    assert_eq!(w.numbered(), 1);
    // Under a new login too.
    w.industry.is("one-later", "person-9", account("7"));
    let later = w.sign_in("one-later").await.cookie();
    assert_eq!(w.reads(&later, "acme", CID).await, 200);
    w.copy_is(0o400);
    is_removed(&w, &removes(&w, &later, CID).await);
    is_not_here(&w, &removes(&w, &one, CID).await);
    is_unshared(&w, &unshares(&w, &later).await);
    w.copy_is(0o600);
    assert_eq!(removes(&w, &later, CID).await.status, 404);
    assert!(!w.copy_holds(CID) && !w.copy_holds(TEXT));
}

/// A clearing says what it cleared: all of a person's chats, or those of the
/// factories they may read now.
#[tokio::test]
async fn a_clearing_names_what_it_cleared() {
    let (w, one, _) = two().await;
    w.copy_is(0o400);
    w.chat(&one, "beta").await;
    let all = async |cookie: &str| {
        let ask = json!({"confirm": "clear"});
        let path = "/api/history/clear";
        w.call(Method::POST, path, Some(ask), cookie).await
    };
    w.industry.says("old-person-1", "beta", Says::MayNotRead);
    let r = all(&one).await;
    is_done_but_for_the_copy(&w, &r, "Your chats in acme are removed.", "them");
    assert_eq!(r.body["left"], true);
    // Nothing is left there, and what is in beta may not go.
    let r = all(&one).await;
    let words = "You have no chats to clear here.";
    is_done_but_for_the_copy(&w, &r, words, "something of yours");
    w.industry
        .says("old-person-1", "beta", Says::Reads("private"));
    w.chat(&one, "acme").await;
    let r = all(&one).await;
    is_done_but_for_the_copy(&w, &r, "Your chats are removed.", "them");
    assert_eq!(r.body["left"], false);
}

/// The person's own command goes too, though the copy still has its text.
#[tokio::test]
async fn a_command_is_deleted_though_the_copy_holds_its_text() {
    let (w, one, _) = two().await;
    w.copy_is(0o400);
    let path = "/api/f/acme/commands/check";
    let r = w.call(Method::DELETE, path, None, &one).await;
    is_deleted(&w, &r);
    let state = w.call(Method::GET, "/api/f/acme/state", None, &one).await;
    let all = state.body["commands"].as_array().unwrap().clone();
    let own = |c: &&Value| c["builtin"] == false && c["by"] != "person-2";
    assert_eq!(all.iter().filter(own).count(), 0, "{all:?}");
}

/// Ending a sharing and removing a shared command are each done at the first
/// press, also when the copy, which nobody could write, goes at that moment:
/// its day was past by then, or comes while the press is under way.
#[tokio::test]
async fn a_command_is_done_with_when_the_copy_goes_at_that_moment() {
    for removes in [false, true] {
        for was_past in [true, false] {
            let (w, one, two) = two().await;
            w.copy_is(0o400);
            match was_past {
                true => w.day(31),
                // The shared file has it no longer, and the copy still.
                false => w.day_comes_before("others_commands", 31),
            }
            let r = match removes {
                true => {
                    let path = "/api/f/acme/commands/check";
                    w.call(Method::DELETE, path, None, &one).await
                }
                false => unshares(&w, &one).await,
            };
            let what = (removes, was_past);
            assert_eq!(r.status, 200, "{what:?}: {}", r.body);
            assert!(r.body["notice"].is_null(), "{what:?}: {}", r.body);
            assert!(!w.state().join("obeya.db.before-2").exists(), "{what:?}");
            let state = w.call(Method::GET, "/api/f/acme/state", None, &two).await;
            let all = state.body["commands"].as_array().unwrap().clone();
            assert!(all.iter().all(|c| c["by"] != "person-1"), "{all:?}");
        }
    }
}

/// What is done to the shared file itself is not said done where it is not.
#[tokio::test]
async fn a_command_that_is_still_shared_is_not_said_unshared() {
    let (w, one, _) = two().await;
    w.copy_is(0o400);
    w.shared(
        "CREATE TRIGGER kept BEFORE DELETE ON commands
         BEGIN SELECT RAISE(ABORT, 'kept'); END;",
    );
    // Something else of theirs is left in the copy.
    is_removed(&w, &removes(&w, &one, CID).await);
    let path = "/api/f/acme/commands/check";
    for r in [
        unshares(&w, &one).await,
        w.call(Method::DELETE, path, None, &one).await,
    ] {
        assert_eq!(r.status, 500, "{}", r.body);
        assert!(r.body["notice"].is_null());
    }
}

/// No chat has such an id, so nothing of it can be left anywhere; and to
/// share what is not there is no removal.
#[tokio::test]
async fn what_never_was_is_not_here() {
    let (w, one, _) = two().await;
    w.copy_is(0o000);
    for cid in ["aaaaaaaa", "123456789", "AAAAAAAAA"] {
        assert_eq!(removes(&w, &one, cid).await.status, 404, "{cid}");
    }
    let ask = json!({"shared": true});
    let path = "/api/f/acme/commands/nothing";
    let r = w.call(Method::PATCH, path, Some(ask), &one).await;
    assert_eq!(r.status, 404, "{}", r.body);
}

/// To look through the copy takes its time. Whoever presses on a command
/// that is not there, once a look is due, holds up nobody that is served
/// meanwhile.
#[tokio::test]
async fn a_press_on_a_command_that_is_not_there_keeps_nobody_waiting() {
    let (w, one, two) = two().await;
    let w = std::sync::Arc::new(w);
    let copy = rusqlite::Connection::open(w.state().join("obeya.db.before-2")).unwrap();
    for (method, ask, whose, cid) in [
        (Method::PATCH, Some(json!({"shared": false})), &one, CID),
        (Method::DELETE, None, &two, OTHER_CID),
    ] {
        // A look that failed, and what was in the way is gone.
        w.copy_is(0o000);
        is_removed(&w, &removes(&w, whose, cid).await);
        w.copy_is(0o600);
        copy.execute_batch("BEGIN EXCLUSIVE").unwrap();
        let (of, one) = (std::sync::Arc::clone(&w), one.clone());
        let press = tokio::spawn(async move {
            let path = "/api/f/acme/commands/nothing";
            of.call(method, path, ask, &one).await
        });
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
        let me = w.call(Method::GET, "/api/me", None, &two).await;
        assert_eq!(me.status, 200);
        assert!(!press.is_finished(), "it waits for the copy");
        copy.execute_batch("COMMIT").unwrap();
        assert_eq!(press.await.unwrap().status, 404);
    }
}

/// How the list of the page shows the person's own command `name`: shared or
/// not, None when it is not in it.
async fn listed(w: &World, cookie: &str, name: &str) -> Option<bool> {
    let state = w.call(Method::GET, "/api/f/acme/state", None, cookie).await;
    let all = state.body["commands"].as_array().unwrap().clone();
    let mine = |c: &&Value| c["builtin"] == false && c["name"] == name && c["by"] != "person-2";
    all.iter().find(mine).map(|c| c["shared"] == true)
}

/// The page offers to share what the list shows as not shared. A press that
/// did not end the sharing leaves it shown as shared, so the next one is the
/// same press, and no text goes to the team by it.
#[tokio::test]
async fn a_sharing_that_did_not_end_is_shown_as_shared() {
    let (w, one, _) = two().await;
    w.shared(
        "CREATE TRIGGER kept BEFORE DELETE ON commands
         BEGIN SELECT RAISE(ABORT, 'kept'); END;",
    );
    assert_eq!(unshares(&w, &one).await.status, 500);
    assert_eq!(listed(&w, &one, "check").await, Some(true));
    w.shared("DROP TRIGGER kept;");
    // Done, though the copy holds it: the list says so at once.
    w.copy_is(0o400);
    is_unshared(&w, &unshares(&w, &one).await);
    assert_eq!(listed(&w, &one, "check").await, Some(false));
    let theirs = "SELECT count(*) FROM commands WHERE by = 'person-1'";
    assert_eq!(w.count(theirs), 0);
}

/// Somebody who came after the update deletes a command of theirs that was
/// never shared, though the copy cannot be read.
#[tokio::test]
async fn a_command_that_was_never_shared_is_deleted_whatever_the_copy_is() {
    let (w, one, _) = two().await;
    w.industry.is("three", "person-3", account("9"));
    let three = w.sign_in("three").await.cookie();
    w.copy_is(0o000);
    let own = json!({"name": "own", "text": "Not shared.", "shared": false});
    let path = "/api/f/acme/commands";
    // Before anything is gone that the copy has, and after it.
    for is_after in [false, true] {
        let r = w.call(Method::POST, path, Some(own.clone()), &three).await;
        assert_eq!(r.status, 201, "{}", r.body);
        assert_eq!(listed(&w, &three, "own").await, Some(false));
        if is_after {
            is_removed(&w, &removes(&w, &one, CID).await);
        }
        let it = format!("{path}/own");
        let r = w.call(Method::DELETE, &it, None, &three).await;
        assert_eq!(r.status, 200, "{}", r.body);
        assert_eq!(r.body["notice"].is_null(), !is_after, "{}", r.body);
        assert_eq!(listed(&w, &three, "own").await, None);
    }
}

/// The first press fails at each place where it can: in the shared file, at
/// the copy, and in the person's own file. The button is what the list shows,
/// and pressed again it never gives the text back to the team.
#[tokio::test]
async fn a_second_press_never_shares_a_text_again() {
    let kept = "CREATE TRIGGER kept BEFORE DELETE ON commands
                BEGIN SELECT RAISE(ABORT, 'kept'); END;";
    let own = "CREATE TRIGGER kept BEFORE UPDATE ON commands
               BEGIN SELECT RAISE(ABORT, 'kept'); END;
               CREATE TRIGGER kept_too BEFORE INSERT ON commands
               BEGIN SELECT RAISE(ABORT, 'kept'); END;";
    for place in ["the shared file", "the copy", "their own file"] {
        let (w, one, two) = two().await;
        let theirs = {
            let db = w.is_written("person-1");
            db.execute_batch("ROLLBACK").unwrap();
            db
        };
        match place {
            "the shared file" => w.shared(kept),
            "the copy" => w.copy_is(0o400),
            _ => theirs.execute_batch(own).unwrap(),
        }
        // What the other one sees of person-1's text.
        let is_with_the_team = async || {
            let state = w.call(Method::GET, "/api/f/acme/state", None, &two).await;
            let all = state.body["commands"].as_array().unwrap().clone();
            all.iter().any(|c| c["text"] == TEXT)
        };
        assert!(is_with_the_team().await);
        let mut was_ended = false;
        for press in 0..4 {
            if press == 2 {
                // What was in the way is gone.
                match place {
                    "the shared file" => w.shared("DROP TRIGGER kept;"),
                    "the copy" => w.copy_is(0o600),
                    _ => theirs
                        .execute_batch("DROP TRIGGER kept; DROP TRIGGER kept_too;")
                        .unwrap(),
                }
            }
            // The list says what is true for them, or that there is a press
            // left to make; it offers no sharing of what a press just ended.
            let shows = listed(&w, &one, "check").await.unwrap();
            if !shows {
                break;
            }
            let r = unshares(&w, &one).await;
            assert!([200, 500].contains(&r.status), "{place}: {}", r.body);
            let is_there = is_with_the_team().await;
            assert!(!(was_ended && is_there), "{place}: shared again");
            was_ended |= !is_there;
            if r.status == 200 {
                assert!(!is_there, "{place}: it is said to be ended");
                assert_eq!(listed(&w, &one, "check").await, Some(false), "{place}");
            }
        }
        assert!(was_ended, "{place}");
        assert_eq!(listed(&w, &one, "check").await, Some(false), "{place}");
        assert!(!is_with_the_team().await, "{place}");
    }
}
