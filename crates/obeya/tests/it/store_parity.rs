//! The store answers one contract, asked of the fake and the file alike
//! (OB-77g, R7): one set of port-level cases over `&dyn Store`, each run
//! twice, once on the tests' `FakeStore` and once on `SqliteStore` opened
//! on a temp dir. Where the two answer differently at the port, a case
//! here goes red; the corruption and contract tests in `store.rs` stay
//! the file's own and are not repeated here.

use std::collections::BTreeSet;

use obeya_core::asks::DraftKind;
use obeya_port::memory::Doc;
use obeya_port::store::{
    Chat, ChatKind, Command, Draft, Fail as StoreFail, File, Holding, LineData, Speaker, Stale,
    Store as StorePort, StoredDraft, Use,
};
use obeya_store::SqliteStore;

use crate::common::{FakeStore, NOW, TestDir, own};

/// The cases ask both stores as one port: the fake first, then the real
/// adapter opened on a temp dir of its own. `named` says which store an
/// assertion names on failure.
fn ask_both(named: fn(&dyn StorePort, &str)) {
    let dir = TestDir::new();
    let fake = FakeStore::new(&dir.path().join("fake-home"));
    named(&fake, "the fake");
    let real = SqliteStore::open(dir.path(), obeya::clock::now_ms).expect("the store opens");
    named(&real, "the file");
}

/// A chat id the store takes: eight a's and a letter of the id's
/// alphabet, which leaves out `i`, `l`, `o` and some digits.
fn cid(i: usize) -> String {
    let alphabet = ['b', 'c', 'd', 'e', 'f', 'g', 'h', 'j', 'k'];
    format!("aaaaaaaa{}", alphabet[i - 1])
}

fn doc(factory: &str, cid: &str, text: &str) -> Doc {
    Doc {
        factory: factory.to_owned(),
        cid: cid.to_owned(),
        seq: 1,
        at: NOW,
        who: Speaker::Person.as_str().to_owned(),
        text: text.to_owned(),
    }
}

fn made(store: &dyn StorePort, factory: &str, id: &str, ticket: Option<u64>, at: i64) {
    let made = store
        .make_chat(
            &own("alice"),
            factory,
            id,
            ChatKind::Ticket,
            ticket,
            None,
            at,
        )
        .expect("a chat can be made");
    assert!(made.is_some(), "the chat {id} was made");
}

fn draft() -> Draft {
    Draft {
        kind: DraftKind::Idea,
        title: "A draft".to_owned(),
        body: "Its body".to_owned(),
        epic: None,
        split: false,
        subs: vec![],
        filed: None,
        shaped: None,
    }
}

/// A person's chats list newest first, and a line moves its chat to the
/// top with its version; `bump` answers once on the version it saw.
fn case_chats_list_newest_first(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), Some(431), 100);
    made(store, "acme", &cid(2), Some(432), 300);
    made(store, "acme", &cid(3), Some(433), 200);
    let listed = |store: &dyn StorePort| {
        store
            .chats(&own("alice"), "acme")
            .unwrap_or_else(|e| panic!("{who}: the chats read: {e}"))
    };
    assert_eq!(
        listed(store)
            .iter()
            .map(|c| (c.cid.as_str(), c.at, c.version))
            .collect::<Vec<_>>(),
        vec![
            (cid(2).as_str(), 300, 1),
            (cid(3).as_str(), 200, 1),
            (cid(1).as_str(), 100, 1)
        ],
        "{who}: the chats list newest first"
    );
    assert_eq!(
        store
            .chat_about(&own("alice"), "acme", 431)
            .expect("the chat about a ticket reads")
            .map(|c| c.cid),
        Some(cid(1)),
        "{who}: the chat about ticket 431"
    );
    assert!(
        store
            .chat_about(&own("alice"), "acme", 999)
            .expect("the chat about a ticket reads")
            .is_none(),
        "{who}: no chat is about ticket 999"
    );
    let (_, version) = store
        .append(
            &own("alice"),
            &cid(1),
            400,
            Speaker::Person,
            "hello",
            LineData::default(),
        )
        .expect("a line can be appended");
    assert_eq!(version, 2, "{who}: the append is the chat's second version");
    assert_eq!(
        listed(store)
            .iter()
            .map(|c| (c.cid.as_str(), c.at))
            .collect::<Vec<_>>(),
        vec![
            (cid(1).as_str(), 400),
            (cid(2).as_str(), 300),
            (cid(3).as_str(), 200)
        ],
        "{who}: the line moved its chat to the top"
    );
    assert_eq!(
        store
            .bump(&own("alice"), &cid(1), 2)
            .expect("the bump reads"),
        Ok(3),
        "{who}: the bump goes up on the version it saw"
    );
    assert_eq!(
        store
            .bump(&own("alice"), &cid(1), 2)
            .expect("the bump reads"),
        Err(Stale::Changed(3)),
        "{who}: a bump on a version the store left behind is stale"
    );
    assert_eq!(
        store
            .bump(&own("alice"), &cid(9), 1)
            .expect("the bump reads"),
        Err(Stale::Gone),
        "{who}: a bump on no chat is gone"
    );
}

