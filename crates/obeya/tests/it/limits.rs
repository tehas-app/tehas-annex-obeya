//! The serving limits of the page's door: the session cookie by scheme,
//! the body read only behind the route's checks, a body that trickles, and
//! the cap on open connections (the final grade's audit, L10). These
//! speak to the server over a socket, since what they hold is that bytes
//! are never waited on that the request has no right to send.

use std::time::{Duration, Instant};

use hyper::Method;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::common::{World, site};

/// The cap in web.rs `MAX_CONNS`, written here as the number the tests
/// count to. One owns it there; these assert it from outside.
const MAX_CONNS: usize = 128;

/// The body timeout in web.rs `BODY_LIMIT`, in seconds.
const BODY_LIMIT_SECS: u64 = 30;

/// One request written to a raw socket: its status line and headers, read
/// back. `body` is sent after the headers and left unfinished by the
/// stalled case, so this writes what it is given and reads only the answer.
async fn ask(at: std::net::SocketAddr, raw: &str) -> (String, Instant) {
    let started = Instant::now();
    let mut sock = TcpStream::connect(at).await.unwrap();
    sock.write_all(raw.as_bytes()).await.unwrap();
    let mut got = String::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = tokio::time::timeout(Duration::from_secs(50), sock.read(&mut buf))
            .await
            .expect("an answer, not a hang")
            .unwrap();
        if n == 0 {
            break;
        }
        got.push_str(&String::from_utf8_lossy(&buf[..n]));
        if got.contains("\r\n\r\n") {
            break;
        }
    }
    (got, started)
}

/// Over https the plain, non-Secure cookie name is not a session: only the
/// `__Host-` name answers. Under http the plain name is the one set, and
/// answers as today.
#[tokio::test]
async fn over_https_only_the_secure_cookie_names_the_person() {
    let mut s = site();
    s.obeya.url = "https://obeya.example.org".to_owned();
    let w = World::with_site(s);
    let r = w
        .call_with(
            Method::POST,
            "/api/session",
            Some(json!({"code": "abc", "verifier": "v".repeat(43)})),
            None,
            Some("https://obeya.example.org"),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.text);
    let set = r.headers["set-cookie"].to_str().unwrap().to_owned();
    let pair = set.split(';').next().unwrap().to_owned();
    assert!(pair.starts_with("__Host-obeya_session="), "{set}");
    let id = pair.split_once('=').unwrap().1.to_owned();
    // The secure name, as the browser sends it: the person.
    let me = w
        .call_with(
            Method::GET,
            "/api/me",
            None,
            Some(&pair),
            Some("https://obeya.example.org"),
        )
        .await;
    assert_eq!((me.status, me.body["login"].as_str()), (200, Some("alice")));
    // The same id tossed in under the plain name: no session. The person
    // is asked to sign in again, never served as the tosser.
    let tossed = w
        .call_with(
            Method::GET,
            "/api/me",
            None,
            Some(&format!("obeya_session={id}")),
            Some("https://obeya.example.org"),
        )
        .await;
    assert_eq!(
        (tossed.status, tossed.body["sign_in"].as_bool()),
        (401, Some(true)),
        "{}",
        tossed.text
    );
    // A signed-out https person whose only cookie is the tossed one: the
    // sign-out holds, the toss is nothing.
    let out = w
        .call_with(
            Method::POST,
            "/api/signout",
            Some(json!({})),
            Some(&pair),
            Some("https://obeya.example.org"),
        )
        .await;
    assert_eq!(out.status, 200, "{}", out.text);
    let tossed = w
        .call_with(
            Method::GET,
            "/api/me",
            None,
            Some(&format!("obeya_session={id}")),
            Some("https://obeya.example.org"),
        )
        .await;
    assert_eq!(tossed.status, 401, "{}", tossed.text);

    // Under http, as today: the plain name is the one set and the one read,
    // and the secure name answers first when both are sent.
    let h = World::new();
    let c = h.sign_in("alice").await;
    assert!(c.starts_with("obeya_session="), "{c}");
    let id = c.split_once('=').unwrap().1.to_owned();
    let me = h.call(Method::GET, "/api/me", None, Some(&c)).await;
    assert_eq!((me.status, me.body["login"].as_str()), (200, Some("alice")));
    let both = h
        .call(
            Method::GET,
            "/api/me",
            None,
            Some(&format!(
                "obeya_session={id}; __Host-obeya_session=none-of-these"
            )),
        )
        .await;
    assert_eq!(
        both.status, 401,
        "the secure name answers first: {}",
        both.text
    );
}

