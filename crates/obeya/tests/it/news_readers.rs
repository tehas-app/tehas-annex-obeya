//! The news of a ticket is written into a person's chats only when industry
//! says at that moment that they may read the factory; a line they kept for
//! later waits until they are back.

use std::sync::Arc;

use hyper::Method;
use obeya_core::answers::{Hint, RefillHint};
use obeya_core::outcomes::{Down, Refusal, Why};
use serde_json::{Value, json};

use crate::common::{Ask, World, calls, own, tickets};
use crate::gate::until;

const F: &str = "/api/f/acme";

async fn chat(w: &World, c: &str, cid: &str) -> Vec<Value> {
    let path = format!("{F}/chats/{cid}");
    let r = w.call(Method::GET, &path, None, Some(c)).await;
    assert_eq!(r.status, 200, "{}", r.text);
    r.body["lines"].as_array().unwrap().clone()
}

/// The chat of cookie `c` about ticket `n`, opened, its first answer given.
async fn open(w: &World, c: &str, n: u64) -> String {
    w.model.says("Here is where it stands.");
    let path = format!("{F}/t/{n}");
    let r = w.call(Method::GET, &path, None, Some(c)).await;
    assert_eq!(r.status, 200, "{}", r.text);
    w.app.settled().await;
    r.body["chat"]["cid"].as_str().unwrap().to_owned()
}

/// Ticket `n` stands at `kind` from now on.
fn stands_at(w: &World, n: u64, kind: &str) {
    let mut t = tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == n {
            row["state"]["kind"] = json!(kind);
        }
    }
    w.industry.set(Ask::Tickets, t);
}