#[test]
fn chats_list_newest_first_and_their_versions_move() {
    ask_both(case_chats_list_newest_first);
}

/// A line appends in order, with the chat's at and version; a whole
/// answer appends all its lines and bumps once.
fn case_lines_append_in_order(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), Some(431), 100);
    let read = |store: &dyn StorePort| {
        store
            .lines(&own("alice"), &cid(1))
            .unwrap_or_else(|e| panic!("{who}: the lines read: {e}"))
    };
    let (line, version) = store
        .append(
            &own("alice"),
            &cid(1),
            200,
            Speaker::Helper,
            "first",
            LineData::default(),
        )
        .expect("a line can be appended");
    assert_eq!(
        (line.seq, line.at, &line.who, line.text.as_str(), version),
        (1, 200, &Speaker::Helper, "first", 2),
        "{who}: the appended line and the chat's new version"
    );
    let chat = store
        .chat(&own("alice"), "acme", &cid(1))
        .expect("the chat reads")
        .expect("the chat is there");
    assert_eq!(
        (chat.at, chat.version),
        (200, 2),
        "{who}: the chat moved up"
    );

    let kept = store
        .append_all(
            &own("alice"),
            &cid(1),
            300,
            &[
                (Speaker::Helper, "second", LineData::default()),
                (Speaker::Note, "third", LineData::default()),
            ],
            Some((&draft(), Some("Renamed"))),
        )
        .expect("an answer can be appended");
    assert_eq!(
        kept.iter()
            .map(|l| (l.seq, l.who.as_str(), l.text.as_str()))
            .collect::<Vec<_>>(),
        vec![(2, "helper", "second"), (3, "note", "third")],
        "{who}: the answer's lines follow in order"
    );
    let chat = store
        .chat(&own("alice"), "acme", &cid(1))
        .expect("the chat reads")
        .expect("the chat is there");
    assert_eq!(
        (chat.at, chat.version),
        (300, 3),
        "{who}: the whole answer bumps once"
    );
    assert_eq!(
        chat.title.as_deref(),
        Some("Renamed"),
        "{who}: the answer renamed the chat"
    );
    assert_eq!(
        chat.draft,
        Some(StoredDraft::Draft(draft())),
        "{who}: the answer's draft is kept"
    );
    assert!(!chat.kept, "{who}: a new draft is not kept");
    assert_eq!(
        read(store)
            .iter()
            .map(|l| (l.seq, l.at, l.who.as_str(), l.text.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (1, 200, "helper", "first"),
            (2, 300, "helper", "second"),
            (3, 300, "note", "third"),
        ],
        "{who}: the lines read back in order"
    );
    assert_eq!(
        store
            .line(&own("alice"), &cid(1), 2)
            .expect("the line reads")
            .map(|l| l.text),
        Some("second".to_owned()),
        "{who}: the line of that seq reads"
    );
    assert!(
        store
            .line(&own("alice"), &cid(1), 9)
            .expect("the line reads")
            .is_none(),
        "{who}: no line has that seq"
    );
}

#[test]
fn lines_append_in_order_and_bump_their_chat() {
    ask_both(case_lines_append_in_order);
}

