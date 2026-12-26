//! The store was put back to its copy, an Obeya from before accounts served
//! it for a while, and this one has it again: whoever wrote something here
//! under their account meets it again by themselves.

use crate::world::{World, account};

const CID: &str = "h2j4k6m8n";
const BETWEEN: &str = "p3q5r7s9t";
const OTHERS: &str = "a2b4c6d8e";

const SHUT: &str = "are in a file that no sign-in opens now: nothing is lost, they wait for whoever runs \
                    Obeya";

/// person-1, whose file is from before accounts, and person-2, who came
/// after them, have each signed in with their account and made a chat in
/// acme: the world, and the ids of the two chats.
async fn both_wrote() -> (World, String, String) {
    let w = World::raised(&[("person-1", CID, "Wombats walk at dusk.")]);
    come(&w);
    let one = w.sign_in("one").await.cookie();
    let one = w.chat(&one, "acme").await;
    let two = w.sign_in("two").await.cookie();
    let two = w.chat(&two, "acme").await;
    (w, one, two)
}

fn come(w: &World) {
    for (frame, login, id) in [("one", "person-1", "7"), ("two", "person-2", "8")] {
        w.industry.is(frame, login, account(id));
    }
}

/// The chats of an account are met again at its first sign-in, and at each
/// one after it. What its person wrote with the earlier Obeya, in the file
/// of their login, stays shut and stays there, and the log says once that
/// something waits, without a name.
#[tokio::test]
async fn what_was_written_under_an_account_comes_back_by_itself() {
    let (w, _, new) = both_wrote().await;
    let w = w.back_and_up_again(&[("person-2", BETWEEN)]);
    come(&w);
    assert_eq!(w.count("SELECT count(*) FROM begun"), 0, "a new beginning");
    for _ in 0..2 {
        let two = w.sign_in("two").await.cookie();
        assert_eq!(w.reads(&two, "acme", &new).await, 200);
        assert_eq!(w.reads(&two, "acme", BETWEEN).await, 404);
    }
    let said = w.logged(SHUT);
    assert_eq!(said.len(), 1, "{said:?}");
    for word in ["person", "acme", BETWEEN, "8"] {
        assert!(!said[0].contains(word), "{word}: {}", said[0]);
    }
    // For whoever runs Obeya it is a file like any other without an account.
    let free = "SELECT count(*) FROM people WHERE login = 'person-2' AND account IS NULL";
    assert_eq!(w.count(free), 1);
    assert_eq!(w.count("SELECT count(*) FROM given_up"), 0);
    // It is a first sign-in like any other: the days begin with it, and it
    // is the login the account was met under.
    assert_eq!(w.count("SELECT count(*) FROM begun"), 1);
    let met = "SELECT count(*) FROM people WHERE account = '8' AND met = 'person-2'";
    assert_eq!(w.count(met), 1);
}

/// A file from before accounts goes to its account again, with what was
/// written in it by either Obeya.
#[tokio::test]
async fn an_earlier_file_is_taken_over_again_with_all_that_is_in_it() {
    let (w, new, others) = both_wrote().await;
    let w = w.back_and_up_again(&[("person-1", BETWEEN)]);
    come(&w);
    let one = w.sign_in("one").await.cookie();
    for cid in [CID, new.as_str(), BETWEEN] {
        assert_eq!(w.reads(&one, "acme", cid).await, 200, "{cid}");
    }
    // Nobody wrote anything for person-2 meanwhile, so nothing waits.
    let two = w.sign_in("two").await.cookie();
    assert_eq!(w.reads(&two, "acme", &others).await, 200);
    assert_eq!(w.logged(SHUT), Vec::<String>::new());
}

/// An account's own file with nothing in it is no reason to keep its person
/// from the one of their login.
#[tokio::test]
async fn an_empty_file_of_an_account_does_not_stand_in_the_way() {
    let w = World::raised(&[("person-1", CID, "Wombats walk at dusk.")]);
    come(&w);
    let two = w.sign_in("two").await.cookie();
    assert_eq!(w.reads(&two, "acme", CID).await, 404);
    let w = w.back_and_up_again(&[("person-2", BETWEEN)]);
    come(&w);
    let two = w.sign_in("two").await.cookie();
    assert_eq!(w.reads(&two, "acme", BETWEEN).await, 200);
    assert_eq!(w.logged(SHUT), Vec::<String>::new());
}

/// The file made for an account goes to that account alone: not to whoever
/// goes by its login now, and its person meets nothing of theirs.
#[tokio::test]
async fn nobody_gets_the_file_of_anothers_account_by_it() {
    let (w, _, new) = both_wrote().await;
    let w = w.back_and_up_again(&[("person-2", OTHERS)]);
    // The login went to somebody else, and person-2 has another one.
    w.industry.is("next", "person-2", account("9"));
    w.industry.is("two", "person-3", account("8"));
    w.industry
        .says("next", "acme", crate::world::Says::MayNotRead);
    assert_eq!(w.sign_in("next").await.status, 200);
    let two = w.sign_in("two").await.cookie();
    assert_eq!(w.reads(&two, "acme", &new).await, 200);
    assert_eq!(w.reads(&two, "acme", OTHERS).await, 404);
    w.industry
        .says("next", "acme", crate::world::Says::Reads("private"));
    let next = w.sign_in("next").await.cookie();
    assert_eq!(w.reads(&next, "acme", &new).await, 404);
}
