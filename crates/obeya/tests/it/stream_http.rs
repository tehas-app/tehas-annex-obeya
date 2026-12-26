//! Industry's stream over real sockets, against a server on 127.0.0.1
//! that the test plays byte by byte: an answer that stalls, and a stream
//! whose receiver is gone.

use std::sync::Arc;
use std::time::Duration;

use obeya::live::News;
use obeya_adapters::industry::http::HttpIndustry;
use obeya_core::outcomes::Down;
use obeya_port::Secret;
use obeya_port::industry::{Industry as _, On};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Builder;
use tokio::sync::watch;
use tokio::time::advance;

use crate::common::{APIS_HEADER, APIS_SERVED, FakeIndustry, KEY, World, own};
use crate::stream_asker::{A, limited, limited_on, me, page, secs, sign_in, sign_ins};
use crate::web::{Live, said_in};

const ON: On<'static> = On {
    session: A,
    factory: "acme",
};

/// A server on a free port, and industry's client asking it.
async fn served() -> (TcpListener, Arc<HttpIndustry>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let industry =
        HttpIndustry::new(&base, "http://industry.example.org", Secret::new(KEY)).unwrap();
    (listener, Arc::new(industry))
}

/// The next connection to the server, its ask read whole.
async fn asked(listener: &TcpListener) -> TcpStream {
    let (mut conn, _) = listener.accept().await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(conn.read_u8().await.unwrap());
    }
    conn
}

/// An answer's head of `status`, with `rest` after its first line, from an
/// industry this Obeya fits: it says the API versions it serves, as
/// industry's door does on every answer.
fn head(status: &str, rest: &str) -> String {
    format!("HTTP/1.1 {status}\r\n{APIS_HEADER}: {APIS_SERVED}\r\n{rest}")
}