/// Every turn under way ends with one line each, marked unread, and
/// resets, so nothing waits after it.
fn case_cut_turns_ends_waiting_chats(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), Some(431), 100);
    made(store, "acme", &cid(2), Some(432), 100);
    made(store, "acme", &cid(3), Some(433), 100);
    store
        .turn_started(&own("alice"), &cid(1))
        .expect("a turn starts");
    store
        .turn_started(&own("alice"), &cid(1))
        .expect("a second turn starts");
    store
        .turn_started(&own("alice"), &cid(2))
        .expect("a turn starts");
    assert_eq!(
        store
            .turns_under_way(&own("alice"))
            .unwrap_or_else(|e| panic!("{who}: the turns read: {e}")),
        vec![cid(1), cid(2)],
        "{who}: the waiting chats list in id order"
    );
    let ended = store
        .cut_turns(
            &own("alice"),
            500,
            (Speaker::Note, "a turn ended", &LineData::default()),
        )
        .expect("the turns cut");
    assert_eq!(
        ended,
        vec![cid(1), cid(2)],
        "{who}: the cut names the chats it ended, in id order"
    );
    for id in [cid(1), cid(2)] {
        let chat = store
            .chat(&own("alice"), "acme", &id)
            .expect("the chat reads")
            .expect("the chat is there");
        assert_eq!(
            (chat.unread.as_deref(), chat.at, chat.version),
            (Some("a reply"), 500, 2),
            "{who}: the ended chat shows its cut line and a new version"
        );
        assert_eq!(
            store
                .lines(&own("alice"), &id)
                .unwrap_or_else(|e| panic!("{who}: the lines read: {e}"))
                .iter()
                .map(|l| (l.seq, l.who.as_str(), l.text.as_str()))
                .collect::<Vec<_>>(),
            vec![(1, "note", "a turn ended")],
            "{who}: the cut line is kept last"
        );
    }
    let chat = store
        .chat(&own("alice"), "acme", &cid(3))
        .expect("the chat reads")
        .expect("the chat is there");
    assert_eq!(
        (chat.unread.as_deref(), chat.version),
        (None, 1),
        "{who}: a chat that never waited is left alone"
    );
    assert!(
        store
            .turns_under_way(&own("alice"))
            .unwrap_or_else(|e| panic!("{who}: the turns read: {e}"))
            .is_empty(),
        "{who}: nothing waits after the cut"
    );
    assert_eq!(
        store
            .cut_turns(
                &own("alice"),
                600,
                (Speaker::Note, "again", &LineData::default())
            )
            .expect("the turns cut again"),
        Vec::<String>::new(),
        "{who}: a second cut ends nothing"
    );
}

#[test]
fn cut_turns_ends_every_waiting_chat_and_resets() {
    ask_both(case_cut_turns_ends_waiting_chats);
}

/// A line's data is replaced with the chat's version up; a seq of no line
/// changes no line and no row, and a chat that is not there answers as a
/// write that failed.
fn case_set_line_data_bumps_and_no_line_changes_nothing(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), Some(431), 100);
    store
        .append(
            &own("alice"),
            &cid(1),
            200,
            Speaker::Helper,
            "asked",
            LineData::default(),
        )
        .expect("a line can be appended");
    let marked = LineData {
        failed: true,
        ..LineData::default()
    };
    let version = store
        .set_line_data(&own("alice"), &cid(1), 1, &marked)
        .expect("the data is set");
    assert_eq!(
        version, 3,
        "{who}: the data set is the chat's third version"
    );
    let line = store
        .line(&own("alice"), &cid(1), 1)
        .expect("the line reads")
        .expect("the line is there");
    assert!(
        line.data.failed,
        "{who}: the line reads back with its data set"
    );
    assert!(!line.data.unread(), "{who}: the data reads as its type");
    let version = store
        .set_line_data(&own("alice"), &cid(1), 0, &LineData::default())
        .expect("a seq of no line is set");
    assert_eq!(
        version, 4,
        "{who}: the chat still answers with a new version"
    );
    assert!(
        store
            .line(&own("alice"), &cid(1), 0)
            .expect("the line reads")
            .is_none(),
        "{who}: a seq of zero is no line, never the first"
    );
    let line = store
        .line(&own("alice"), &cid(1), 1)
        .expect("the line reads")
        .expect("the line is there");
    assert!(
        line.data.failed,
        "{who}: the seq of no line changed no line"
    );
    assert_eq!(
        store.set_line_data(&own("alice"), &cid(9), 1, &LineData::default()),
        Err(StoreFail::Unwritable),
        "{who}: a line of no chat is a write that failed"
    );
}

#[test]
fn set_line_data_bumps_and_a_seq_of_no_line_changes_no_row() {
    ask_both(case_set_line_data_bumps_and_no_line_changes_nothing);
}

/// The memory index forgets one factory's chat only: rows of another
/// factory with the same id stand, as the file's DELETE names both
/// (OB-77g: the fake once dropped them by id alone, the drift in the
/// final grade's verify-4, finding 3).
fn case_forget_removes_only_that_factorys_rows(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), Some(431), 100);
    made(store, "other", &cid(2), Some(432), 100);
    store
        .keep(&own("alice"), &doc("acme", &cid(1), "acme words"))
        .expect("a line of a chat that is there is kept");
    store
        .keep(&own("alice"), &doc("other", &cid(2), "other words"))
        .expect("a line of a chat that is there is kept");
    // A row of a factory and chat the person has no chat in is not kept,
    // as the file's keep checks both before it inserts.
    store
        .keep(&own("alice"), &doc("acme", &cid(2), "nowhere words"))
        .expect("a keep of no chat answers");
    // The pinned drift: the id of a chat of acme, named with another
    // factory, forgets nothing of acme.
    store
        .forget(&own("alice"), "other", &cid(1))
        .expect("a forget of no rows answers");
    let kept = store
        .kept(&own("alice"))
        .unwrap_or_else(|e| panic!("{who}: the kept rows read: {e}"));
    assert_eq!(
        kept.iter()
            .map(|d| (d.factory.as_str(), d.cid.as_str(), d.text.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("acme", cid(1).as_str(), "acme words"),
            ("other", cid(2).as_str(), "other words")
        ],
        "{who}: a forget of another factory removed nothing"
    );
    store
        .forget(&own("alice"), "acme", &cid(1))
        .expect("the forget answers");
    let kept = store
        .kept(&own("alice"))
        .unwrap_or_else(|e| panic!("{who}: the kept rows read: {e}"));
    assert_eq!(
        kept.iter()
            .map(|d| (d.factory.as_str(), d.cid.as_str()))
            .collect::<Vec<_>>(),
        vec![("other", cid(2).as_str())],
        "{who}: the forget removed its own factory's chat only"
    );
    store
        .forget_all(&own("alice"), None)
        .expect("the clearing answers");
    assert!(
        store
            .kept(&own("alice"))
            .unwrap_or_else(|e| panic!("{who}: the kept rows read: {e}"))
            .is_empty(),
        "{who}: the clearing left no row"
    );
}

