//! A chat that is not here is not here in one way: one that the person
//! removed before, one that never was and one of somebody else's get the same
//! answer to a removal, to the byte, by the same questions to the store. So
//! nobody learns from it that somebody else's chat is there.

use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::time::Duration;

use hyper::Method;
use serde_json::json;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::world::World;

const CID: &str = "h2j4k6m8n";
const OTHER_CID: &str = "p3q5r7s9t";
const NEVER: &str = "a2b4c6d8e";

/// person-1, who presses, with the ids they press on, what each is, and the
/// world served as it is outside.
struct Nowhere {
    w: World,
    at: std::net::SocketAddr,
    cookie: String,
    two: String,
    ids: Vec<(&'static str, String)>,
}

impl Nowhere {
    /// The ways the copy can be in. By the rights that it has in some of them
    /// nothing goes out of it.
    async fn with(copy: &str) -> Nowhere {
        let w = World::raised(&[
            ("person-1", CID, "Wombats walk at dusk."),
            ("person-2", OTHER_CID, "Emus run at dawn."),
        ]);
        let cookie = w.sign_in("old-person-1").await.cookie();
        let two = w.sign_in("old-person-2").await.cookie();
        match copy {
            "clean" => {}
            "unreadable" => w.copy_is(0o000),
            _ => w.copy_is(0o400),
        }
        for (cookie, cid) in [(&cookie, CID), (&two, OTHER_CID)] {
            let ask = json!({"log": false, "answers_ask": false});
            let path = format!("/api/f/acme/chats/{cid}");
            let r = w.call(Method::DELETE, &path, Some(ask), cookie).await;
            assert_eq!(r.status, 200, "{}", r.body);
        }
        // Made after that: an empty chat is given again.
        let theirs = w.chat(&two, "acme").await;
        assert_eq!(w.reads(&two, "acme", &theirs).await, 200);
        let elsewhere = w.chat(&cookie, "beta").await;
        match copy {
            "none" => w.day(31),
            "past its day" => {
                w.day(75);
                folder(&w, 0o500);
            }
            _ => {}
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        let app = Arc::clone(&w.app);
        tokio::spawn(app.serve(listener, std::future::pending(), Duration::ZERO));
        let ids = [
            ("removed before", CID.to_owned()),
            ("never there", NEVER.to_owned()),
            ("somebody else's", theirs),
            ("somebody else's, in the copy alone", OTHER_CID.to_owned()),
            ("their own in another factory", elsewhere),
        ];
        let all: std::collections::BTreeSet<_> = ids.iter().map(|(_, id)| id).collect();
        assert_eq!(all.len(), ids.len());
        Nowhere {
            w,
            at,
            cookie,
            two,
            ids: ids.into(),
        }
    }

    /// The whole answer to a removal of `cid`, as it comes over the wire, and
    /// what the store was asked for it, both with one word for the id.
    async fn removes(&self, cid: &str) -> (String, Vec<String>) {
        self.w.heard();
        let ask = json!({"log": false, "answers_ask": false}).to_string();
        let sent = format!(
            "DELETE /api/f/acme/chats/{cid} HTTP/1.1\r\nhost: obeya.example.org\r\n\
             origin: http://obeya.example.org\r\ncookie: {}\r\n\
             content-type: application/json\r\ncontent-length: {}\r\n\
             connection: close\r\n\r\n{ask}",
            self.cookie,
            ask.len()
        );
        let mut wire = tokio::net::TcpStream::connect(self.at).await.unwrap();
        wire.write_all(sent.as_bytes()).await.unwrap();
        let mut said = String::new();
        wire.read_to_string(&mut said).await.unwrap();
        // The time of the answer, by its nature another each time.
        let (dates, rest): (Vec<&str>, Vec<&str>) = said
            .split_inclusive("\r\n")
            .partition(|l| l.starts_with("date: "));
        assert_eq!(dates.len(), 1, "{said}");
        let heard = self.w.heard();
        let one = |s: &str| s.replace(cid, "ID");
        (one(&rest.concat()), heard.iter().map(|l| one(l)).collect())
    }
}

fn folder(w: &World, mode: u32) {
    let mode = std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(w.state(), mode).unwrap();
}

#[tokio::test]
async fn a_chat_that_is_not_here_is_not_here_in_one_way() {
    const DAY_LESS: &str = "A safety copy may still hold something of yours.\"";
    const WITH_DAY: &str = "A safety copy may still hold something of yours until ";
    for (copy, and) in [
        ("none", "not here.\"}"),
        ("clean", "not here.\"}"),
        ("not to be written", WITH_DAY),
        ("unreadable", WITH_DAY),
        ("past its day", DAY_LESS),
    ] {
        let n = Nowhere::with(copy).await;
        // In turn, so none is always the first of its minute, and each both
        // with a look through the copy due and without.
        for minutes in [0, 2] {
            let mut first = None;
            for turn in 0..n.ids.len() * 2 {
                let (what, cid) = &n.ids[(turn * 3 + 1) % n.ids.len()];
                n.w.minutes(minutes);
                let it = n.removes(cid).await;
                assert!(
                    it.0.starts_with("HTTP/1.1 404 "),
                    "{copy}, {what}: {}",
                    it.0
                );
                assert!(it.0.contains("\"This chat is not here."), "{}", it.0);
                assert!(it.0.contains(and), "{copy}, {what}: {}", it.0);
                // Where the copy is told of, a page has the sentence as a
                // notice too, and without one the answer has no such field.
                let said = it.0.rsplit_once("\r\n\r\n").unwrap().1;
                let said: serde_json::Value = serde_json::from_str(said).unwrap();
                let want = match copy {
                    "none" | "clean" => json!({"error": "This chat is not here."}),
                    _ => json!({"error": said["error"], "notice": said["error"]}),
                };
                assert_eq!(said, want, "{copy}, {what}");
                let others: Vec<_> = it.1.iter().filter(|l| l.contains("person-2")).collect();
                assert_eq!(others, Vec::<&String>::new(), "{copy}, {what}");
                assert!(it.1.iter().any(|l| l.starts_with("left_in_copy_of ")));
                let first = first.get_or_insert_with(|| it.clone());
                assert_eq!(*first, it, "{copy}, {what}");
            }
        }
        folder(&n.w, 0o700);
    }
}

/// Somebody else's work on their chats holds up nobody who presses on one of
/// them: it cannot be seen from outside.
#[tokio::test]
async fn whoever_presses_on_anothers_chat_does_not_wait_for_them() {
    let n = Nowhere::with("not to be written").await;
    let n = Arc::new(n);
    let theirs = n.ids[2].1.clone();
    n.w.memory.hold();
    let of = Arc::clone(&n);
    let removal = tokio::spawn(async move {
        let ask = json!({"log": false, "answers_ask": false});
        let path = format!("/api/f/acme/chats/{theirs}");
        of.w.call(Method::DELETE, &path, Some(ask), &of.two).await
    });
    while n.w.memory.waiting() == 0 {
        assert!(!removal.is_finished(), "{:?}", removal.await.unwrap().body);
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let file = n.w.is_written("person-2");
    let mut all = Vec::new();
    for (_, cid) in &n.ids {
        let answer = tokio::time::timeout(Duration::from_secs(3), n.removes(cid));
        all.push(answer.await.expect("it waits for nobody"));
        assert!(!removal.is_finished());
    }
    all.dedup();
    assert_eq!(all.len(), 1);
    file.execute_batch("ROLLBACK").unwrap();
    n.w.memory.let_go();
    assert_eq!(removal.await.unwrap().status, 200);
}