/// The page of cookie `c` reads the tickets.
async fn page_reads(w: &World, c: &str) {
    let r = w
        .call(Method::GET, &format!("{F}/tickets"), None, Some(c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
}

/// Ticket `n` moves to `kind`, cookie `c`'s page reads it, and all is told.
async fn moves(w: &World, c: &str, n: u64, kind: &str) {
    stands_at(w, n, kind);
    page_reads(w, c).await;
    w.app.settled().await;
}

/// Alice with a chat about #431, and bob with a page.
async fn two() -> (World, String, String, String) {
    let w = World::new();
    let alice = w.sign_in("alice").await;
    let cid = open(&w, &alice, 431).await;
    let bob = bob(&w).await;
    (w, alice, bob, cid)
}

/// Bob, whom industry said may read a moment ago.
async fn bob(w: &World) -> String {
    let bob = w.sign_in("bob").await;
    page_reads(w, &bob).await;
    w.app.settled().await;
    bob
}

/// What industry can say when it is asked whether a person may read.
fn no_right(w: &World, how: &str) {
    let access = |can_read| access("alice", can_read);
    match how {
        "yes" => w.industry.set_on("acme", Ask::Access, access(true)),
        "no" => w.industry.set_on("acme", Ask::Access, access(false)),
        "hidden" => w.industry.hidden("acme"),
        "no answer" => w.industry.fail_on("acme", Ask::Access, Down::Unreachable),
        "failing" => w
            .industry
            .fail_on("acme", Ask::Access, Refusal::new(Why::Failed, None)),
        "signed out" => w.industry.fail_on("acme", Ask::Access, Down::SignIn),
        _ => unreachable!("{how}"),
    }
}

const NOT_NOW: [&str; 5] = ["no", "hidden", "no answer", "failing", "signed out"];

/// Alice's chat as the store has it, whoever may read it now.
fn kept(w: &World, cid: &str) -> Vec<String> {
    use obeya_port::store::Lines as _;
    let lines = w.store.lines(&own("alice"), cid).unwrap();
    lines.into_iter().map(|l| l.text).collect()
}

/// How often industry was asked whether `login` may read.
fn asked_of(w: &World, login: &str) -> usize {
    let frame = format!("frame-{login}");
    let calls = w.industry.calls(&Ask::Access);
    let of = |s: &&crate::common::Seen| s.session.as_deref() == Some(frame.as_str());
    calls.iter().filter(of).count()
}

/// Industry's access for `login`, who may read or not.
fn access(login: &str, can_read: bool) -> Value {
    json!({"login": login, "can_read": can_read, "can_file": true, "visibility": "private", "allowed": true})
}

#[tokio::test]
async fn a_ticket_that_moves_is_told_to_those_who_may_read_it_now() {
    let (w, _, bob, cid) = two().await;
    let before = kept(&w, &cid);
    moves(&w, &bob, 431, "in_review").await;
    assert_eq!(kept(&w, &cid).len(), before.len() + 1);
    for how in NOT_NOW {
        let (w, _, bob, cid) = two().await;
        let before = kept(&w, &cid);
        no_right(&w, how);
        moves(&w, &bob, 431, "in_review").await;
        assert_eq!(kept(&w, &cid), before, "{how}");
    }
}

#[tokio::test]
async fn a_refill_is_told_to_those_who_may_read_it_now() {
    for how in ["yes", "no", "no answer"] {
        let (w, _, bob, cid) = two().await;
        let before = kept(&w, &cid);
        let _page = crate::web::stream(&w, &bob).await;
        until("bob's stream is open", || {
            w.industry.streams.load(std::sync::atomic::Ordering::SeqCst) > 0
        })
        .await;
        no_right(&w, how);
        let asked = asked_of(&w, "alice");
        let r = RefillHint {
            release: "0.11 Next".to_owned(),
            tickets: vec![431],
        };
        w.industry.hint(Hint::Refill(r)).await;
        until("industry is asked of alice", || {
            asked_of(&w, "alice") > asked
        })
        .await;
        w.app.settled().await;
        let more = usize::from(how == "yes");
        assert_eq!(kept(&w, &cid).len(), before.len() + more, "{how}");
    }
}

/// Alice's chat about #440, which is being built, with a line kept for later.
async fn a_line_kept() -> (World, String, String, String) {
    a_line_kept_in(World::new()).await
}

async fn a_line_kept_in(w: World) -> (World, String, String, String) {
    let alice = w.sign_in("alice").await;
    let cid = open(&w, &alice, 440).await;
    w.model.push(calls("", &[("keep_for_later", json!({}))]));
    w.model.says("Kept.");
    let path = format!("{F}/chats/{cid}");
    let r = w.call(Method::GET, &path, None, Some(&alice)).await;
    let say =
        json!({"text": "Count it per account", "files": [], "version": r.body["chat"]["version"]});
    let r = w
        .call(
            Method::POST,
            &format!("{path}/say"),
            Some(say),
            Some(&alice),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    w.app.settled().await;
    let bob = bob(&w).await;
    (w, alice, bob, cid)
}

async fn queued(w: &World, c: &str, cid: &str) -> Value {
    let lines = chat(w, c, cid).await;
    let own = lines.iter().find(|l| l["who"] == "person").unwrap();
    own["queued"].clone()
}

async fn read(w: &World, c: &str, cid: &str) {
    let path = format!("{F}/chats/{cid}/read");
    let r = w.call(Method::POST, &path, Some(json!({})), Some(c)).await;
    assert_eq!(r.status, 200, "{}", r.text);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_kept_line_waits_for_the_person_and_is_answered_once() {
    let (w, alice, bob, cid) = a_line_kept().await;
    let asked = || w.model.asked.lock().unwrap().len();
    // While the work goes on, opening the chat answers nothing.
    let was = asked();
    read(&w, &alice, &cid).await;
    w.app.settled().await;
    assert_eq!(asked(), was);
    // The work ends while nobody can say whether alice may read.
    no_right(&w, "no answer");
    moves(&w, &bob, 440, "in_review").await;
    assert_eq!(asked(), was, "no turn for a person who can't be asked for");
    assert_eq!(queued(&w, &alice, &cid).await, "waiting");
    // Reading the chat alone starts nothing; the page's own word does, once.
    w.app.settled().await;
    assert_eq!(asked(), was);
    no_right(&w, "yes");
    w.model.says("What you asked: it counts per account.");
    tokio::join!(read(&w, &alice, &cid), read(&w, &alice, &cid));
    w.app.settled().await;
    assert_eq!(asked(), was + 1);
    assert_eq!(queued(&w, &alice, &cid).await, "answered");
    read(&w, &alice, &cid).await;
    w.app.settled().await;
    assert_eq!(asked(), was + 1);
}

#[tokio::test]
async fn a_kept_line_goes_on_waiting_while_the_tickets_cannot_be_read() {
    let (w, alice, bob, cid) = a_line_kept().await;
    no_right(&w, "no answer");
    moves(&w, &bob, 440, "in_review").await;
    w.clock
        .fetch_add(3_600_000, std::sync::atomic::Ordering::SeqCst);
    no_right(&w, "yes");
    w.industry.fail(Ask::Tickets, Down::Unreachable);
    read(&w, &alice, &cid).await;
    w.app.settled().await;
    assert_eq!(queued(&w, &alice, &cid).await, "waiting");
}

/// Moves are told in the order they came, however long industry takes over
/// the first of them.
#[tokio::test(start_paused = true)]
async fn moves_are_told_in_their_order() {
    let (w, alice, bob, cid) = two().await;
    let before = kept(&w, &cid).len();
    let held = w.industry.access_waits("frame-alice");
    for kind in ["in_review", "queued", "in_review", "queued"] {
        stands_at(&w, 431, kind);
        page_reads(&w, &bob).await;
        // Whoever asks from here on is answered at once.
        w.industry.access_waits("frame-alice").add_permits(20);
    }
    assert_eq!(kept(&w, &cid).len(), before);
    held.add_permits(20);
    w.app.settled().await;
    let told: Vec<Value> = chat(&w, &alice, &cid).await[before..]
        .iter()
        .map(|l| l["status"]["to"].clone())
        .collect();
    assert_eq!(told, ["review", "queue", "review", "queue"]);
}

/// No answer in a few seconds is a no, and the next person is told.
#[tokio::test(start_paused = true)]
async fn an_answer_that_does_not_come_is_a_no() {
    let (w, _, bob, cid) = two().await;
    let bobs = open(&w, &bob, 431).await;
    let before = kept(&w, &cid);
    let lines = chat(&w, &bob, &bobs).await.len();
    let _held = w.industry.access_waits("frame-alice");
    moves(&w, &bob, 431, "in_review").await;
    assert_eq!(kept(&w, &cid), before);
    assert_eq!(chat(&w, &bob, &bobs).await.len(), lines + 1);
}

/// Signed out while industry was asked: the yes that comes is for no one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_yes_that_comes_after_they_signed_out_tells_nothing() {
    let (w, alice, bob, cid) = two().await;
    let before = kept(&w, &cid);
    let held = w.industry.access_waits("frame-alice");
    let asked = asked_of(&w, "alice");
    stands_at(&w, 431, "in_review");
    page_reads(&w, &bob).await;
    until("industry is asked of alice", || {
        asked_of(&w, "alice") > asked
    })
    .await;
    signs_out(&w, &alice).await;
    held.add_permits(20);
    w.app.settled().await;
    assert_eq!(kept(&w, &cid), before);
}

async fn signs_out(w: &World, c: &str) {
    let r = w
        .call(Method::POST, "/api/signout", Some(json!({})), Some(c))
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
}

/// The same news goes to one person and not to another.
#[tokio::test]
async fn each_person_is_asked_for_alone() {
    let (w, _, bob, cid) = two().await;
    let bobs = open(&w, &bob, 431).await;
    let before = kept(&w, &cid);
    let lines = chat(&w, &bob, &bobs).await.len();
    w.industry
        .access_says("frame-alice", access("alice", false));
    moves(&w, &bob, 431, "in_review").await;
    assert_eq!(kept(&w, &cid), before);
    assert_eq!(chat(&w, &bob, &bobs).await.len(), lines + 1);
}

/// A browser whose session is over does not hide the one still signed in.
#[tokio::test]
async fn another_browser_of_theirs_is_asked_when_one_is_over() {
    for both in [false, true] {
        let (w, _, bob, cid) = two().await;
        w.clock.fetch_add(1000, std::sync::atomic::Ordering::SeqCst);
        w.sign_in_with("alice", "frame-later").await;
        let before = kept(&w, &cid);
        w.industry.access_fails("frame-later", Down::SignIn);
        if both {
            w.industry.access_fails("frame-alice", Down::SignIn);
        }
        moves(&w, &bob, 431, "in_review").await;
        assert_eq!(kept(&w, &cid).len(), before.len() + usize::from(!both));
    }
}

/// How the kept line of alice's chat stands in the store.
fn stands(w: &World, cid: &str) -> Option<obeya_port::store::Queued> {
    use obeya_port::store::Lines as _;
    let lines = w.store.lines(&own("alice"), cid).unwrap();
    lines.into_iter().find_map(|l| l.data.queued)
}

/// The right is asked for as the answer begins, not as it is lined up
/// behind another turn of the chat.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_behind_another_turn_asks_as_it_begins() {
    let (w, alice, bob, cid) = a_line_kept().await;
    let path = format!("{F}/chats/{cid}");
    let r = w.call(Method::GET, &path, None, Some(&alice)).await;
    let gate = Arc::new(tokio::sync::Notify::new());
    *w.model.gate.lock().unwrap() = Some(Arc::clone(&gate));
    let was = w.model.asked.lock().unwrap().len();
    w.model.says("As before.");
    let say = json!({"text": "And now?", "files": [], "version": r.body["chat"]["version"]});
    let r = w
        .call(
            Method::POST,
            &format!("{path}/say"),
            Some(say),
            Some(&alice),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    let came = || w.model.came.load(std::sync::atomic::Ordering::SeqCst);
    until("the turn runs", || came() > was).await;
    stands_at(&w, 440, "in_review");
    page_reads(&w, &bob).await;
    signs_out(&w, &alice).await;
    *w.model.gate.lock().unwrap() = None;
    gate.notify_one();
    w.app.settled().await;
    assert_eq!(w.model.asked.lock().unwrap().len(), was + 1);
    assert_eq!(stands(&w, &cid), Some(obeya_port::store::Queued::Waiting));
}

/// Words the person writes while industry is asked for their right are
/// answered after the kept line, by a turn of their own.
#[tokio::test(start_paused = true)]
async fn no_other_turn_comes_between_the_asking_and_the_answer() {
    use obeya_port::store::Chats as _;
    let (w, alice, bob, cid) = a_line_kept().await;
    let path = format!("{F}/chats/{cid}");
    let was = w.model.asked.lock().unwrap().len();
    let came_before = w.model.came.load(std::sync::atomic::Ordering::SeqCst);
    let asked = asked_of(&w, "alice");
    let held = w.industry.access_waits("frame-alice");
    stands_at(&w, 440, "in_review");
    page_reads(&w, &bob).await;
    // First whether the news is hers, then whether the answer is: only while
    // that second one is asked for is the chat held for the answer.
    held.add_permits(1);
    until("industry is asked of alice for the answer", || {
        asked_of(&w, "alice") > asked + 1
    })
    .await;
    w.model.says("What you asked: it counts per account.");
    w.model.says("As before.");
    // They write below the news, which is in the chat by now.
    let chat = w.store.chat(&own("alice"), "acme", &cid).unwrap().unwrap();
    let say = json!({"text": "And now?", "files": [], "version": chat.version});
    let r = w
        .call(
            Method::POST,
            &format!("{path}/say"),
            Some(say),
            Some(&alice),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    // The paused clock moves only when nothing else can: a turn of theirs
    // that nothing holds has asked the model by the end of this.
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let came = w.model.came.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(came, came_before, "a turn began while industry was asked");
    held.add_permits(tokio::sync::Semaphore::MAX_PERMITS / 2);
    w.app.settled().await;
    let asked = w.model.asked.lock().unwrap();
    assert_eq!(asked.len(), was + 2);
    let last = |i: usize| format!("{:?}", asked[i].last());
    assert!(last(was).contains("Answer these requests"), "{}", last(was));
    assert!(
        !last(was + 1).contains("Answer these requests"),
        "{}",
        last(was + 1)
    );
}

/// A line whose mark cannot be kept is not answered: it would be again at
/// every opening.
#[tokio::test]
async fn a_line_whose_mark_is_not_kept_waits_on() {
    let (w, alice, bob, cid) = a_line_kept_in(World::over_real_store()).await;
    crate::store::refuse_line_data(w.real(), "alice");
    let was = w.model.asked.lock().unwrap().len();
    moves(&w, &bob, 440, "in_review").await;
    assert_eq!(w.model.asked.lock().unwrap().len(), was);
    assert_eq!(queued(&w, &alice, &cid).await, "waiting");
}

/// The chat opened many times while another turn runs: one answer after it,
/// and industry is asked once, not again for those that find nothing waiting.
#[tokio::test(start_paused = true)]
async fn a_chat_opened_again_and_again_is_answered_once() {
    let (w, alice, _, cid) = a_line_kept().await;
    let path = format!("{F}/chats/{cid}");
    let r = w.call(Method::GET, &path, None, Some(&alice)).await;
    let gate = Arc::new(tokio::sync::Notify::new());
    *w.model.gate.lock().unwrap() = Some(Arc::clone(&gate));
    let came = || w.model.came.load(std::sync::atomic::Ordering::SeqCst);
    let was = came();
    w.model.says("As before.");
    w.model.says("What you asked: it counts per account.");
    let say = json!({"text": "And now?", "files": [], "version": r.body["chat"]["version"]});
    let r = w
        .call(
            Method::POST,
            &format!("{path}/say"),
            Some(say),
            Some(&alice),
        )
        .await;
    assert_eq!(r.status, 202, "{}", r.text);
    until("the turn runs", || came() > was).await;
    // Nobody's page has read that the work ended: these openings find it.
    stands_at(&w, 440, "in_review");
    w.clock.fetch_add(
        obeya_core::decide::limits::TICKETS_FRESH_MS,
        std::sync::atomic::Ordering::SeqCst,
    );
    for _ in 0..5 {
        read(&w, &alice, &cid).await;
    }
    let asked = asked_of(&w, "alice");
    *w.model.gate.lock().unwrap() = None;
    gate.notify_one();
    w.app.settled().await;
    assert_eq!(came(), was + 2);
    assert_eq!(asked_of(&w, "alice"), asked + 1);
    assert_eq!(stands(&w, &cid), Some(obeya_port::store::Queued::Answered));
}

/// A ticket that industry could not read is not one whose work ended; one
/// that is no longer listed is.
#[tokio::test]
async fn a_kept_line_waits_while_its_ticket_is_not_read() {
    let (w, alice, _, cid) = a_line_kept().await;
    let without = |left_out: Value| {
        let mut t = tickets();
        let rows = t["tickets"].as_array_mut().unwrap();
        rows.retain(|r| r["issue"] != 440);
        t["left_out"] = left_out;
        w.industry.set(Ask::Tickets, t);
        w.clock
            .fetch_add(3_600_000, std::sync::atomic::Ordering::SeqCst);
    };
    without(json!([{"issue": 440, "why": "The ticket could not be read."}]));
    read(&w, &alice, &cid).await;
    w.app.settled().await;
    assert_eq!(queued(&w, &alice, &cid).await, "waiting");
    // Listed, with a row that says it was not read: the same.
    let mut t = tickets();
    for row in t["tickets"].as_array_mut().unwrap() {
        if row["issue"] == 440 {
            row["unread"] = json!(true);
        }
    }
    w.industry.set(Ask::Tickets, t);
    w.clock
        .fetch_add(3_600_000, std::sync::atomic::Ordering::SeqCst);
    read(&w, &alice, &cid).await;
    w.app.settled().await;
    assert_eq!(queued(&w, &alice, &cid).await, "waiting");
    without(json!([]));
    w.model.says("What you asked: it counts per account.");
    read(&w, &alice, &cid).await;
    // The page reads the chat again after this, and finds it answered or busy.
    assert_eq!(queued(&w, &alice, &cid).await, "answered");
    w.app.settled().await;
}

/// A person who signed out has no session to ask with: nothing is told.
#[tokio::test]
async fn a_person_who_signed_out_is_told_nothing() {
    let (w, alice, bob, cid) = two().await;
    let before = kept(&w, &cid);
    signs_out(&w, &alice).await;
    let asked = w.industry.calls(&Ask::Access).len();
    moves(&w, &bob, 431, "in_review").await;
    assert_eq!(kept(&w, &cid), before);
    assert_eq!(w.industry.calls(&Ask::Access).len(), asked);
}

/// What the millwright did on a ticket, told to those who may read it now.
#[tokio::test]
async fn the_millwrights_act_is_told_to_those_who_may_read_it_now() {
    for how in ["yes", "no", "no answer"] {
        let (w, _, bob, cid) = two().await;
        let said = "The millwright asked the factory to try again.";
        let mut v = crate::common::view(431, "running", "Being built", json!([]));
        v["millwright"]["acts"] = json!([{"what": said, "at": 1_799_999_000}]);
        w.industry.set(Ask::Ticket(431), v);
        no_right(&w, how);
        moves(&w, &bob, 431, "running").await;
        let told = kept(&w, &cid).iter().any(|l| l == said);
        assert_eq!(told, how == "yes", "{how}");
    }
}

/// A preview that comes up, told to those who may read it now.
#[tokio::test]
async fn a_preview_is_told_to_those_who_may_read_it_now() {
    for how in ["yes", "no", "no answer"] {
        let (w, _, bob, cid) = two().await;
        moves(&w, &bob, 431, "in_review").await;
        let before = kept(&w, &cid);
        no_right(&w, how);
        let mut t = tickets();
        for row in t["tickets"].as_array_mut().unwrap() {
            if row["issue"] == 431 {
                row["state"]["kind"] = json!("in_review");
                row["preview"] = json!({"url": "https://uat-470.acme.tehas/", "state": "serving"});
            }
        }
        w.industry.set(Ask::Tickets, t);
        page_reads(&w, &bob).await;
        w.app.settled().await;
        let more = usize::from(how == "yes");
        assert_eq!(kept(&w, &cid).len(), before.len() + more, "{how}");
    }
}