#[test]
fn forget_removes_one_factorys_chat_only() {
    ask_both(case_forget_removes_only_that_factorys_rows);
}

/// One chat id never serves a person in two factories: the second make
/// answers none, as the id is taken, and keeping a second row under it
/// is a write that failed, as the file's primary key says.
fn case_one_cid_never_serves_two_factories(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), Some(431), 100);
    assert!(
        store.has_cid(&own("alice"), &cid(1)).expect("the id reads"),
        "{who}: the id is taken"
    );
    assert_eq!(
        store.make_chat(
            &own("alice"),
            "other",
            &cid(1),
            ChatKind::Ticket,
            Some(432),
            None,
            200
        ),
        Ok(None),
        "{who}: a make over a taken id, in another factory, answers none"
    );
    assert!(
        store
            .chats(&own("alice"), "other")
            .unwrap_or_else(|e| panic!("{who}: the chats read: {e}"))
            .is_empty(),
        "{who}: no chat stands in the other factory"
    );
    let second = Chat {
        cid: cid(1),
        factory: "other".to_owned(),
        helper: "helper".to_owned(),
        title: None,
        kind: ChatKind::Ticket,
        ticket: Some(432),
        draft: None,
        kept: false,
        filed: None,
        pinned_at: None,
        unread: None,
        at: 200,
        version: 1,
    };
    assert_eq!(
        store.add_chat(&own("alice"), &second),
        Err(StoreFail::Unwritable),
        "{who}: a second chat under one id is a write that failed"
    );
}

#[test]
fn one_cid_never_serves_two_factories() {
    ask_both(case_one_cid_never_serves_two_factories);
}

/// A line whose chat row is not there is a write that failed, never a
/// line kept beside nothing.
fn case_a_line_without_its_chat_row_is_unwritable(store: &dyn StorePort, who: &str) {
    assert_eq!(
        store.append(
            &own("alice"),
            &cid(9),
            200,
            Speaker::Person,
            "hello",
            LineData::default(),
        ),
        Err(StoreFail::Unwritable),
        "{who}: a line of no chat is a write that failed"
    );
    assert_eq!(
        store.append_all(
            &own("alice"),
            &cid(9),
            200,
            &[(Speaker::Helper, "answer", LineData::default())],
            None,
        ),
        Err(StoreFail::Unwritable),
        "{who}: an answer of no chat is a write that failed"
    );
    assert!(
        store
            .lines(&own("alice"), &cid(9))
            .unwrap_or_else(|e| panic!("{who}: the lines read: {e}"))
            .is_empty(),
        "{who}: the failed writes kept no line"
    );
}

#[test]
fn a_line_without_its_chat_row_is_unwritable() {
    ask_both(case_a_line_without_its_chat_row_is_unwritable);
}

/// Pinned chats of a factory answer in pin order, and pins of one
/// factory say nothing of another.
fn case_pins_answer_in_pin_order(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), Some(431), 100);
    made(store, "acme", &cid(2), Some(432), 100);
    made(store, "acme", &cid(3), Some(433), 100);
    made(store, "other", &cid(4), Some(434), 100);
    store
        .set_pinned(&own("alice"), &cid(1), Some(30))
        .expect("a pin is set");
    store
        .set_pinned(&own("alice"), &cid(2), Some(10))
        .expect("a pin is set");
    store
        .set_pinned(&own("alice"), &cid(3), Some(20))
        .expect("a pin is set");
    store
        .set_pinned(&own("alice"), &cid(4), Some(15))
        .expect("a pin is set");
    let pins = |factory: &str| {
        store
            .pins(&own("alice"), factory)
            .unwrap_or_else(|e| panic!("{who}: the pins read: {e}"))
    };
    assert_eq!(
        pins("acme"),
        vec![cid(2), cid(3), cid(1)],
        "{who}: the pins answer in pin order"
    );
    assert_eq!(
        pins("other"),
        vec![cid(4)],
        "{who}: another factory's pin stands alone"
    );
    store
        .set_pinned(&own("alice"), &cid(2), None)
        .expect("a pin is lifted");
    assert_eq!(
        pins("acme"),
        vec![cid(3), cid(1)],
        "{who}: the lifted pin is gone from the order"
    );
}

