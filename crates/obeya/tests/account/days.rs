//! The days in which an earlier file still goes to an account: they begin with
//! the first sign-in that names one, and once they are over they stay so.

use hyper::Method;
use obeya_core::answers::AccountSaid;
use obeya_core::bridge::date_said;
use obeya_store::OPEN_DAYS;

use crate::world::{Says, World, account};

const CID: &str = "h2j4k6m8n";
const NEXT_CID: &str = "h2j4k6m8p";

/// person-1 and person-2 have a chat each from before accounts, and each has
/// an account now.
fn two() -> World {
    let w = World::raised(&[
        ("person-1", CID, "Wombats walk at dusk."),
        ("person-2", NEXT_CID, "Emus run at dawn."),
    ]);
    w.industry.is("one", "person-1", account("7"));
    w.industry.is("two", "person-2", account("8"));
    w
}

async fn comes(w: &World, frame: &str) -> String {
    w.sign_in(frame).await.cookie()
}

/// The status of a read of person-2's chat by their account.
async fn theirs(w: &World) -> u16 {
    let two = comes(w, "two").await;
    w.reads(&two, "acme", NEXT_CID).await
}

#[tokio::test]
async fn an_earlier_file_goes_to_an_account_until_the_last_day() {
    for (day, want) in [(OPEN_DAYS - 1, 200), (OPEN_DAYS, 404)] {
        let w = two();
        comes(&w, "one").await;
        w.day(day);
        let asked = w.industry.asked.lock().unwrap().len();
        comes(&w, "two").await;
        let about = w.industry.asked.lock().unwrap().len() - asked;
        assert_eq!(about, usize::from(want == 200), "whether acme is asked");
        assert_eq!(theirs(&w).await, want, "day {day}");
        assert_eq!(w.logged("").len(), 0);
    }
}

/// The file itself is as it was: beside an industry that names no account it
/// opens by its login.
#[tokio::test]
async fn nothing_goes_with_the_last_day() {
    let w = two();
    comes(&w, "one").await;
    w.day(OPEN_DAYS);
    w.industry.is("three", "person-3", account("9"));
    comes(&w, "three").await;
    let old = comes(&w, "old-person-2").await;
    assert_eq!(w.reads(&old, "acme", NEXT_CID).await, 200);
}

/// While industry names no account every file opens by its login, new ones
/// too, however long that is. The days begin after it.
#[tokio::test]
async fn an_older_industry_for_longer_than_that_costs_nobody_their_file() {
    let w = two();
    comes(&w, "old-person-1").await;
    w.day(OPEN_DAYS + 5);
    let (_, new) = w.earlier("person-3", "acme").await;
    let w = w.again(&["acme", "beta"]);
    w.day(OPEN_DAYS + 10);
    for (frame, login, id, cid) in [
        ("one", "person-1", "7", CID),
        ("two", "person-2", "8", NEXT_CID),
        ("three", "person-3", "9", new.as_str()),
    ] {
        w.industry.is(frame, login, account(id));
        let cookie = comes(&w, frame).await;
        assert_eq!(w.reads(&cookie, "acme", cid).await, 200, "{login}");
    }
}

/// Neither a start nor the end of the store's copy, nor whoever else signs
/// in, moves the day.
#[tokio::test]
async fn the_last_day_stays_where_the_first_sign_in_put_it() {
    let w = two();
    w.day(10);
    comes(&w, "one").await;
    let last = |w: &World| w.count("SELECT last FROM begun");
    let was = last(&w);
    for day in [11, OPEN_DAYS - 1, OPEN_DAYS + 1, OPEN_DAYS + 9] {
        w.day(day);
        let frame = format!("new-{day}");
        w.industry
            .is(&frame, &frame, account(&(100 + day).to_string()));
        comes(&w, &frame).await;
    }
    let w = w.again(&["acme", "beta"]);
    assert!(!w.state().join("obeya.db.before-2").exists());
    w.industry.is("one", "person-1", account("7"));
    w.industry.is("two", "person-2", account("8"));
    comes(&w, "one").await;
    assert_eq!((last(&w), w.count("SELECT count(*) FROM begun")), (was, 1));
    w.day(OPEN_DAYS + 10);
    assert_eq!(theirs(&w).await, 404);
    assert_eq!(last(&w), was);
}