/// An anonymous request cannot make Obeya buffer a body: routing, the
/// person and standing answer first, and the answer comes while the body
/// was never sent. (Audit F3: before, a no-cookie POST to a path ending in
/// "files" buffered 14 MiB and answered 404 or 403.)
#[tokio::test]
async fn an_anonymous_request_is_answered_before_its_body_is_read() {
    let w = World::new();
    let (stop, serving, at) = w.serving(Duration::from_secs(2)).await;
    // The audited shape itself: no cookie, a path ending in "files", a
    // body of 14 MiB that is never sent.
    let (got, at_401) = ask(
        at,
        "POST /api/f/acme/chats/abc123/files HTTP/1.1\r\n\
         host: obeya.example.org\r\n\
         origin: http://obeya.example.org\r\n\
         content-type: application/json\r\n\
         content-length: 14000000\r\n\r\n",
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 401"), "{got}");
    // It came at once: nothing was waited for. The body timeout is 30 s, so
    // a server that still buffered this body would not have answered now.
    assert!(
        at_401.elapsed() < Duration::from_secs(5),
        "the refusal waited on the body: {:?}",
        at_401.elapsed()
    );
    // The same path with no origin and no cookie: the page check answers,
    // still without reading the body.
    let (got, at_403) = ask(
        at,
        "POST /api/f/acme/chats/abc123/files HTTP/1.1\r\n\
         host: obeya.example.org\r\n\
         content-type: application/json\r\n\
         content-length: 14000000\r\n\r\n",
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 403"), "{got}");
    assert!(at_403.elapsed() < Duration::from_secs(5));
    // A route that names no factory at all: not found, without the body.
    let (got, at_404) = ask(
        at,
        "POST /no/such/files HTTP/1.1\r\n\
         host: obeya.example.org\r\n\
         content-length: 14000000\r\n\r\n",
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 404"), "{got}");
    assert!(at_404.elapsed() < Duration::from_secs(5));
    drop(stop);
    let _ = tokio::time::timeout(Duration::from_secs(5), serving).await;
}

/// A body that trickles does not hold a worker forever: at the body limit
/// it is answered with a plain 408 and the connection is let go.
#[tokio::test]
async fn a_body_that_stops_moving_is_answered_and_let_go() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let (stop, serving, at) = w.serving(Duration::from_secs(2)).await;
    let started = Instant::now();
    let mut sock = TcpStream::connect(at).await.unwrap();
    sock.write_all(
        format!(
            "POST /api/f/acme/chats HTTP/1.1\r\n\
             host: obeya.example.org\r\n\
             origin: http://obeya.example.org\r\n\
             cookie: {c}\r\n\
             content-type: application/json\r\n\
             content-length: 4000\r\n\r\n"
        )
        .as_bytes(),
    )
    .await
    .unwrap();
    // The first few bytes: enough to start, not enough to finish.
    sock.write_all(b"{\"title\": \"half a message")
        .await
        .unwrap();
    // Then silence. The server must not wait on it.
    let mut got = String::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = tokio::time::timeout(Duration::from_secs(50), sock.read(&mut buf))
            .await
            .expect("an answer, not a hang")
            .unwrap();
        if n == 0 {
            break;
        }
        got.push_str(&String::from_utf8_lossy(&buf[..n]));
        if got.contains("\r\n\r\n") {
            break;
        }
    }
    let took = started.elapsed();
    assert!(got.starts_with("HTTP/1.1 408"), "{got}");
    assert!(got.contains("too long"), "{got}");
    assert!(
        took >= Duration::from_secs(BODY_LIMIT_SECS - 5)
            && took < Duration::from_secs(BODY_LIMIT_SECS + 15),
        "the body limit fired at {took:?}, not near {BODY_LIMIT_SECS}s"
    );
    drop(stop);
    let _ = tokio::time::timeout(Duration::from_secs(5), serving).await;
}

/// Past the cap on open connections a new one is refused plainly and never
/// queued, and the page still works while the cap holds.
#[tokio::test]
async fn past_the_cap_a_connection_is_refused_plainly() {
    let w = World::new();
    let (stop, serving, at) = w.serving(Duration::from_secs(2)).await;
    // Open past the cap without asking anything: the accept loop must
    // count every one of them. They are opened in waves so the listen
    // backlog is never what refuses a connection.
    let mut socks = Vec::new();
    for i in 0..(MAX_CONNS + 4) {
        if i % 16 == 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        socks.push(TcpStream::connect(at).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    // Every socket is read at once, inside one short window: read one at
    // a time and the 30 s header timer closes the quiet ones while the
    // test is still halfway through the list.
    let checks: Vec<_> = socks
        .drain(..)
        .map(|mut sock| {
            tokio::spawn(async move {
                let mut buf = [0u8; 512];
                match tokio::time::timeout(Duration::from_millis(700), sock.read(&mut buf)).await {
                    Ok(Ok(0)) => "closed",
                    Ok(Ok(n)) => {
                        let said = String::from_utf8_lossy(&buf[..n]).into_owned();
                        assert!(said.starts_with("HTTP/1.1 503"), "{said}");
                        assert!(said.contains("Too many"), "{said}");
                        "answered 503"
                    }
                    Ok(Err(_)) => "reset",
                    Err(_) => "silent",
                }
            })
        })
        .collect();
    let mut refused = 0;
    let mut waiting = 0;
    for check in checks {
        match check.await.unwrap() {
            "silent" => waiting += 1,
            _ => refused += 1,
        }
    }
    assert_eq!(refused, 4, "past the cap, plainly refused");
    assert!(
        waiting <= MAX_CONNS,
        "never more than the cap open at once: {waiting}"
    );
    // The refused ones are gone; under the cap the page works again.
    drop(socks);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (got, _) = ask(
        at,
        "GET /health HTTP/1.1\r\nhost: obeya.example.org\r\n\r\n",
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 200"), "{got}");
    drop(stop);
    let _ = tokio::time::timeout(Duration::from_secs(5), serving).await;
}

/// One request with `body` as it is, as the page's origin and cookie `c`
/// send it: its status and what it said.
async fn sent(w: &World, method: Method, path: &str, c: &str, body: Vec<u8>) -> (u16, String) {
    use http_body_util::BodyExt as _;
    let req = hyper::Request::builder()
        .method(method)
        .uri(path)
        .header("host", "obeya.example.org")
        .header("origin", super::common::URL)
        .header("cookie", c)
        .body(http_body_util::Full::new(bytes::Bytes::from(body)))
        .unwrap();
    let r = std::sync::Arc::clone(&w.app).handle(req).await;
    let status = r.status().as_u16();
    let said = r.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&said).into_owned())
}

/// A JSON object of about `n` bytes.
fn object_of(n: usize) -> Vec<u8> {
    format!("{{\"x\": \"{}\"}}", "a".repeat(n)).into_bytes()
}

/// The upload's cap is the upload route's alone, and only with attachments
/// on; the report's is its own route's. Any other body takes the common cap
/// (the blind review's finding B: before, any path whose last word was
/// "files" or "report" was read to that route's cap, and only then
/// answered 404).
#[tokio::test]
async fn only_the_upload_and_the_report_routes_take_more_than_the_common_cap() {
    let mut s = site();
    s.obeya.attachments = false;
    let w = World::with_site(s);
    let c = w.sign_in("alice").await;
    let r = w
        .call(Method::POST, "/api/f/acme/chats", Some(json!({})), Some(&c))
        .await;
    assert_eq!(r.status, 201, "{}", r.text);
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let mib = object_of(1 << 20);
    for path in [
        format!("/api/f/acme/chats/{cid}/files"),
        "/api/f/acme/nothing/files".to_owned(),
        "/api/nothing/files".to_owned(),
        "/api/f/acme/t/431/report".to_owned(),
        "/api/nothing/report".to_owned(),
        "/api/nothing".to_owned(),
    ] {
        let (status, said) = sent(&w, Method::POST, &path, &c, mib.clone()).await;
        assert_eq!(status, 413, "{path}: {said}");
        assert!(
            said.contains("more than one press may send"),
            "{path}: {said}"
        );
    }
    // With attachments on, the person's own chat takes an upload's body.
    let w = World::new();
    let c = w.sign_in("alice").await;
    let r = w
        .call(Method::POST, "/api/f/acme/chats", Some(json!({})), Some(&c))
        .await;
    let cid = r.body["chat"]["cid"].as_str().unwrap().to_owned();
    let path = format!("/api/f/acme/chats/{cid}/files");
    let (status, said) = sent(&w, Method::POST, &path, &c, mib).await;
    assert_eq!(status, 400, "{said}");
}

/// A GET's body is not read: no route of the page's reads one, so a large
/// one neither costs Obeya its memory nor changes the answer.
#[tokio::test]
async fn a_gets_body_is_not_read() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let big = object_of(15 << 20);
    let (status, said) = sent(&w, Method::GET, "/api/f/acme/state", &c, big.clone()).await;
    assert_eq!(status, 200, "{said}");
    let (status, said) = sent(&w, Method::GET, "/api/me", &c, big).await;
    assert_eq!(status, 200, "{said}");
    assert!(said.contains("alice"), "{said}");
}

/// A live stream of factory acme opened over a socket as cookie `c`: the
/// socket, once the stream's 200 has come, or what came instead.
async fn live_stream(at: std::net::SocketAddr, c: &str) -> Result<TcpStream, String> {
    let mut sock = TcpStream::connect(at).await.unwrap();
    sock.write_all(
        format!(
            "GET /api/f/acme/live HTTP/1.1\r\n\
             host: obeya.example.org\r\n\
             cookie: {c}\r\n\r\n"
        )
        .as_bytes(),
    )
    .await
    .unwrap();
    let mut got = String::new();
    let mut buf = [0u8; 4096];
    while !got.contains("\r\n\r\n") {
        match tokio::time::timeout(Duration::from_secs(10), sock.read(&mut buf)).await {
            Ok(Ok(n)) if n > 0 => got.push_str(&String::from_utf8_lossy(&buf[..n])),
            other => return Err(format!("{other:?}: {got}")),
        }
    }
    if got.starts_with("HTTP/1.1 200") && got.contains("text/event-stream") {
        Ok(sock)
    } else {
        Err(got)
    }
}

/// `n` sockets opened and left quiet: never a request, never a sign-in.
/// Opened in waves, so the listen backlog is never what refuses one.
async fn quiet(at: std::net::SocketAddr, n: usize) -> Vec<TcpStream> {
    let mut socks = Vec::new();
    for i in 0..n {
        if i % 16 == 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        socks.push(TcpStream::connect(at).await.unwrap());
    }
    socks
}

/// Whether each of `socks` was answered 503 within a short window, read
/// all at once (the 30 s header timer closes quiet ones otherwise).
async fn refused_of(socks: Vec<TcpStream>) -> (usize, usize) {
    let checks: Vec<_> = socks
        .into_iter()
        .map(|mut sock| {
            tokio::spawn(async move {
                let mut buf = [0u8; 512];
                match tokio::time::timeout(Duration::from_millis(1500), sock.read(&mut buf)).await {
                    Ok(Ok(n)) if n > 0 => {
                        let said = String::from_utf8_lossy(&buf[..n]).into_owned();
                        assert!(said.starts_with("HTTP/1.1 503"), "{said}");
                        assert!(said.contains("Too many"), "{said}");
                        true
                    }
                    Ok(_) => true,
                    Err(_) => false,
                }
            })
        })
        .collect();
    let (mut refused, mut waiting) = (0, 0);
    for check in checks {
        if check.await.unwrap() {
            refused += 1;
        } else {
            waiting += 1;
        }
    }
    (refused, waiting)
}

/// Live streams, one per open tab, do not use up the places new requests
/// need: past the cap's worth of them, a signed-in API call still loads
/// and /health still answers (the blind review's finding C: behind
/// HTTP/2, a browser's six connections to one origin do not bound what
/// reaches Obeya).
#[tokio::test]
async fn live_streams_leave_the_places_new_requests_need() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let (stop, serving, at) = w.serving(Duration::from_secs(2)).await;
    let mut streams = Vec::new();
    for i in 0..(MAX_CONNS + 8) {
        match live_stream(at, &c).await {
            Ok(s) => streams.push(s),
            Err(said) => panic!("live stream {i} was not served: {said}"),
        }
    }
    let (got, _) = ask(
        at,
        "GET /health HTTP/1.1\r\nhost: obeya.example.org\r\n\r\n",
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 200"), "{got}");
    let (got, _) = ask(
        at,
        &format!(
            "GET /api/f/acme/tickets HTTP/1.1\r\nhost: obeya.example.org\r\ncookie: {c}\r\n\r\n"
        ),
    )
    .await;
    assert!(got.starts_with("HTTP/1.1 200"), "{got}");
    drop(streams);
    drop(stop);
    let _ = tokio::time::timeout(Duration::from_secs(5), serving).await;
}

/// Connections that never sign in stay under the cap while live streams
/// are open beside them: the cap's worth of quiet ones are held, and the
/// next are answered 503, plainly.
#[tokio::test]
async fn connections_that_never_sign_in_stay_under_the_cap_beside_live_streams() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let (stop, serving, at) = w.serving(Duration::from_secs(2)).await;
    let mut streams = Vec::new();
    for _ in 0..8 {
        streams.push(live_stream(at, &c).await.unwrap());
    }
    let socks = quiet(at, MAX_CONNS + 4).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (refused, waiting) = refused_of(socks).await;
    assert_eq!(
        (refused, waiting),
        (4, MAX_CONNS),
        "the cap's worth held, the rest refused"
    );
    drop(streams);
    drop(stop);
    let _ = tokio::time::timeout(Duration::from_secs(5), serving).await;
}