#[test]
fn pins_answer_in_pin_order() {
    ask_both(case_pins_answer_in_pin_order);
}

/// The limits count uses since a moment, and a use of today forgets the
/// ones two days old, as the file keeps uses for two days.
fn case_uses_are_counted_and_old_ones_are_forgotten(store: &dyn StorePort, who: &str) {
    store
        .used(&own("alice"), Use::Message, 2, NOW)
        .expect("a use is kept");
    store
        .used(&own("alice"), Use::Message, 3, NOW)
        .expect("a use is kept");
    store
        .used(&own("alice"), Use::Tokens, 40, NOW)
        .expect("a use is kept");
    assert_eq!(
        store
            .uses_since(&own("alice"), Use::Message, NOW)
            .unwrap_or_else(|e| panic!("{who}: the uses read: {e}")),
        5,
        "{who}: the messages of today count"
    );
    assert_eq!(
        store
            .uses_since(&own("alice"), Use::Tokens, NOW)
            .unwrap_or_else(|e| panic!("{who}: the uses read: {e}")),
        40,
        "{who}: the tokens of today count, and no message counts as a token"
    );
    assert_eq!(
        store
            .uses_since(&own("alice"), Use::Message, NOW + 1)
            .unwrap_or_else(|e| panic!("{who}: the uses read: {e}")),
        0,
        "{who}: nothing counts after it happened"
    );
    // Three days old: a use kept before, and one now that forgets it.
    store
        .used(&own("alice"), Use::Message, 7, NOW - 3 * 86_400_000)
        .expect("an old use is kept");
    store
        .used(&own("alice"), Use::Message, 1, NOW)
        .expect("a use is kept");
    assert_eq!(
        store
            .uses_since(&own("alice"), Use::Message, NOW - 4 * 86_400_000)
            .unwrap_or_else(|e| panic!("{who}: the uses read: {e}")),
        6,
        "{who}: the use two days past is forgotten, the rest still count"
    );
    store
        .forget_uses(&own("alice"))
        .expect("the uses are forgotten");
    assert_eq!(
        store
            .uses_since(&own("alice"), Use::Message, 0)
            .unwrap_or_else(|e| panic!("{who}: the uses read: {e}")),
        0,
        "{who}: the clearing leaves nothing to count"
    );
}

#[test]
fn uses_are_counted_and_old_ones_are_forgotten() {
    ask_both(case_uses_are_counted_and_old_ones_are_forgotten);
}

