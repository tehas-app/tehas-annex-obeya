//! The removal's ownership check, asked of the file itself (OB-77g, R7):
//! a call naming another factory and a chat's id answers not done, and
//! nothing of the chat is taken: no row, no watch row, and no byte from
//! the person's files folder. The port sees the attachment's row, never
//! the bytes under it, so this test, beside the sqlite file, is the one
//! that pins them (an adapter's own contract, not a parity case: the
//! port-level half stands in `store_parity.rs`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use obeya_port::memory::{Doc, Index};
use obeya_port::store::{
    ChatKind, Chats, Command, Ledger, LineData, Lines, Owner, Shared, Speaker, Store as StorePort,
};
use obeya_store::{SqliteStore, key_of};

/// The person who goes by `login`, as the store knows them.
fn own(login: &str) -> Owner {
    Owner::new(key_of(login), login)
}

/// A chat id the store takes: eight a's and a letter of the id's
/// alphabet.
const CID: &str = "aaaaaaaab";

/// A temp folder of its own, removed when the test ends.
struct TestDir(PathBuf);

static DIRS: AtomicUsize = AtomicUsize::new(0);

impl TestDir {
    fn new() -> TestDir {
        let n = DIRS.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!(
            "obeya-store-test-{}-{n}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&p).expect("the temp folder is made");
        TestDir(p)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn doc(factory: &str, cid: &str, text: &str) -> Doc {
    Doc {
        factory: factory.to_owned(),
        cid: cid.to_owned(),
        seq: 1,
        at: 100,
        who: Speaker::Person.as_str().to_owned(),
        text: text.to_owned(),
    }
}

/// The whole chat: its row, a line, a memory row, a command carrying its
/// id, a watch row, and an attachment with its bytes on disk.
fn seed(s: &dyn StorePort, root: &Path) -> PathBuf {
    let made = s
        .make_chat(
            &own("alice"),
            "acme",
            CID,
            ChatKind::Ticket,
            Some(431),
            None,
            100,
        )
        .expect("a chat can be made")
        .expect("the chat is made");
    assert_eq!(made.cid, CID, "the chat carries the id it was given");
    s.append(
        &own("alice"),
        CID,
        150,
        Speaker::Person,
        "hello",
        LineData::default(),
    )
    .expect("a line can be appended");
    s.keep(&own("alice"), &doc("acme", CID, "hello there"))
        .expect("a line of a chat that is there is kept");
    let command = Command {
        name: "greet".to_owned(),
        text: "say hello".to_owned(),
        by: None,
        cid: Some(CID.to_owned()),
        shared: false,
        builtin: false,
    };
    s.save_command(&own("alice"), "acme", &command, 160)
        .expect("a command is saved");
    s.watch(&own("alice"), "acme", 431, CID)
        .expect("a watch row is kept");
    s.add_file(&own("alice"), CID, "f1", "a.txt", "text/plain", b"abc", 170)
        .expect("an attachment is kept");
    let bytes = root
        .join("people")
        .join(key_of("alice"))
        .join("files")
        .join("f1");
    assert!(bytes.is_file(), "the bytes stand before the removal");
    bytes
}

#[test]
fn a_removal_of_another_factory_takes_no_rows_and_no_bytes() {
    let dir = TestDir::new();
    let s = SqliteStore::open(dir.path(), || 100).expect("the store opens");
    let bytes = seed(&s, dir.path());

    let out = s
        .remove_chat(&own("alice"), "beta", CID)
        .expect("the removal answers");
    assert!(!out.done, "a removal of no chat of the factory is not done");
    assert_eq!(out.after, None, "a removal of nothing has no step after it");
    // Nothing named by the id alone was taken: the chat, its line, its
    // memory rows, the command's note, the watch row, the attachment's
    // row, and the bytes the row names.
    assert!(
        s.chat(&own("alice"), "acme", CID)
            .expect("the chat reads")
            .is_some(),
        "the chat of its own factory stands"
    );
    assert_eq!(
        s.lines(&own("alice"), CID).expect("the lines read").len(),
        1,
        "the line of the chat stands"
    );
    assert_eq!(
        s.kept(&own("alice")).expect("the kept rows read").len(),
        1,
        "the memory row of the chat stands"
    );
    let listed = s
        .commands(&own("alice"), "acme")
        .expect("the commands read");
    assert_eq!(
        listed.iter().map(|c| c.cid.as_deref()).collect::<Vec<_>>(),
        vec![Some(CID)],
        "the command keeps its note of the chat"
    );
    assert_eq!(
        s.watchers("acme", 431).expect("the watchers read").len(),
        1,
        "the watch row stands"
    );
    assert_eq!(
        s.files(&own("alice"), CID, &["f1".to_owned()])
            .expect("the files read")
            .len(),
        1,
        "the attachment's row stands"
    );
    assert!(
        bytes.is_file(),
        "a removal of another factory took no bytes"
    );

    // The owning factory's removal still takes everything, the bytes
    // first (OB-77g): the check above guards the door, not the work.
    let out = s
        .remove_chat(&own("alice"), "acme", CID)
        .expect("the removal answers");
    assert!(out.done, "the removal of its own chat is done");
    assert!(
        s.chat(&own("alice"), "acme", CID)
            .expect("the chat reads")
            .is_none(),
        "the chat is gone"
    );
    assert!(
        s.lines(&own("alice"), CID)
            .expect("the lines read")
            .is_empty(),
        "the lines are gone with it"
    );
    assert!(
        s.kept(&own("alice"))
            .expect("the kept rows read")
            .is_empty(),
        "the memory row is gone with it"
    );
    assert!(
        s.commands(&own("alice"), "acme")
            .expect("the commands read")
            .iter()
            .all(|c| c.cid.is_none()),
        "the command lost its note of the chat it was made in"
    );
    assert!(
        s.watchers("acme", 431)
            .expect("the watchers read")
            .is_empty(),
        "the watch row is gone with it"
    );
    assert!(
        s.files(&own("alice"), CID, &["f1".to_owned()])
            .expect("the files read")
            .is_empty(),
        "the attachment's row is gone with it"
    );
    assert!(!bytes.exists(), "the removal took its bytes");
}