#[tokio::test]
async fn a_clock_that_goes_back_opens_nothing_again() {
    let w = two();
    comes(&w, "one").await;
    w.day(OPEN_DAYS);
    // Whoever signs in sees it, also one with a file of their own.
    comes(&w, "one").await;
    w.day(1);
    assert_eq!(theirs(&w).await, 404);
    let w = w.again(&["acme", "beta"]);
    w.industry.is("two", "person-2", account("8"));
    assert_eq!(theirs(&w).await, 404, "after a start too");
}

/// A sign-in that is put off, or that names no account, begins nothing.
#[tokio::test]
async fn the_days_begin_with_an_account_that_is_kept() {
    let w = two();
    let begun = |w: &World| w.count("SELECT count(*) FROM begun");
    w.industry.says("one", "acme", Says::Names(account("9")));
    assert_eq!(w.sign_in("one").await.status, 502);
    w.industry.is("old", "person-5", AccountSaid::default());
    comes(&w, "old").await;
    assert_eq!(begun(&w), 0);
    comes(&w, "two").await;
    assert_eq!(begun(&w), 1);
}

/// Every answer of a sign-in and of a first page, as it is sent, with the
/// one login in it for all.
async fn answers(w: &World, frame: &str, login: &str) -> Vec<(u16, String)> {
    let r = w.sign_in(frame).await;
    let mut all = vec![(r.status, r.body.to_string())];
    let cookie = r.cookie();
    for path in ["/api/me", "/api/f/acme/state", "/api/f/beta/state"] {
        let r = w.call(Method::GET, path, None, &cookie).await;
        all.push((r.status, r.body.to_string()));
    }
    for (_, body) in &mut all {
        *body = body.replace(login, "person-0");
    }
    all
}

const NOTICE: &str = "no longer open by themselves";

/// What an empty list says does not tell whether an earlier file is there:
/// after the last day whoever comes late, whom no factory proved, who was
/// turned away for a login they took later, and who never had a file all
/// read the same, byte for byte. Before it nobody is told anything but who
/// goes by another login than at first, and there too file or no file.
#[tokio::test]
async fn an_empty_list_says_the_same_with_an_earlier_file_and_without() {
    let w = World::new();
    for login in ["person-1", "person-2", "person-3"] {
        w.earlier(login, "acme").await;
    }
    let come = |frame: &str, login: &str, id: &str| {
        w.industry.is(frame, login, account(id));
    };
    // person-1's was not proved, person-2's was taken later, person-3 is
    // away till after the last day. The others never had a file.
    come("not-proved", "person-1", "11");
    w.industry.says("not-proved", "acme", Says::Reads("public"));
    come("new", "person-4", "14");
    w.industry.says("new", "acme", Says::Reads("public"));
    let not_proved = answers(&w, "not-proved", "person-1").await;
    assert_eq!(not_proved, answers(&w, "new", "person-4").await);
    assert!(!not_proved[2].1.contains(NOTICE), "{not_proved:?}");

    come("mate", "person-8", "18");
    come("other", "person-9", "19");
    for frame in ["mate", "other"] {
        comes(&w, frame).await;
    }
    come("mate", "person-2", "18");
    come("other", "person-5", "19");
    for frame in ["mate", "other"] {
        w.industry.says(frame, "acme", Says::Reads("public"));
    }
    let turned_away = answers(&w, "mate", "person-2").await;
    assert_eq!(turned_away, answers(&w, "other", "person-5").await);
    let today = date_said(w.count("SELECT day * 86400000 FROM begun"));
    let words = format!(
        "\"Chats from before {today} no longer open by themselves. If you miss some, ask \
         whoever runs Obeya.\""
    );
    assert!(turned_away[2].1.contains(&words), "{turned_away:?}");

    w.day(OPEN_DAYS);
    come("late", "person-3", "13");
    come("late-new", "person-6", "16");
    for frame in ["late", "late-new"] {
        w.industry.says(frame, "acme", Says::Reads("public"));
    }
    let after = answers(&w, "late", "person-3").await;
    assert!(after[2].1.contains(&words), "{after:?}");
    for (frame, login) in [
        ("late-new", "person-6"),
        ("not-proved", "person-1"),
        ("new", "person-4"),
        ("mate", "person-2"),
        ("other", "person-5"),
    ] {
        assert_eq!(after, answers(&w, frame, login).await, "{frame}");
    }
}