/// A removal may only touch the chat its factory owns (OB-77g, hard
/// rule 3): naming another factory with a chat's id answers not done,
/// and leaves the chat row, its lines, its memory rows, the commands'
/// note of it, the watch row and the attachment's row whole. The bytes
/// under the attachment are the store's own, unseen at the port, so the
/// file takes them in its own test beside the sqlite file
/// (`crates/store/tests/remove_of_the_wrong_factory.rs`).
fn case_removal_of_another_factory_touches_nothing(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), Some(431), 100);
    store
        .append(
            &own("alice"),
            &cid(1),
            150,
            Speaker::Person,
            "hello",
            LineData::default(),
        )
        .expect("a line can be appended");
    store
        .append(
            &own("alice"),
            &cid(1),
            160,
            Speaker::Helper,
            "back",
            LineData::default(),
        )
        .expect("a line can be appended");
    store
        .keep(&own("alice"), &doc("acme", &cid(1), "hello there"))
        .expect("a line of a chat that is there is kept");
    let command = Command {
        name: "greet".to_owned(),
        text: "say hello".to_owned(),
        by: None,
        cid: Some(cid(1)),
        shared: false,
        builtin: false,
    };
    store
        .save_command(&own("alice"), "acme", &command, 170)
        .expect("a command is saved");
    store
        .watch(&own("alice"), "acme", 431, &cid(1))
        .expect("a watch row is kept");
    store
        .add_file(
            &own("alice"),
            &cid(1),
            "f1",
            "note.txt",
            "text/plain",
            b"bytes",
            180,
        )
        .expect("an attachment is kept");
    // The chat is acme's, so a removal naming another factory and this
    // id is a removal of nothing: it may take no row named by id alone.
    let out = store
        .remove_chat(&own("alice"), "other", &cid(1))
        .unwrap_or_else(|e| panic!("{who}: the removal answers: {e}"));
    assert!(
        !out.done,
        "{who}: a removal of no chat of the factory is not done"
    );
    assert_eq!(
        out.after, None,
        "{who}: a removal of nothing has no step after it"
    );
    assert!(
        store
            .chat(&own("alice"), "acme", &cid(1))
            .expect("the chat reads")
            .is_some(),
        "{who}: the chat of its own factory stands"
    );
    assert_eq!(
        store
            .lines(&own("alice"), &cid(1))
            .unwrap_or_else(|e| panic!("{who}: the lines read: {e}"))
            .iter()
            .map(|l| l.seq)
            .collect::<Vec<_>>(),
        vec![1, 2],
        "{who}: the lines of the chat stand"
    );
    let kept = store
        .kept(&own("alice"))
        .unwrap_or_else(|e| panic!("{who}: the kept rows read: {e}"));
    assert_eq!(
        kept.iter()
            .map(|d| (d.factory.as_str(), d.cid.as_str()))
            .collect::<Vec<_>>(),
        vec![("acme", cid(1).as_str())],
        "{who}: the memory rows of the chat stand"
    );
    let listed = store
        .commands(&own("alice"), "acme")
        .unwrap_or_else(|e| panic!("{who}: the commands read: {e}"));
    assert_eq!(
        listed
            .iter()
            .map(|c| (c.name.as_str(), c.cid.as_deref()))
            .collect::<Vec<_>>(),
        vec![("greet", Some(cid(1).as_str()))],
        "{who}: the command keeps its note of the chat"
    );
    assert_eq!(
        store
            .watched(&own("alice"), "acme")
            .unwrap_or_else(|e| panic!("{who}: the watched read: {e}")),
        BTreeSet::from([431]),
        "{who}: the ticket stays watched"
    );
    assert_eq!(
        store
            .watchers("acme", 431)
            .unwrap_or_else(|e| panic!("{who}: the watchers read: {e}"))
            .iter()
            .map(|(_, c)| c.as_str())
            .collect::<Vec<_>>(),
        vec![cid(1).as_str()],
        "{who}: the watch row stands"
    );
    assert_eq!(
        store
            .files(&own("alice"), &cid(1), &["f1".to_owned()])
            .unwrap_or_else(|e| panic!("{who}: the files read: {e}")),
        vec![File {
            id: "f1".to_owned(),
            name: "note.txt".to_owned(),
            kind: "text/plain".to_owned(),
            size: 5,
        }],
        "{who}: the attachment's row stands"
    );
}

#[test]
fn a_removal_of_another_factory_touches_nothing() {
    ask_both(case_removal_of_another_factory_touches_nothing);
}

fn upload(store: &dyn StorePort, cid: &str, id: &str) -> Result<(), StoreFail> {
    store.add_file(
        &own("alice"),
        cid,
        id,
        "note.txt",
        "text/plain",
        b"bytes",
        180,
    )
}

/// A chat's removal is the end of its attachments: one sent to it after
/// that is refused (OB-77g, hard rule 3).
fn case_an_upload_to_a_removed_chat_is_refused(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), None, 100);
    assert_eq!(upload(store, &cid(1), "f1"), Ok(()), "{who}: the first");
    let out = store
        .remove_chat(&own("alice"), "acme", &cid(1))
        .unwrap_or_else(|e| panic!("{who}: the removal answers: {e}"));
    assert!(out.done, "{who}: the chat is removed");
    assert_eq!(
        upload(store, &cid(1), "f2"),
        Err(StoreFail::Unwritable),
        "{who}: the chat is gone"
    );
    let ids = ["f1".to_owned(), "f2".to_owned()];
    assert_eq!(
        store.files(&own("alice"), &cid(1), &ids),
        Ok(vec![]),
        "{who}: no attachment is listed"
    );
}

#[test]
fn an_upload_to_a_removed_chat_is_refused() {
    ask_both(case_an_upload_to_a_removed_chat_is_refused);
}

/// After a clearing, an attachment in a new chat is kept as before it.
fn case_an_upload_after_a_clearing_is_kept(store: &dyn StorePort, who: &str) {
    made(store, "acme", &cid(1), None, 100);
    assert_eq!(upload(store, &cid(1), "f1"), Ok(()), "{who}: the first");
    let out = store
        .clear(&own("alice"), None)
        .unwrap_or_else(|e| panic!("{who}: the clearing answers: {e}"));
    assert_eq!(out.done.chats, 1, "{who}: the history is cleared");
    made(store, "acme", &cid(2), None, 200);
    assert_eq!(upload(store, &cid(2), "f2"), Ok(()), "{who}: the next");
    let listed = store
        .files(&own("alice"), &cid(2), &["f2".to_owned()])
        .unwrap_or_else(|e| panic!("{who}: the files read: {e}"));
    assert_eq!(
        listed.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
        ["f2"],
        "{who}: the attachment is listed"
    );
}