/// Past the cap, a request that was sent whole, body and all, still gets
/// the 503's sentence: what it sent is read before the connection is let
/// go, so the answer is not lost to a reset.
#[tokio::test]
async fn past_the_cap_the_refusal_is_read_whole_after_a_request_with_a_body() {
    let w = World::new();
    let (stop, serving, at) = w.serving(Duration::from_secs(2)).await;
    let held = quiet(at, MAX_CONNS).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut sock = TcpStream::connect(at).await.unwrap();
    let body = "x".repeat(200_000);
    let request = format!(
        "POST /api/nothing HTTP/1.1\r\n\
         host: obeya.example.org\r\n\
         content-length: {}\r\n\r\n{body}",
        body.len()
    );
    // The server may answer before all of it is sent; what counts is
    // what the client then reads.
    let _ = sock.write_all(request.as_bytes()).await;
    let mut got = Vec::new();
    let read = tokio::time::timeout(Duration::from_secs(10), sock.read_to_end(&mut got)).await;
    let said = String::from_utf8_lossy(&got).into_owned();
    assert!(
        matches!(read, Ok(Ok(_))),
        "the refusal was cut: {read:?}: {said}"
    );
    assert!(said.starts_with("HTTP/1.1 503"), "{said}");
    assert!(
        said.ends_with("Too many are asking at once. Try again soon.\"}"),
        "{said}"
    );
    drop(held);
    drop(stop);
    let _ = tokio::time::timeout(Duration::from_secs(5), serving).await;
}

