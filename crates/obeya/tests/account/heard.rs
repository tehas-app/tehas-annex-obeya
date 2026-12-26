//! The store, with every question that it is asked: which, and with what.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use obeya_port::memory::{self, Doc, Find, Index};
use obeya_port::store::*;
use obeya_store::SqliteStore;

pub struct Heard {
    of: SqliteStore,
    all: Mutex<Vec<String>>,
    /// What is done right before a question is answered, once.
    before: Mutex<Option<(&'static str, Act)>>,
}

type Act = Box<dyn FnOnce() + Send>;

impl Heard {
    pub fn beside(of: SqliteStore) -> Heard {
        let all = Mutex::default();
        let before = Mutex::default();
        Heard { of, all, before }
    }

    /// What was asked since this was last called, in order.
    pub fn taken(&self) -> Vec<String> {
        std::mem::take(&mut self.all.lock().unwrap())
    }

    /// Does `act` right before the next `question` is answered.
    pub fn before(&self, question: &'static str, act: impl FnOnce() + Send + 'static) {
        *self.before.lock().unwrap() = Some((question, Box::new(act)));
    }

    fn hears(&self, what: &str, with: &[&dyn std::fmt::Debug]) {
        let act = self.before.lock().unwrap().take_if(|(q, _)| *q == what);
        if let Some((_, act)) = act {
            act();
        }
        self.all.lock().unwrap().push(format!("{what} {with:?}"));
    }
}

macro_rules! heard {
    ($of:ident { $($name:ident($($a:ident: $t:ty),*) -> $out:ty;)* }) => {
        impl $of for Heard {
            $(fn $name(&self, $($a: $t),*) -> $out {
                self.hears(stringify!($name), &[$(&$a),*]);
                self.of.$name($($a),*)
            })*
        }
    };
}

impl Store for Heard {
    fn own(&self, owner: &Owner) -> Result<(), Fail> {
        self.hears("own", &[&owner]);
        self.of.own(owner)
    }
}

heard! {
    Chats {
        chats(owner: &Owner, factory: &str) -> Result<Vec<Chat>, Fail>;
        chat(owner: &Owner, factory: &str, cid: &str) -> Result<Option<Chat>, Fail>;
        chat_about(owner: &Owner, factory: &str, n: u64) -> Result<Option<Chat>, Fail>;
        factories(owner: &Owner) -> Result<Vec<String>, Fail>;
        has_cid(owner: &Owner, cid: &str) -> Result<bool, Fail>;
        make_chat(owner: &Owner, factory: &str, cid: &str, kind: ChatKind, ticket: Option<u64>, title: Option<String>, at: i64) -> Result<Option<Chat>, Fail>;
        add_chat(owner: &Owner, chat: &Chat) -> Result<(), Fail>;
        turn_started(owner: &Owner, cid: &str) -> Result<(), Fail>;
        turn_ended(owner: &Owner, cid: &str) -> Result<(), Fail>;
        turns_under_way(owner: &Owner) -> Result<Vec<String>, Fail>;
        bump(owner: &Owner, cid: &str, seen: u32) -> Result<Result<u32, Stale>, Fail>;
        set_title(owner: &Owner, cid: &str, title: &str) -> Result<u32, Fail>;
        set_unread(owner: &Owner, cid: &str, unread: Option<&str>) -> Result<u32, Fail>;
        set_draft(owner: &Owner, cid: &str, draft: Option<&Draft>) -> Result<u32, Fail>;
        set_kept(owner: &Owner, cid: &str, kept: bool) -> Result<u32, Fail>;
        set_filed(owner: &Owner, cid: &str, n: u64) -> Result<u32, Fail>;
        set_pinned(owner: &Owner, cid: &str, at: Option<i64>) -> Result<u32, Fail>;
        pins(owner: &Owner, factory: &str) -> Result<Vec<String>, Fail>;
    }
}

heard! {
    Lines {
        lines(owner: &Owner, cid: &str) -> Result<Vec<Line>, Fail>;
        line(owner: &Owner, cid: &str, seq: u64) -> Result<Option<Line>, Fail>;
        append(owner: &Owner, cid: &str, at: i64, who: Speaker, text: &str, data: LineData) -> Result<(Line, u32), Fail>;
        set_line_data(owner: &Owner, cid: &str, seq: u64, data: &LineData) -> Result<u32, Fail>;
        append_all(owner: &Owner, cid: &str, at: i64, lines: &[(Speaker, &str, LineData)], draft: Option<(&Draft, Option<&str>)>) -> Result<Vec<Line>, Fail>;
        cut_turns(owner: &Owner, at: i64, line: (Speaker, &str, &LineData)) -> Result<Vec<String>, Fail>;
        claim_choice(owner: &Owner, cid: &str, seen: u32, seq: u64, choice: &str) -> Result<Result<(Line, u32), Claim>, Fail>;
        add_file(owner: &Owner, cid: &str, id: &str, name: &str, kind: &str, bytes: &[u8], at: i64) -> Result<(), Fail>;
        files(owner: &Owner, cid: &str, ids: &[String]) -> Result<Vec<File>, Fail>;
        holding(owner: &Owner) -> Result<Holding, Fail>;
    }
}

heard! {
    Records {
        record(owner: &Owner, cid: &str, at: i64, data: &RecordData) -> Result<(), Fail>;
        records(owner: &Owner, cid: &str) -> Result<Vec<Record>, Fail>;
    }
}

heard! {
    Ledger {
        anchors(owner: &Owner, factory: &str) -> Result<Anchors, Fail>;
        set_anchors(owner: &Owner, factory: &str, anchors: &Anchors) -> Result<(), Fail>;
        toured(owner: &Owner) -> Result<bool, Fail>;
        set_toured(owner: &Owner, at: Option<i64>) -> Result<(), Fail>;
        recent(owner: &Owner, factory: &str) -> Result<Vec<(u64, i64)>, Fail>;
        opened(owner: &Owner, factory: &str, issue: u64, at: i64) -> Result<(), Fail>;
        commands(owner: &Owner, factory: &str) -> Result<Vec<Command>, Fail>;
        save_command(owner: &Owner, factory: &str, command: &Command, at: i64) -> Result<(), Fail>;
        remove_command(owner: &Owner, factory: &str, name: &str) -> Result<bool, Fail>;
        used(owner: &Owner, what: Use, amount: u64, at: i64) -> Result<(), Fail>;
        forget_uses(owner: &Owner) -> Result<(), Fail>;
        uses_since(owner: &Owner, what: Use, since: i64) -> Result<u64, Fail>;
    }
}

heard! {
    Shared {
        owner(login: &str) -> Result<Owner, Fail>;
        known(login: &str, account: Option<&Account>) -> Result<Known, Fail>;
        sign_in(login: &str, account: &Account) -> Result<Owner, Fail>;
        take_over(earlier: &Owner, login: &str, account: &Account) -> Result<Option<Owner>, Fail>;
        ready(login: &str, account: Option<&Account>, earlier: Option<&Owner>, until: Instant) -> Result<Known, Fail>;
        known_now(login: &str, account: Option<&Account>, before: &Known) -> Result<Known, Fail>;
        against(login: &str, account: Option<&Account>) -> Result<Against, Fail>;
        to_log() -> Vec<String>;
        no_longer_opens(owner: &Owner) -> Result<Option<i64>, Fail>;
        sign_in_now(login: &str, account: &Account) -> Result<Owner, Fail>;
        take_over_now(earlier: &Owner, login: &str, account: &Account) -> Result<Option<Owner>, Fail>;
        about(owner: &Owner, until: Instant) -> Result<Vec<String>, Fail>;
        left_in_copy() -> Result<Option<i64>, Fail>;
        left_in_copy_of(owner: &Owner) -> Result<Option<Kept>, Fail>;
        days_pass() -> ();
        owner_of(key: &str) -> Result<Option<Owner>, Fail>;
        watch(owner: &Owner, factory: &str, issue: u64, cid: &str) -> Result<(), Fail>;
        watchers(factory: &str, issue: u64) -> Result<Vec<(String, String)>, Fail>;
        watched(owner: &Owner, factory: &str) -> Result<BTreeSet<u64>, Fail>;
        shared_commands(factory: &str) -> Result<Vec<Command>, Fail>;
        others_commands(owner: &Owner, factory: &str) -> Result<Vec<Command>, Fail>;
        share_command(factory: &str, name: &str, by: &Owner, text: Option<&str>, at: i64) -> Result<(), Fail>;
        remove_chat(owner: &Owner, factory: &str, cid: &str) -> Result<Removal<bool>, Fail>;
        clear(owner: &Owner, factories: Option<&[&str]>) -> Result<Removal<Cleared>, Fail>;
        people() -> Result<Vec<Owner>, Fail>;
    }
}

heard! {
    Index {
        keep(owner: &Owner, doc: &Doc) -> Result<(), memory::Fail>;
        find(owner: &Owner, find: &Find, limit: usize) -> Result<Vec<Doc>, memory::Fail>;
        kept(owner: &Owner) -> Result<Vec<Doc>, memory::Fail>;
        forget(owner: &Owner, factory: &str, cid: &str) -> Result<(), memory::Fail>;
        forget_all(owner: &Owner, factories: Option<&[&str]>) -> Result<(), memory::Fail>;
        home(owner: &Owner) -> Result<PathBuf, memory::Fail>;
    }
}