/// What the page of `cookie` says in `factory` of older chats.
async fn told(w: &World, cookie: &str, factory: &str) -> serde_json::Value {
    let path = format!("/api/f/{factory}/state");
    let r = w.call(Method::GET, &path, None, cookie).await;
    assert_eq!(r.status, 200, "{}", r.body);
    r.body["notice"].clone()
}

async fn clears(w: &World, cookie: &str) {
    let ask = serde_json::json!({"confirm": "clear"});
    let path = "/api/f/acme/history/clear";
    assert_eq!(
        w.call(Method::POST, path, Some(ask), cookie).await.status,
        200
    );
}

/// Their earlier file opened, so nothing of theirs stays shut: no empty list
/// says so to them, in another factory or after they cleared it themselves.
#[tokio::test]
async fn who_got_their_earlier_file_never_reads_that_it_does_not_open() {
    for (day, frame, login) in [
        (OPEN_DAYS + 9, "one", "person-1"),
        // Under another login the days need not be over.
        (1, "later", "person-9"),
        (OPEN_DAYS + 9, "later", "person-9"),
    ] {
        let w = two();
        comes(&w, "one").await;
        w.day(day);
        w.industry.is(frame, login, account("7"));
        let one = comes(&w, frame).await;
        assert_eq!(w.reads(&one, "acme", CID).await, 200);
        for factory in ["acme", "beta"] {
            assert!(told(&w, &one, factory).await.is_null(), "{login} {factory}");
        }
        clears(&w, &one).await;
        assert_eq!(w.reads(&one, "acme", CID).await, 404);
        for factory in ["acme", "beta"] {
            assert!(told(&w, &one, factory).await.is_null(), "{login} {factory}");
        }
    }
}

/// Whoever has a chat somewhere misses none. Without one anywhere they read
/// it in every factory, also once they cleared the last.
#[tokio::test]
async fn who_has_no_chat_in_any_factory_reads_it_in_each() {
    let w = two();
    comes(&w, "one").await;
    w.day(OPEN_DAYS);
    let two = comes(&w, "two").await;
    for factory in ["acme", "beta"] {
        assert!(told(&w, &two, factory).await.is_string(), "{factory}");
    }
    w.chat(&two, "acme").await;
    for factory in ["acme", "beta"] {
        assert!(told(&w, &two, factory).await.is_null(), "{factory}");
    }
    clears(&w, &two).await;
    for factory in ["acme", "beta"] {
        assert!(told(&w, &two, factory).await.is_string(), "{factory}");
    }
}

/// It is read for years, so its day has the year.
#[tokio::test]
async fn the_day_of_older_chats_is_said_with_its_year() {
    let w = two();
    comes(&w, "one").await;
    w.shared("UPDATE begun SET day = 20813");
    w.day(OPEN_DAYS + 400);
    let two = comes(&w, "two").await;
    let said = told(&w, &two, "acme").await;
    let day = "Chats from before 26 December 2026 no longer open by themselves.";
    assert!(said.as_str().unwrap().starts_with(day), "{said}");
}

/// Whoever has a chat is told nothing, and neither is anybody where no file
/// was there before accounts.
#[tokio::test]
async fn a_list_with_a_chat_and_a_new_store_say_nothing_of_older_ones() {
    let state = async |w: &World, cookie: &str| {
        let r = w.call(Method::GET, "/api/f/acme/state", None, cookie);
        r.await.body["notice"].clone()
    };
    let w = two();
    comes(&w, "one").await;
    w.day(OPEN_DAYS);
    let one = comes(&w, "one").await;
    assert!(state(&w, &one).await.is_null(), "they have a chat");
    let two = comes(&w, "two").await;
    assert!(state(&w, &two).await.is_string());

    let w = World::new();
    w.industry.is("one", "person-1", account("7"));
    comes(&w, "one").await;
    w.industry.is("later", "person-9", account("7"));
    let later = comes(&w, "later").await;
    assert!(state(&w, &later).await.is_null());
    w.day(OPEN_DAYS);
    let later = comes(&w, "later").await;
    assert!(state(&w, &later).await.is_null());
}