/// What comes on a live stream's socket until the stream has ended: its
/// last chunk read, or the connection closed. `None` if neither came.
async fn stream_end(sock: &mut TcpStream) -> Option<String> {
    let mut got = String::new();
    let mut buf = [0u8; 4096];
    loop {
        match tokio::time::timeout(Duration::from_secs(25), sock.read(&mut buf)).await {
            Ok(Ok(0)) | Ok(Err(_)) => return Some(got),
            Ok(Ok(n)) => {
                got.push_str(&String::from_utf8_lossy(&buf[..n]));
                if got.ends_with("0\r\n\r\n") {
                    return Some(got);
                }
            }
            Err(_) => return None,
        }
    }
}

/// A live place does not outlive its stream: once a stream ends (here the
/// person signs out), its connection is closed, so it can serve nothing
/// more beside the cap. With the cap's worth of quiet connections held, a
/// request on an old stream's connection is not served (the security
/// review of the blind fixes: under keep-alive the connection kept its
/// live place and served ordinary requests outside `MAX_CONNS`).
#[tokio::test]
async fn a_live_place_does_not_outlive_its_stream() {
    let w = World::new();
    let c = w.sign_in("alice").await;
    let (stop, serving, at) = w.serving(Duration::from_secs(2)).await;
    let mut streams = Vec::new();
    for _ in 0..8 {
        streams.push(live_stream(at, &c).await.unwrap());
    }
    let out = w.call(Method::POST, "/api/signout", None, Some(&c)).await;
    assert_eq!(out.status, 200, "{}", out.text);
    for (i, sock) in streams.iter_mut().enumerate() {
        assert!(
            stream_end(sock).await.is_some(),
            "live stream {i} did not end after the sign-out"
        );
    }
    let held = quiet(at, MAX_CONNS).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut served = 0;
    for mut sock in streams {
        let _ = sock
            .write_all(b"GET /health HTTP/1.1\r\nhost: obeya.example.org\r\n\r\n")
            .await;
        let mut buf = [0u8; 512];
        if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(2), sock.read(&mut buf)).await
            && String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 200")
        {
            served += 1;
        }
    }
    assert_eq!(
        served, 0,
        "requests served on the connections of ended streams beside the cap"
    );
    drop(held);
    drop(stop);
    let _ = tokio::time::timeout(Duration::from_secs(5), serving).await;
}
