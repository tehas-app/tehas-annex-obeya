//! The store was put back to its copy, served by an earlier Obeya, and this
//! one has it again. A file that an account took over is that account's then
//! as before, on whichever day. Under another login than the one it was taken
//! over with it waits for whoever runs Obeya. It is nobody else's.

use hyper::Method;
use obeya_core::answers::AccountSaid;
use serde_json::json;

use crate::world::{Says, World, account};

const CID: &str = "h2j4k6m8n";
const OTHERS: &str = "a2b4c6d8e";
const BETWEEN: &str = "p3q5r7s9t";

/// Account 7 took the file of person-1 over and wrote in it.
async fn taken() -> (World, String) {
    let w = World::raised(&[
        ("person-1", CID, "Wombats walk at dusk."),
        ("person-2", OTHERS, "Emus run at dawn."),
    ]);
    w.industry.is("seven", "person-1", account("7"));
    let seven = w.sign_in("seven").await.cookie();
    assert_eq!(w.reads(&seven, "acme", CID).await, 200);
    let new = w.chat(&seven, "acme").await;
    (w, new)
}

/// Whom the sessions are after the way back: 7 goes by `login`, 8 by the
/// login that was 7's, 5 is a person beside them.
fn come(w: &World, login: &str) {
    w.industry.is("seven", login, account("7"));
    w.industry.is("eight", "person-1", account("8"));
    w.industry.is("five", "person-2", account("5"));
}

async fn reads(w: &World, frame: &str, cids: &[&str], status: u16) {
    for _ in 0..2 {
        let cookie = w.sign_in(frame).await.cookie();
        for cid in cids {
            let got = w.reads(&cookie, "acme", cid).await;
            assert_eq!(got, status, "{frame} {cid}");
        }
    }
}

/// The log says once that something waits, without a name.
fn waits(w: &World) {
    let said = w.logged("wait for whoever runs Obeya");
    assert_eq!(said.len(), 1, "{said:?}");
    for word in ["person", "acme", BETWEEN, CID] {
        assert!(!said[0].contains(word), "{word}: {}", said[0]);
    }
}

#[tokio::test]
async fn a_freed_login_does_not_open_it_and_it_waits_when_its_owner_comes_second() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[]);
    come(&w, "person-9");
    reads(&w, "eight", &[CID, &new], 404).await;
    reads(&w, "seven", &[CID, &new], 404).await;
    waits(&w);
}

#[tokio::test]
async fn a_freed_login_does_not_open_it_and_it_waits_when_its_owner_came_first() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[]);
    come(&w, "person-9");
    reads(&w, "seven", &[CID, &new], 404).await;
    waits(&w);
    reads(&w, "eight", &[CID, &new], 404).await;
}

/// The new days began with somebody else.
#[tokio::test]
async fn its_owner_opens_it_after_the_new_days_under_the_same_login() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[]);
    come(&w, "person-1");
    reads(&w, "five", &[CID], 404).await;
    w.day(40);
    reads(&w, "seven", &[CID, &new], 200).await;
}

#[tokio::test]
async fn it_waits_after_the_new_days_for_an_owner_with_another_login() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[]);
    come(&w, "person-9");
    reads(&w, "five", &[CID], 404).await;
    w.day(40);
    reads(&w, "eight", &[CID, &new], 404).await;
    reads(&w, "seven", &[CID, &new], 404).await;
    waits(&w);
}

/// A clearing of the whole history takes the chats and not whose file it is.
#[tokio::test]
async fn a_cleared_file_opens_for_no_other() {
    let (w, _) = taken().await;
    let seven = w.sign_in("seven").await.cookie();
    let ask = Some(json!({"confirm": "clear"}));
    let r = w
        .call(Method::POST, "/api/history/clear", ask.clone(), &seven)
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let after = w.chat(&seven, "acme").await;
    let w = w.back_and_up_again(&[]);
    come(&w, "person-9");
    reads(&w, "eight", &[&after], 404).await;
    reads(&w, "seven", &[&after], 404).await;
    waits(&w);
}

/// The next holder of the login may have written in it with the earlier
/// Obeya. Who comes under another login reads nothing of it then, its owner
/// neither: it waits, and the log says so once, without a name.
#[tokio::test]
async fn one_that_was_used_in_between_opens_for_no_other() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[("person-1", BETWEEN)]);
    come(&w, "person-9");
    reads(&w, "eight", &[CID, &new, BETWEEN], 404).await;
    reads(&w, "seven", &[CID, &new, BETWEEN], 404).await;
    waits(&w);
}

#[tokio::test]
async fn one_that_was_used_in_between_opens_for_its_owner_under_the_same_login() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[("person-1", BETWEEN)]);
    come(&w, "person-1");
    reads(&w, "seven", &[CID, &new, BETWEEN], 200).await;
}

#[tokio::test]
async fn the_rule_is_the_same_on_the_next_way() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[("person-1", BETWEEN)]);
    come(&w, "person-1");
    reads(&w, "seven", &[CID, &new, BETWEEN], 200).await;
    let w = w.back_and_up_again(&[]);
    come(&w, "person-9");
    reads(&w, "eight", &[CID, &new, BETWEEN], 404).await;
    reads(&w, "seven", &[CID, &new, BETWEEN], 404).await;
    waits(&w);
}

#[tokio::test]
async fn it_stays_so_when_the_way_is_gone_twice() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[]).back_and_up_again(&[]);
    come(&w, "person-9");
    reads(&w, "eight", &[CID, &new], 404).await;
    reads(&w, "seven", &[CID, &new], 404).await;
    waits(&w);
}

/// The guard on the guard: a file that nobody took over goes by the rules of
/// before, also after the way back.
#[tokio::test]
async fn one_that_nobody_took_over_goes_to_its_login() {
    let (w, _) = taken().await;
    let w = w.back_and_up_again(&[]);
    come(&w, "person-1");
    reads(&w, "five", &[OTHERS], 200).await;
}

/// What waits is not lost: once its owner has the login of the file again it
/// opens, with no factory asked, and is theirs under any login from then on.
/// An industry that names no account opens it by no login meanwhile.
#[tokio::test]
async fn what_waited_opens_once_its_owner_has_its_login_again() {
    for day in [0, 40] {
        let (w, new) = taken().await;
        let w = w.back_and_up_again(&[("person-1", BETWEEN)]);
        come(&w, "person-9");
        reads(&w, "eight", &[CID, &new, BETWEEN], 404).await;
        reads(&w, "seven", &[CID, &new, BETWEEN], 404).await;
        w.industry
            .is("old-person-1", "person-1", AccountSaid::default());
        assert_eq!(w.sign_in("old-person-1").await.status, 502);
        w.day(day);
        w.industry.is("seven", "person-1", account("7"));
        w.industry.says("seven", "acme", Says::MayNotRead);
        assert_eq!(w.sign_in("seven").await.status, 200);
        w.industry.says("seven", "acme", Says::Reads("private"));
        for login in ["person-1", "person-9"] {
            come(&w, login);
            reads(&w, "seven", &[CID, &new, BETWEEN], 200).await;
        }
        reads(&w, "eight", &[CID, &new, BETWEEN], 404).await;
    }
}

/// A start that raises nothing opens nothing of what waits.
#[tokio::test]
async fn it_waits_after_a_later_start_too() {
    let (w, new) = taken().await;
    let w = w.back_and_up_again(&[]).again(&["acme", "beta"]);
    come(&w, "person-9");
    reads(&w, "eight", &[CID, &new], 404).await;
    reads(&w, "seven", &[CID, &new], 404).await;
    waits(&w);
}