#[test]
fn an_upload_after_a_clearing_is_kept() {
    ask_both(case_an_upload_after_a_clearing_is_kept);
}

/// The held totals answer alike from the fake and the file, and fall
/// when a chat's removal takes its files (#346).
fn case_holding_counts_and_falls(store: &dyn StorePort, who: &str) {
    assert_eq!(
        store.holding(&own("alice")),
        Ok(Holding::default()),
        "{who}: a person with no files holds none"
    );
    made(store, "acme", &cid(1), None, 100);
    made(store, "acme", &cid(2), None, 101);
    assert_eq!(upload(store, &cid(1), "f1"), Ok(()), "{who}: the first");
    assert_eq!(upload(store, &cid(2), "f2"), Ok(()), "{who}: the second");
    assert_eq!(
        store.holding(&own("alice")),
        Ok(Holding {
            files: 2,
            bytes: 10
        }),
        "{who}: the totals count both chats"
    );
    let out = store
        .remove_chat(&own("alice"), "acme", &cid(1))
        .unwrap_or_else(|e| panic!("{who}: the removal answers: {e}"));
    assert!(out.done, "{who}: the removal is done");
    assert_eq!(
        store.holding(&own("alice")),
        Ok(Holding { files: 1, bytes: 5 }),
        "{who}: the removal frees its files"
    );
}

#[test]
fn holding_counts_and_falls_alike() {
    ask_both(case_holding_counts_and_falls);
}

/// What a person keeps of `factory`, as the port reads it: chats, recent
/// tickets, watched tickets and the memory lines of that factory, and
/// the files of its chats.
fn of_factory(
    store: &dyn StorePort,
    login: &str,
    factory: &str,
    who: &str,
) -> (usize, usize, usize, usize, usize) {
    let chats = store
        .chats(&own(login), factory)
        .unwrap_or_else(|e| panic!("{who}: the chats read: {e}"));
    let mut files = 0;
    for c in &chats {
        files += store
            .files(
                &own(login),
                &c.cid,
                &["f1".to_owned(), "f2".to_owned(), "f3".to_owned()],
            )
            .unwrap_or_else(|e| panic!("{who}: the files read: {e}"))
            .len();
    }
    let recent = store
        .recent(&own(login), factory)
        .unwrap_or_else(|e| panic!("{who}: the recent read: {e}"));
    let watched = store
        .watched(&own(login), factory)
        .unwrap_or_else(|e| panic!("{who}: the watched read: {e}"));
    let kept = store
        .kept(&own(login))
        .unwrap_or_else(|e| panic!("{who}: the kept rows read: {e}"));
    let lines = kept.iter().filter(|d| d.factory == factory).count();
    (chats.len(), files, recent.len(), watched.len(), lines)
}

/// Some of everything a clearing removes, in `factory`, for `login`, in a
/// chat `id` about ticket `issue`, with file `file`.
fn history(store: &dyn StorePort, login: &str, factory: &str, id: &str, issue: u64, file: &str) {
    let made = store
        .make_chat(
            &own(login),
            factory,
            id,
            ChatKind::Ticket,
            Some(issue),
            None,
            100,
        )
        .expect("a chat can be made");
    assert!(made.is_some(), "the chat {id} was made");
    store
        .add_file(
            &own(login),
            id,
            file,
            "note.txt",
            "text/plain",
            b"bytes",
            180,
        )
        .expect("the file is kept");
    store
        .keep(&own(login), &doc(factory, id, "some words"))
        .expect("the line is kept");
    store
        .opened(&own(login), factory, issue, 100)
        .expect("the ticket is opened");
    store
        .watch(&own(login), factory, issue, id)
        .expect("the ticket is watched");
}