/// Keeps the paused clock where the test puts it, so that a wait for a
/// socket does not move it on. Tokio does not while a blocking task runs.
struct Still(#[allow(dead_code)] std::sync::mpsc::Sender<()>);

fn still() -> Still {
    let (held, until) = std::sync::mpsc::channel();
    tokio::task::spawn_blocking(move || {
        let _ = until.recv();
    });
    Still(held)
}

/// Lets every other task run until it waits. No time passes.
async fn settle() {
    for _ in 0..200 {
        tokio::task::yield_now().await;
    }
}

/// Moves the still clock on by `n` seconds, and lets everything run.
async fn pass(n: u64) {
    advance(secs(n)).await;
    settle().await;
}

/// Answers `status` with a head that promises ten bytes, and sends none
/// of them. Back once the client has read the head: `polls` counts each
/// poll of its ask, and nothing but the head wakes it.
async fn stall(conn: &mut TcpStream, status: &str, polls: &mut watch::Receiver<usize>) {
    settle().await;
    polls.borrow_and_update();
    let head = head(status, "content-length: 10\r\n\r\n");
    conn.write_all(head.as_bytes()).await.unwrap();
    polls.changed().await.unwrap();
    settle().await;
}

/// Industry refuses the stream, and the body that says why never comes:
/// a minute after the head, it is out of reach. The head comes thirty
/// seconds in, so the minute a head may take is over first, and only the
/// body's own ends the ask.
async fn a_stalled_body(status: &'static str) {
    let _still = still();
    let (listener, http) = served().await;
    let industry = Arc::new(FakeIndustry::default());
    let mut polls = industry.hints_ask(http);
    let asking = Arc::clone(&industry);
    let ask = tokio::spawn(async move { asking.hints(ON).await.map(|_| ()) });
    let mut conn = asked(&listener).await;
    pass(30).await;
    stall(&mut conn, status, &mut polls).await;
    pass(59).await;
    assert!(!ask.is_finished(), "{status}: before its minute is over");
    pass(2).await;
    assert!(ask.is_finished(), "{status}: the body is still waited for");
    assert_eq!(ask.await.unwrap(), Err(Down::Unreachable), "{status}");
}

#[test]
fn a_401_whose_body_stalls_is_out_of_reach_in_a_minute() {
    limited(|| a_stalled_body("401 Unauthorized"));
}

#[test]
fn a_403_whose_body_stalls_is_out_of_reach_in_a_minute() {
    limited(|| a_stalled_body("403 Forbidden"));
}

/// The minute is the whole body's, not each part's: a body that comes a
/// byte every five seconds is out of reach a minute after the head, though
/// no wait between its bytes is long.
#[test]
fn a_refusal_whose_body_drips_has_one_minute_in_all() {
    limited(|| async {
        let _still = still();
        let (listener, http) = served().await;
        let industry = Arc::new(FakeIndustry::default());
        let mut polls = industry.hints_ask(http);
        let asking = Arc::clone(&industry);
        let ask = tokio::spawn(async move { asking.hints(ON).await.map(|_| ()) });
        let mut conn = asked(&listener).await;
        settle().await;
        polls.borrow_and_update();
        let head = head("401 Unauthorized", "content-length: 100\r\n\r\n");
        conn.write_all(head.as_bytes()).await.unwrap();
        polls.changed().await.unwrap();
        settle().await;
        for _ in 0..11 {
            pass(5).await;
            polls.borrow_and_update();
            conn.write_all(b"x").await.unwrap();
            polls.changed().await.unwrap();
            settle().await;
        }
        pass(4).await;
        assert!(!ask.is_finished(), "before its minute is over");
        pass(2).await;
        assert!(ask.is_finished(), "a byte each five seconds kept it on");
        assert_eq!(ask.await.unwrap(), Err(Down::Unreachable));
    });
}

/// A refusal whose body is cut short is read as far as it came, as it
/// always has been: a 401 still says to sign in.
#[test]
fn a_401_whose_body_is_cut_short_still_says_to_sign_in() {
    let mut one = Builder::new_current_thread();
    one.enable_all();
    limited_on(one, || async {
        let (listener, http) = served().await;
        let ask = tokio::spawn(async move { http.hints(ON).await.map(|_| ()) });
        let mut conn = asked(&listener).await;
        let head = head("401 Unauthorized", "content-length: 10\r\n\r\nabc");
        conn.write_all(head.as_bytes()).await.unwrap();
        drop(conn);
        let answer = tokio::time::timeout(secs(5), ask).await;
        let answer = answer.expect("no answer in five seconds").unwrap();
        assert_eq!(answer, Err(Down::SignIn));
    });
}

/// The same through the app: the ask ends, and industry is asked again.
/// The person stays signed in, their standing stays, and their page goes
/// on and is only told that industry is out of reach.
async fn a_stalled_body_in_the_app(status: &'static str) {
    let held = still();
    let (listener, http) = served().await;
    let w = World::new();
    let a = sign_in(&w, A).await;
    let mut polls = w.industry.hints_ask(http);
    let mut live = page(&w, &a).await;
    let mut conn = asked(&listener).await;
    stall(&mut conn, status, &mut polls).await;
    pass(5).await;
    assert_eq!(w.industry.hints_running(), 1, "{status}");
    pass(56).await;
    assert_eq!(w.industry.hints_running(), 0, "{status}");
    let id = a.split_once('=').expect("a cookie").1;
    let standing = w.app.sessions.last_standing(id, "acme");
    assert!(standing.is_some_and(|s| s.can_read), "{status}");
    assert_eq!(me(&w, &a).await, 200, "{status}");
    // The first wait is a second.
    pass(1).await;
    let _second = asked(&listener).await;
    assert_eq!(w.industry.hints_asks().len(), 2, "{status}");
    drop(held);
    let said = said_in(&mut live, Duration::from_millis(1)).await;
    assert_eq!(sign_ins(&said), 0, "{status}: {said:?}");
    let reach = said.iter().filter(|e| e.event == "reach").count();
    assert_eq!(reach, 1, "{status}: {said:?}");
}

#[test]
fn a_401_whose_body_stalls_signs_nobody_out() {
    limited(|| a_stalled_body_in_the_app("401 Unauthorized"));
}

#[test]
fn a_403_whose_body_stalls_takes_no_standing_away() {
    limited(|| a_stalled_body_in_the_app("403 Forbidden"));
}

/// Closes a page and has its stream find that out, the clock still.
async fn close(w: &World, live: Live) {
    drop(live);
    let nudge = News::Opened { at: 0 };
    w.app.hub.to_person(&own("alice"), "acme", nudge);
    settle().await;
}

/// A page opened on an ask whose refusal stalls, and closed again, ten
/// times: each ask is let go with its page, with its connection and what
/// it held of the app.
#[test]
fn stalled_asks_of_closed_pages_do_not_add_up() {
    limited(|| async {
        let _still = still();
        let (listener, http) = served().await;
        let w = World::new();
        let a = sign_in(&w, A).await;
        let mut polls = w.industry.hints_ask(http);
        let apps = Arc::strong_count(&w.app);
        let mut conns = Vec::new();
        for _ in 0..10 {
            let live = page(&w, &a).await;
            let mut conn = asked(&listener).await;
            stall(&mut conn, "401 Unauthorized", &mut polls).await;
            conns.push(conn);
            close(&w, live).await;
            // Past the hang, and then the check that a page listens. Less
            // than the minute that ends the body by itself.
            pass(5).await;
            pass(16).await;
        }
        assert_eq!(w.industry.hints_asks().len(), 10);
        assert_eq!(w.industry.hints_running(), 0);
        assert_eq!(Arc::strong_count(&w.app), apps);
        for conn in &mut conns {
            let end = conn.read(&mut [0; 1]).await;
            assert!(matches!(end, Ok(0) | Err(_)), "{end:?}");
        }
        assert_eq!(me(&w, &a).await, 200);
    });
}

/// Opens industry's stream, and lets its receiver go once the server has
/// sent one comment; the server's side of the connection.
async fn let_go() -> TcpStream {
    let (listener, http) = served().await;
    let ask = tokio::spawn(async move { http.hints(ON).await });
    let mut conn = asked(&listener).await;
    let opened = head(
        "200 OK",
        "content-type: text/event-stream\r\n\r\n: keep\n\n",
    );
    conn.write_all(opened.as_bytes()).await.unwrap();
    drop(ask.await.unwrap().expect("the stream opens"));
    conn
}

/// How much the server sends before it counts as still read: more than
/// the sockets between the two can hold by themselves.
const STILL_READ: usize = 32 << 20;

/// The receiver is gone, and the server goes on sending only comments,
/// which are never a hint: the connection ends, and is not read on.
#[test]
fn a_stream_let_go_is_not_read_on_while_only_comments_come() {
    let mut one = Builder::new_current_thread();
    one.enable_all();
    limited_on(one, || async {
        let mut conn = let_go().await;
        let comment = format!(": {}\n\n", "x".repeat(60 << 10));
        let mut sent = 0;
        while sent < STILL_READ && conn.write_all(comment.as_bytes()).await.is_ok() {
            sent += comment.len();
        }
        assert!(sent < STILL_READ, "{sent} bytes were taken after it");
    });
}

/// The receiver is gone, and the server sends nothing at all: the
/// connection ends at once, with nothing to wake its reader but that.
#[test]
fn a_silent_stream_let_go_ends_at_once() {
    let mut one = Builder::new_current_thread();
    one.enable_all();
    limited_on(one, || async {
        let mut conn = let_go().await;
        let mut byte = [0; 1];
        let end = tokio::time::timeout(secs(5), conn.read(&mut byte)).await;
        assert!(end.is_ok(), "the connection is still open");
        assert!(matches!(end, Ok(Ok(0) | Err(_))), "{end:?}");
    });
}