/// A clearing of one factory takes that factory's history of that person
/// alone: their history in another factory, and every other person's, is
/// as it was. A clearing of every factory then takes the rest.
fn case_a_factorys_clearing_takes_that_factory_alone(store: &dyn StorePort, who: &str) {
    history(store, "alice", "acme", &cid(1), 431, "f1");
    history(store, "alice", "beta", &cid(2), 432, "f2");
    history(store, "bob", "acme", &cid(3), 431, "f3");
    let out = store
        .clear(&own("alice"), Some(&["acme"]))
        .unwrap_or_else(|e| panic!("{who}: the clearing answers: {e}"));
    assert_eq!(
        (out.done.chats, out.done.recent),
        (1, 1),
        "{who}: what the clearing removed"
    );
    assert_eq!(
        of_factory(store, "alice", "acme", who),
        (0, 0, 0, 0, 0),
        "{who}: nothing of acme is left"
    );
    assert_eq!(
        of_factory(store, "alice", "beta", who),
        (1, 1, 1, 1, 1),
        "{who}: beta is as it was"
    );
    assert_eq!(
        of_factory(store, "bob", "acme", who),
        (1, 1, 1, 1, 1),
        "{who}: bob's acme is as it was"
    );
    let out = store
        .clear(&own("alice"), None)
        .unwrap_or_else(|e| panic!("{who}: the clearing answers: {e}"));
    assert_eq!(out.done.chats, 1, "{who}: the whole clearing");
    assert_eq!(
        of_factory(store, "alice", "beta", who),
        (0, 0, 0, 0, 0),
        "{who}: nothing of beta is left"
    );
    assert_eq!(
        of_factory(store, "bob", "acme", who),
        (1, 1, 1, 1, 1),
        "{who}: bob's acme is still as it was"
    );
}

#[test]
fn a_factorys_clearing_takes_that_factory_alone() {
    ask_both(case_a_factorys_clearing_takes_that_factory_alone);
}

/// The memory index forgets one factory's lines whole, and keeps every
/// other factory's and every other person's.
fn case_forget_all_of_one_factory_keeps_the_others(store: &dyn StorePort, who: &str) {
    history(store, "alice", "acme", &cid(1), 431, "f1");
    history(store, "alice", "beta", &cid(2), 432, "f2");
    history(store, "bob", "acme", &cid(3), 431, "f3");
    store
        .forget_all(&own("alice"), Some(&["acme"]))
        .expect("the forget answers");
    let factories = |login: &str| {
        store
            .kept(&own(login))
            .unwrap_or_else(|e| panic!("{who}: the kept rows read: {e}"))
            .into_iter()
            .map(|d| d.factory)
            .collect::<Vec<_>>()
    };
    assert_eq!(factories("alice"), ["beta"], "{who}: beta's line stands");
    assert_eq!(factories("bob"), ["acme"], "{who}: bob's line stands");
    store
        .forget_all(&own("alice"), None)
        .expect("the forget answers");
    assert!(factories("alice").is_empty(), "{who}: every line is gone");
    assert_eq!(factories("bob"), ["acme"], "{who}: bob's still stands");
}

#[test]
fn forget_all_of_one_factory_keeps_the_others() {
    ask_both(case_forget_all_of_one_factory_keeps_the_others);
}

/// A clearing of two factories takes both and leaves the third, and the
/// list of factories names what is there, a watch row alone included.
fn case_a_clearing_of_two_factories_leaves_the_third(store: &dyn StorePort, who: &str) {
    history(store, "alice", "acme", &cid(1), 431, "f1");
    history(store, "alice", "beta", &cid(2), 432, "f2");
    history(store, "alice", "gamma", &cid(3), 433, "f3");
    history(store, "bob", "acme", &cid(4), 431, "f4");
    let named = |login: &str| store.factories(&own(login)).expect("the factories read");
    assert_eq!(named("alice"), ["acme", "beta", "gamma"], "{who}");
    let two = store.clear(&own("alice"), Some(&["acme", "beta"]));
    assert_eq!(two.expect("it answers").done.chats, 2, "{who}");
    for f in ["acme", "beta"] {
        assert_eq!(of_factory(store, "alice", f, who), (0, 0, 0, 0, 0), "{who}");
    }
    assert_eq!(
        of_factory(store, "alice", "gamma", who),
        (1, 1, 1, 1, 1),
        "{who}: gamma is as it was"
    );
    assert_eq!(named("alice"), ["gamma"], "{who}");
    assert_eq!(named("bob"), ["acme"], "{who}: bob's stands");
    // A watch row that a clearing left behind is something to clear.
    store
        .watch(&own("alice"), "acme", 431, &cid(1))
        .expect("it is kept");
    assert_eq!(named("alice"), ["acme", "gamma"], "{who}");
    // No factory named is nothing to clear.
    let none = store.clear(&own("alice"), Some(&[])).expect("it answers");
    assert_eq!(none.done.chats, 0, "{who}");
    assert_eq!(named("alice"), ["acme", "gamma"], "{who}");
}

#[test]
fn a_clearing_of_two_factories_leaves_the_third() {
    ask_both(case_a_clearing_of_two_factories_leaves_the_third);
}

fn case_a_person_goes_by_their_login_in_small_letters(store: &dyn StorePort, who: &str) {
    let owner = store.owner("Alice").expect("they are known");
    assert_eq!(owner.login(), "alice", "{who}");
    assert_eq!(owner.key(), own("alice").key(), "{who}");
}

#[test]
fn a_person_goes_by_their_login_in_small_letters() {
    ask_both(case_a_person_goes_by_their_login_in_small_letters);
}
