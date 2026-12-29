//! Obeya's stores, as Obeya asks them: who has been here, which person
//! has a chat about which ticket, and what each chat holds. The SQLite
//! files are one outside system (the departure in docs/architecture.md
//! names it so), so the ports sit here beside the others, in Obeya's
//! words, and `obeya-store`'s `SqliteStore` is their adapter: nothing
//! but the adapters names SQLite.
//!
//! Every call that speaks of a person names them as the store's own
//! [`Owner`], as memory's port does, and no call reads across persons
//! (AGENTS rule 3). What a person keeps falls into five parts, each named
//! after what it keeps:
//! [`Chats`], [`Lines`], [`Records`], [`Ledger`] (the anchors, the tour,
//! the tickets opened lately, the person's own commands and the uses the
//! limits count) and [`Shared`] (who has been here, the watch rows and
//! the commands people shared). The whole store, as the shell and a turn
//! use it, is [`Store`].

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::marker::PhantomData;
use std::time::Instant;

use obeya_core::asks::{AsCame, DraftKind, PressKind};
use obeya_core::decide::presses::REFINE_GONE;
use obeya_core::decide::state::Stage;
use obeya_core::decide::tickets::{Ticket, TryIt};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::memory::Index;

/// A person as the store knows them: the key of what they keep, and the
/// login they go by. Whatever finds, keeps or sends what is a person's own
/// takes this and never a login, so the store alone decides which login
/// opens which file. Only a store makes one, in
/// [`Shared::owner`] and its reads. Two owners are the same person when
/// their key is the same, whatever login each goes by.
#[derive(Clone)]
pub struct Owner {
    key: String,
    login: String,
}

impl Owner {
    /// The owner of the file `key`, who goes by `login`: for a store's
    /// adapter, which has found the two together.
    pub fn new(key: impl Into<String>, login: impl Into<String>) -> Owner {
        Owner {
            key: key.into(),
            login: login.into(),
        }
    }

    /// The key of the person's file: a name in the store, never shown.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The login they go by, to show and to ask industry with.
    pub fn login(&self) -> &str {
        &self.login
    }
}

impl PartialEq for Owner {
    fn eq(&self, other: &Owner) -> bool {
        self.key == other.key
    }
}

impl Eq for Owner {}

impl std::hash::Hash for Owner {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

impl std::fmt::Debug for Owner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Owner").field(&self.login).finish()
    }
}

/// An account at a code host, as industry names it: the host of its web
/// pages, and the account's id there as text. The two belong together and
/// are compared as they are; the login is only a name and may change.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Account {
    host: String,
    id: String,
}

impl Account {
    /// The account `id` at `host`. None when either is not one: a host is
    /// lower-case ASCII with no port and no path, an id is printable ASCII
    /// of at most 64 characters, never empty and never `0`.
    pub fn read(host: &str, id: &str) -> Option<Account> {
        let is_host = !host.is_empty()
            && host.len() <= 253
            && host
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.".contains(&b));
        let is_id =
            id != "0" && (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_graphic());
        (is_host && is_id).then(|| Account {
            host: host.to_owned(),
            id: id.to_owned(),
        })
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}

/// What a store holds for a person who signs in, before anything is
/// decided or changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    /// The file that belongs to their account.
    pub own: Option<Owner>,
    /// Whether `own` holds nothing yet: no chat, no command of its own or
    /// shared, and no watch row. It says whether asking for `earlier` is
    /// worth it. [`Shared::take_over`] looks again before it changes
    /// anything. False when there is no `own`.
    pub is_own_empty: bool,
    /// The file that goes by their login and belongs to no account, or the
    /// one that is theirs without the store having it so yet.
    pub earlier: Option<Owner>,
    /// Whether `earlier` itself names their account. It is given to them
    /// without a question, on any day, and never to anybody else.
    pub is_theirs: bool,
    /// Whether a file of somebody who goes, or went, by this login belongs
    /// to an account.
    pub is_numbered: bool,
}

/// What stands against giving an account the earlier file of its login,
/// whatever the factories say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Against {
    /// The account was first met under another login. The first one is kept
    /// with the account and never changes, so a login that somebody took
    /// later brings them nothing of who had it before.
    pub is_met_elsewhere: bool,
    /// The days in which an earlier file still goes to an account are over.
    pub is_over: bool,
}

/// A person's chats: each chat's row, its version, its draft and pin,
/// and the turns under way in it.
pub trait Chats: Send + Sync {
    /// The person's chats in `factory`, newest first.
    fn chats(&self, owner: &Owner, factory: &str) -> Result<Vec<Chat>, Fail>;
    /// The chat `cid` of `factory`, when it is the person's.
    fn chat(&self, owner: &Owner, factory: &str, cid: &str) -> Result<Option<Chat>, Fail>;
    /// The person's chat about ticket or epic `n`.
    fn chat_about(&self, owner: &Owner, factory: &str, n: u64) -> Result<Option<Chat>, Fail>;
    /// The factories in which the person has anything that a clearing of
    /// their history takes, by name, a watch row that an earlier one left
    /// included.
    fn factories(&self, owner: &Owner) -> Result<Vec<String>, Fail>;
    /// Whether a chat id is taken in any of the person's factories.
    fn has_cid(&self, owner: &Owner, cid: &str) -> Result<bool, Fail>;
    /// A new chat of `kind` with the id `cid`, which no chat of the
    /// person's has yet, made at `at` (ms), with a helper whose name none
    /// of the person's chats in `factory` uses yet, while any is free.
    /// None when `cid` is no chat id or is taken.
    #[allow(clippy::too_many_arguments)] // the chat's own naming, as a chat is made.
    fn make_chat(
        &self,
        owner: &Owner,
        factory: &str,
        cid: &str,
        kind: ChatKind,
        ticket: Option<u64>,
        title: Option<String>,
        at: i64,
    ) -> Result<Option<Chat>, Fail>;
    /// Keeps a chat's row as it is.
    fn add_chat(&self, owner: &Owner, chat: &Chat) -> Result<(), Fail>;
    /// A turn starts in the chat: kept, so a restart that cuts it short
    /// can say so. Not a change the page draws, so no new version.
    fn turn_started(&self, owner: &Owner, cid: &str) -> Result<(), Fail>;
    /// A turn of the chat ended.
    fn turn_ended(&self, owner: &Owner, cid: &str) -> Result<(), Fail>;
    /// The chats with a turn under way, as the store says.
    fn turns_under_way(&self, owner: &Owner) -> Result<Vec<String>, Fail>;
    /// The chat's version up, when the caller saw `seen`.
    fn bump(&self, owner: &Owner, cid: &str, seen: u32) -> Result<Result<u32, Stale>, Fail>;
    /// One field of a chat set, and its version up.
    fn set_title(&self, owner: &Owner, cid: &str, title: &str) -> Result<u32, Fail>;
    fn set_unread(&self, owner: &Owner, cid: &str, unread: Option<&str>) -> Result<u32, Fail>;
    fn set_draft(&self, owner: &Owner, cid: &str, draft: Option<&Draft>) -> Result<u32, Fail>;
    fn set_kept(&self, owner: &Owner, cid: &str, kept: bool) -> Result<u32, Fail>;
    fn set_filed(&self, owner: &Owner, cid: &str, n: u64) -> Result<u32, Fail>;
    fn set_pinned(&self, owner: &Owner, cid: &str, at: Option<i64>) -> Result<u32, Fail>;
    /// Pinned chats of `factory`, in pin order.
    fn pins(&self, owner: &Owner, factory: &str) -> Result<Vec<String>, Fail>;
}

/// A person's lines: each line of a chat and the data it carries, as it
/// has always been stored, and the files attached to them.
pub trait Lines: Send + Sync {
    /// The lines of a chat, in order.
    fn lines(&self, owner: &Owner, cid: &str) -> Result<Vec<Line>, Fail>;
    /// The line `seq` of a chat.
    fn line(&self, owner: &Owner, cid: &str, seq: u64) -> Result<Option<Line>, Fail>;
    /// A new line at the end of a chat; the chat moves to the top and its
    /// version goes up. The line and the new version.
    fn append(
        &self,
        owner: &Owner,
        cid: &str,
        at: i64,
        who: Speaker,
        text: &str,
        data: LineData,
    ) -> Result<(Line, u32), Fail>;
    /// A line's data replaced, and the chat's version up.
    fn set_line_data(
        &self,
        owner: &Owner,
        cid: &str,
        seq: u64,
        data: &LineData,
    ) -> Result<u32, Fail>;
    /// Lines at the end of a chat, all or none, with the chat's draft (and
    /// its title, when given) set together: a turn's whole answer. The
    /// lines kept.
    fn append_all(
        &self,
        owner: &Owner,
        cid: &str,
        at: i64,
        lines: &[(Speaker, &str, LineData)],
        draft: Option<(&Draft, Option<&str>)>,
    ) -> Result<Vec<Line>, Fail>;
    /// Ends every turn under way with one line `(who, text, data)` each,
    /// marked unread. The chats it ended.
    fn cut_turns(
        &self,
        owner: &Owner,
        at: i64,
        line: (Speaker, &str, &LineData),
    ) -> Result<Vec<String>, Fail>;
    /// The choice `choice` in line `seq` chosen, when it may be: checked
    /// and marked together, so two presses never both take it. The line
    /// as marked and the chat's new version.
    fn claim_choice(
        &self,
        owner: &Owner,
        cid: &str,
        seen: u32,
        seq: u64,
        choice: &str,
    ) -> Result<Result<(Line, u32), Claim>, Fail>;
    /// Keeps an attachment: its bytes, its name and kind, its row. The
    /// folder they rest in is the store's own.
    #[allow(clippy::too_many_arguments)] // an attachment whole: its row and its bytes.
    fn add_file(
        &self,
        owner: &Owner,
        cid: &str,
        id: &str,
        name: &str,
        kind: &str,
        bytes: &[u8],
        at: i64,
    ) -> Result<(), Fail>;
    /// Files of one chat by id, as a line lists them.
    fn files(&self, owner: &Owner, cid: &str, ids: &[String]) -> Result<Vec<File>, Fail>;
    /// What the person's chats hold in files: how many, and the bytes
    /// they take, as the rows count them. Removing a chat frees its
    /// files. Bytes a failed write left with no row are not counted; a
    /// clearing takes them with the folder.
    ///
    /// The default keeps a store that does not answer its own rows
    /// closed: an unreadable total, never an empty holding (G4: an
    /// addition to a frozen port carries a default that fails closed).
    fn holding(&self, _owner: &Owner) -> Result<Holding, Fail> {
        Err(Fail::Unreadable)
    }
}

/// The debug records of a chat (D17): what a turn gave the helper, and
/// each press as sent.
pub trait Records: Send + Sync {
    /// Keeps one record of chat `cid` for its debug output (D17), at `at`
    /// ms, under its kind's word.
    fn record(&self, owner: &Owner, cid: &str, at: i64, data: &RecordData) -> Result<(), Fail>;
    /// The records of chat `cid`, oldest first.
    fn records(&self, owner: &Owner, cid: &str) -> Result<Vec<Record>, Fail>;
}

/// The rest of a person's own keeping: the anchors, the tour, the tickets
/// opened lately, the person's own commands and the uses the limits
/// count.
pub trait Ledger: Send + Sync {
    /// The person's anchors in `factory`.
    fn anchors(&self, owner: &Owner, factory: &str) -> Result<Anchors, Fail>;
    /// The person's anchors in `factory` set.
    fn set_anchors(&self, owner: &Owner, factory: &str, anchors: &Anchors) -> Result<(), Fail>;
    /// Whether the tour was offered to the person.
    fn toured(&self, owner: &Owner) -> Result<bool, Fail>;
    /// Marks the tour offered at `at`, or, with `None`, not yet offered.
    fn set_toured(&self, owner: &Owner, at: Option<i64>) -> Result<(), Fail>;
    /// Recently opened tickets, newest first, at most 50.
    fn recent(&self, owner: &Owner, factory: &str) -> Result<Vec<(u64, i64)>, Fail>;
    /// Notes that `owner` opened `issue` of `factory` at `at`.
    fn opened(&self, owner: &Owner, factory: &str, issue: u64, at: i64) -> Result<(), Fail>;
    /// The person's own commands in `factory`.
    fn commands(&self, owner: &Owner, factory: &str) -> Result<Vec<Command>, Fail>;
    /// Saves one of the person's own commands.
    fn save_command(
        &self,
        owner: &Owner,
        factory: &str,
        command: &Command,
        at: i64,
    ) -> Result<(), Fail>;
    /// Removes one of the person's own commands. False when there was
    /// none.
    fn remove_command(&self, owner: &Owner, factory: &str, name: &str) -> Result<bool, Fail>;
    /// Records a use and forgets old ones.
    fn used(&self, owner: &Owner, what: Use, amount: u64, at: i64) -> Result<(), Fail>;
    /// Forgets every use, so the limits count from now. Only the
    /// fixture's reset does this.
    fn forget_uses(&self, owner: &Owner) -> Result<(), Fail>;
    /// The sum of `what` since `since`. A count that cannot be read is a
    /// failure, never 0: the caller decides what it means.
    fn uses_since(&self, owner: &Owner, what: Use, since: i64) -> Result<u64, Fail>;
}

thread_local! {
    static FOR_ALL: Cell<usize> = const { Cell::new(0) };
}

/// Held together with a lock that everybody's sign-in takes: what this
/// thread does meanwhile waits for no single person's file. A store asks
/// [`ForAll::is_held`] where it would wait for one.
pub struct ForAll(PhantomData<*const ()>);

impl ForAll {
    pub fn held() -> ForAll {
        FOR_ALL.set(FOR_ALL.get() + 1);
        ForAll(PhantomData)
    }

    pub fn is_held() -> bool {
        FOR_ALL.get() > 0
    }
}

impl Drop for ForAll {
    fn drop(&mut self) {
        FOR_ALL.set(FOR_ALL.get() - 1);
    }
}

/// Something of a person's may still be in the copy from before the last
/// change of the stores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    /// Until when the copy is kept, in milliseconds. None once that is past
    /// and the copy is there all the same.
    pub until: Option<i64>,
}

/// The file every person shares: who has been here, which chat is about
/// which ticket, and the commands people shared.
pub trait Shared: Send + Sync {
    /// Whose things a person who goes by `login` meets, when industry names
    /// no account. Refused where a file of that login belongs to an account.
    fn owner(&self, login: &str) -> Result<Owner, Fail>;
    /// What is here for `login` and `account`, read at one moment. It makes
    /// and changes nothing. A store that keeps no accounts answers by the
    /// login when there is none, and refuses one it is given.
    fn known(&self, login: &str, account: Option<&Account>) -> Result<Known, Fail> {
        match account {
            None => Ok(Known {
                own: None,
                is_own_empty: false,
                earlier: Some(self.owner(login)?),
                is_theirs: false,
                is_numbered: false,
            }),
            Some(_) => Err(Fail::Unreadable),
        }
    }
    /// The file of `account`, made when there is none, with `login` as the
    /// name they go by from now on, on their shared commands too. The same
    /// account meets the same file under any login. It never answers a file
    /// that belongs to no account, whatever login that goes by.
    fn sign_in(&self, _login: &str, _account: &Account) -> Result<Owner, Fail> {
        Err(Fail::Unwritable)
    }
    /// Gives `earlier`, the file that goes by `login`, to `account`, once
    /// and for good: its chats, its watch rows and its shared commands are
    /// then theirs. The caller has made sure that it is theirs, and ends
    /// every session of both files.
    ///
    /// An account that has a file of its own gives it up for `earlier` when
    /// it is empty, as [`Known::is_own_empty`] has it, and what it used
    /// counts on in `earlier`. It is looked at while nothing can be written
    /// to it, and what waited to be written is refused, never lost.
    ///
    /// None, with nothing changed, when `earlier` belongs to an account by
    /// now, is neither the file that goes by `login` nor one that names the
    /// account itself, or the account's own file is not empty. After a
    /// failure too nothing has changed, but that `earlier` may name the
    /// account from then on ([`Known::is_theirs`]).
    fn take_over(
        &self,
        _earlier: &Owner,
        _login: &str,
        _account: &Account,
    ) -> Result<Option<Owner>, Fail> {
        Err(Fail::Unwritable)
    }
    /// [`Shared::known`], with the files that this sign-in may need opened,
    /// what a stop or a failure left undone for them done, and `earlier`
    /// opened too. It waits for these files until `until`, [`Fail::Busy`]
    /// past it; once that is over it takes what is free at once.
    fn ready(
        &self,
        login: &str,
        account: Option<&Account>,
        _earlier: Option<&Owner>,
        _until: Instant,
    ) -> Result<Known, Fail> {
        self.known(login, account)
    }
    /// [`Shared::known`] by the shared file alone. Whether the account's own
    /// file is empty is what `before` says of it: a hint, which the take-over
    /// looks at again.
    fn known_now(
        &self,
        login: &str,
        account: Option<&Account>,
        _before: &Known,
    ) -> Result<Known, Fail> {
        self.known(login, account)
    }
    /// What stands against giving `account` the file that goes by `login`,
    /// by the shared file alone. An account that is not here yet was met
    /// nowhere else. Once this has seen the days over they stay so, whatever
    /// the clock says later. A store that keeps no accounts refuses one.
    fn against(&self, _login: &str, account: Option<&Account>) -> Result<Against, Fail> {
        match account {
            None => Ok(Against::default()),
            Some(_) => Err(Fail::Unreadable),
        }
    }
    /// What this has to say to whoever keeps the store, a line each, since
    /// it was last asked. No line names anybody. Nothing by default.
    fn to_log(&self) -> Vec<String> {
        Vec::new()
    }
    /// When it began that files from before no longer open by themselves, in
    /// milliseconds, where that is to be said to `owner`: they have no chat
    /// in any factory, their file is not the one of the login their account
    /// was first met under, and the days are over or they go by another login
    /// now. It is told from their own row and their own file alone and never
    /// says whether there is such a file. None where nobody ever had one.
    ///
    /// None by default, for a store that keeps no accounts.
    fn no_longer_opens(&self, _owner: &Owner) -> Result<Option<i64>, Fail> {
        Ok(None)
    }
    /// [`Shared::sign_in`] by the shared file alone, after a
    /// [`Shared::ready`].
    fn sign_in_now(&self, _login: &str, _account: &Account) -> Result<Owner, Fail> {
        Err(Fail::Unwritable)
    }
    /// [`Shared::take_over`] with what is free at once, after a
    /// [`Shared::ready`]: [`Fail::Busy`], with nothing changed, when somebody
    /// is at the account's own file.
    fn take_over_now(
        &self,
        _earlier: &Owner,
        _login: &str,
        _account: &Account,
    ) -> Result<Option<Owner>, Fail> {
        Err(Fail::Unwritable)
    }
    /// The factories in which the person has a chat, a watch row or a
    /// command of their own, by name. It waits as [`Shared::ready`] does.
    fn about(&self, _owner: &Owner, _until: Instant) -> Result<Vec<String>, Fail> {
        Err(Fail::Unreadable)
    }
    /// The time in milliseconds until which the copy from before the last
    /// change of the stores is kept, when something may still be in it that
    /// was cleared, removed or is no longer shared. None when it holds no
    /// such thing, or there is no copy. A copy that cannot be read may hold
    /// it.
    fn left_in_copy(&self) -> Result<Option<i64>, Fail> {
        Err(Fail::Unreadable)
    }
    /// Takes out of that copy all that is gone, whoever's it was, and then
    /// answers for `owner`'s rows alone: whether something of theirs is kept
    /// there that they cleared, removed or no longer share, None when there
    /// is nothing. So a person who presses again reaches what an
    /// earlier press could not, and hears nothing of another's. A copy that
    /// cannot be read may hold it, for everybody.
    ///
    /// None by default, for a store that keeps no copy. A store that keeps a
    /// copy MUST answer this itself.
    fn left_in_copy_of(&self, _owner: &Owner) -> Result<Option<Kept>, Fail> {
        Ok(None)
    }
    /// Does what is to be done on a day, once that day has come, and waits
    /// for it. The program calls it again and again, whether or not anybody
    /// uses it. Nothing by default.
    fn days_pass(&self) {}
    /// The person of a file key, when they have been here.
    fn owner_of(&self, key: &str) -> Result<Option<Owner>, Fail>;
    /// Notes that chat `cid` of `owner` is about `issue`.
    fn watch(&self, owner: &Owner, factory: &str, issue: u64, cid: &str) -> Result<(), Fail>;
    /// The chats about `issue`: (file key, chat id).
    fn watchers(&self, factory: &str, issue: u64) -> Result<Vec<(String, String)>, Fail>;
    /// The tickets `owner` has a chat about in `factory`.
    fn watched(&self, owner: &Owner, factory: &str) -> Result<BTreeSet<u64>, Fail>;
    /// The commands shared in `factory`. They carry nothing of their
    /// authors' own chats (AGENTS rule 3).
    fn shared_commands(&self, factory: &str) -> Result<Vec<Command>, Fail>;
    /// The commands that others than `owner` shared in `factory`, told apart
    /// by whose they are and never by the login they show: one by somebody
    /// else of the same login is among them.
    fn others_commands(&self, _owner: &Owner, _factory: &str) -> Result<Vec<Command>, Fail> {
        Err(Fail::Unreadable)
    }
    /// Shares a command, or stops sharing it when `text` is None.
    fn share_command(
        &self,
        factory: &str,
        name: &str,
        by: &Owner,
        text: Option<&str>,
        at: i64,
    ) -> Result<(), Fail>;
    /// Removes one chat of `owner` and everything of it. False when it is
    /// not theirs. After a failure the chat is still listed, but some or
    /// all of its files' bytes may already be gone.
    fn remove_chat(&self, owner: &Owner, factory: &str, cid: &str) -> Result<Removal<bool>, Fail>;
    /// Clears `owner`'s history in every factory, or in the `factories`
    /// that are named alone, every row of the person's or none. After a
    /// failure the history is still listed, but some or all of its files'
    /// bytes may already be gone.
    fn clear(&self, owner: &Owner, factories: Option<&[&str]>) -> Result<Removal<Cleared>, Fail>;
    /// Who has been here.
    fn people(&self) -> Result<Vec<Owner>, Fail>;
}

/// The whole store, as the shell and a turn use it: the five parts, and
/// memory's index, which every store keeps too, through memory's port,
/// which is all memory's adapters see of it. `SqliteStore` is its
/// adapter; the tests' fakes play its failures.
pub trait Store: Chats + Lines + Records + Ledger + Shared + Index + Send + Sync {
    /// Whether the person's own store opens, answered before a call that
    /// must not be answered from a store that cannot be read: a store
    /// opened on first use opens it now (AGENTS rule 4). It is the gate
    /// the shell and a turn ask first, so no press, note or list is read
    /// after an unopenable store is passed by.
    fn own(&self, owner: &Owner) -> Result<(), Fail>;
}

/// Why the store gave no answer. A read that fails says so, and is never
/// taken for an empty answer; a write that fails says so, and is never
/// taken for one kept (AGENTS rule 4). The store's adapter names these
/// from what its files answer; the words that name a database's own
/// errors stay with the adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    /// Another writer held the file past the busy wait.
    Busy,
    /// The file is damaged, or is not a database.
    Corrupt,
    /// Any other failure of a read: it gave nothing that can be trusted.
    Unreadable,
    /// Any other failure of a write: nothing of it can be taken as kept.
    Unwritable,
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Fail::Busy => "the store failed: it is busy",
            Fail::Corrupt => "the store failed: it is damaged",
            Fail::Unreadable => "the store failed: it cannot be read",
            Fail::Unwritable => "the store failed: it cannot be written",
        })
    }
}

impl From<Fail> for String {
    fn from(f: Fail) -> String {
        f.to_string()
    }
}

/// One record of a chat's debug output (D17): when (ms), its kind, and
/// what it holds. Data that does not read as its kind's, or a kind this
/// Obeya does not know, is none, so what shows it can say it is unread.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub at: i64,
    pub kind: RecordKind,
    pub data: Option<RecordData>,
}

/// A debug record's kind (D17): what a turn gave the helper, or a press
/// as sent. A word this Obeya does not know is kept as it was stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordKind {
    Given,
    Sent,
    Other(String),
}

impl RecordKind {
    pub const GIVEN: &'static str = "given";
    pub const SENT: &'static str = "sent";

    /// The word a kind is kept under.
    pub fn word(&self) -> &str {
        match self {
            RecordKind::Given => RecordKind::GIVEN,
            RecordKind::Sent => RecordKind::SENT,
            RecordKind::Other(word) => word,
        }
    }

    /// The kind a stored word names; one this Obeya does not know is kept
    /// as it was.
    pub fn of(word: &str) -> RecordKind {
        if word == RecordKind::GIVEN {
            RecordKind::Given
        } else if word == RecordKind::SENT {
            RecordKind::Sent
        } else {
            RecordKind::Other(word.to_owned())
        }
    }
}

/// What a debug record holds, by its kind. It is stored as its fields.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum RecordData {
    Given(Given),
    Sent(Sent),
}

impl RecordData {
    pub fn kind(&self) -> RecordKind {
        match self {
            RecordData::Given(_) => RecordKind::Given,
            RecordData::Sent(_) => RecordKind::Sent,
        }
    }

    /// Stored data read as `kind`'s: none when it does not read so.
    pub fn of(kind: &RecordKind, stored: &str) -> Option<RecordData> {
        match kind {
            RecordKind::Given => serde_json::from_str(stored).ok().map(RecordData::Given),
            RecordKind::Sent => serde_json::from_str(stored).ok().map(RecordData::Sent),
            RecordKind::Other(_) => None,
        }
    }
}

/// What a turn gave the helper of ticket `n` (D17): the ticket's row as
/// the pages list it, and the brief's state. Both pass through as they
/// were given, verbatim, as the debug output shows them (R4's
/// pass-through list in docs/architecture.md).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Given {
    pub n: u64,
    #[serde(default)]
    row: Value,
    #[serde(default)]
    state: Value,
}

/// What a record says in place of a brief that could not be read.
const BRIEF_UNREAD: &str = "The ticket could not be read for this turn.";

impl Given {
    /// `row` none: the ticket is not listed. `brief` none, or text that is
    /// not JSON: the ticket could not be read for the turn, and the record
    /// says so.
    pub fn new(n: u64, row: Option<&Ticket>, brief: Option<&str>) -> Given {
        let state = brief
            .and_then(|b| serde_json::from_str::<Value>(b).ok())
            .unwrap_or_else(|| json!({"unread": BRIEF_UNREAD}));
        Given {
            n,
            row: json!(row),
            state,
        }
    }
}

/// A press sent on ticket `n` (D17): the press as the page sent it, and
/// what came of it, "accepted" or "refused (409)" with the refusal's
/// sentence. A refused press always keeps `refused`, verbatim: the
/// refusal's `error` as it came, a sentence or any other value, and null
/// where the refusal said no sentence, as it has always been stored. The
/// text is the store's own; the port hands no `Value` across the seam.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    pub n: u64,
    pub press: AsCame,
    pub answer: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "kept_present"
    )]
    pub refused: Option<Refused>,
}

/// What a refusal said, kept as the JSON text it has always been stored
/// as, the way [`crate::model::Args`] keeps a call's arguments: the text
/// as the JSON writer gives it, written again whole, and read as a
/// sentence once at the read. The
/// three states have names, so no caller guesses between them: `Sent`'s
/// `refused` is none when the field was not carried (an accepted press,
/// or none was ever written); [`Refused::carried_null`] is the refusal
/// that said no sentence, stored as `null` and never read as the text
/// "null"; and a refusal that said something keeps its JSON whole, a
/// sentence or any other value, as #271's fix asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    /// The JSON text as it is stored, as the JSON writer gives it.
    json: String,
    /// The text read once, as `Args` reads its fields: the sentence when
    /// the text is one; none for `null`, for any other value, and for
    /// text that does not read, so a broken refusal answers no sentence,
    /// never a guess.
    sentence: Option<String>,
}

impl Refused {
    /// The refusal said no sentence: kept as the text `null`, so it reads
    /// as no sentence and is never shown as the word "null".
    pub fn carried_null() -> Refused {
        Refused::of_kept("null".to_owned())
    }

    /// A refusal's sentence, kept as its JSON text.
    pub fn of_sentence(text: &str) -> Refused {
        // A text always writes; the writer's own form is the stored one.
        Refused::of_kept(serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned()))
    }

    /// What the refusal's `error` was, as its JSON text: a sentence, any
    /// other value, or `null`. Text that does not read as JSON is none,
    /// so nothing malformed is ever kept, the way `Args` reads only what
    /// reads.
    pub fn of_json(json: String) -> Option<Refused> {
        serde_json::from_str::<Value>(&json)
            .ok()
            .map(|_| Refused::of_kept(json))
    }

    /// `text` read once, as `Args::parse` reads its arguments: kept as
    /// the JSON writer gives it, its sentence read out when it is one.
    /// Text that does not read is no refusal at all, so nothing broken
    /// can be written.
    fn of_kept(json: String) -> Refused {
        let Ok(value) = serde_json::from_str::<Value>(&json) else {
            return Refused {
                json,
                sentence: None,
            };
        };
        let sentence = match &value {
            Value::String(s) => Some(s.clone()),
            _ => None,
        };
        Refused {
            json: value.to_string(),
            sentence,
        }
    }

    /// Whether this is the refusal that said no sentence. The kept null
    /// is one; a sentence, another value, or unreadable text is not.
    pub fn is_null(&self) -> bool {
        self.json == "null"
    }

    /// The sentence, when the kept text is one. `null` reads as no
    /// sentence, never as the text "null"; nor does any other value or
    /// text that does not read.
    pub fn sentence(&self) -> Option<&str> {
        self.sentence.as_deref()
    }

    /// The JSON text as it is stored, for a reader that shows it whole.
    pub fn json(&self) -> &str {
        &self.json
    }
}

impl Serialize for Refused {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // The text is JSON by construction; one that is not fails the
        // write, so a malformed refusal is never stored, never guessed.
        serde_json::from_str::<Value>(&self.json)
            .map_err(serde::ser::Error::custom)?
            .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Refused {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Refused, D::Error> {
        // What is stored, read as the JSON writer gives it; text that is
        // no JSON does not read, and the record reads as unreadable.
        Ok(Refused::of_kept(Value::deserialize(d)?.to_string()))
    }
}

/// A field that is there, read as itself even when it is `null`; one left
/// out is none. Generic over the field's type, as `answers`' `present` is.
fn kept_present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    T::deserialize(d).map(Some)
}

/// A use the limits count: a message sent, or the model's tokens. Stored
/// by its word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Message,
    Tokens,
}

impl Use {
    /// The word a use is stored under.
    pub fn word(self) -> &'static str {
        match self {
            Use::Message => "message",
            Use::Tokens => "tokens",
        }
    }
}

/// One chat's row.
#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    pub cid: String,
    pub factory: String,
    pub helper: String,
    pub title: Option<String>,
    pub kind: ChatKind,
    pub ticket: Option<u64>,
    /// The kept draft, or the text of one that does not parse: a damaged
    /// one is never dropped (rule 4). Use [`Chat::draft`] to read it.
    pub draft: Option<StoredDraft>,
    pub kept: bool,
    pub filed: Option<u64>,
    pub pinned_at: Option<i64>,
    pub unread: Option<String>,
    pub at: i64,
    pub version: u32,
}

impl Chat {
    /// The chat as the pages list it.
    pub fn summary(&self, busy: bool, waiting: bool) -> Summary {
        Summary {
            cid: self.cid.clone(),
            helper: self.helper.clone(),
            title: self.title.clone(),
            kind: self.kind,
            ticket: self.ticket,
            draft: self.draft_state(),
            filed: self.filed,
            joined: self.joined(),
            pinned: self.pinned_at.is_some(),
            unread: self.unread.clone(),
            busy,
            waiting,
            at: self.at,
            version: self.version,
        }
    }

    /// The draft for those who use one: an unreadable one reads as none,
    /// as no draft does. Only the chat's view says it is unreadable, by
    /// [`Summary`]'s draft word.
    pub fn draft(&self) -> Option<&Draft> {
        match &self.draft {
            Some(StoredDraft::Draft(d)) => Some(d),
            _ => None,
        }
    }

    /// Whether a kept draft does not read. Its text stays in the row, is
    /// never rendered, and the chat's view says it is unreadable.
    pub fn draft_unreadable(&self) -> bool {
        matches!(self.draft, Some(StoredDraft::Unreadable(_)))
    }

    /// `none`, `open`, `kept`, `filed` or `unreadable`.
    fn draft_state(&self) -> &'static str {
        match &self.draft {
            None => "none",
            Some(StoredDraft::Unreadable(_)) => "unreadable",
            Some(StoredDraft::Draft(d)) if d.filed.is_some() => "filed",
            Some(StoredDraft::Draft(_)) if self.kept => "kept",
            Some(StoredDraft::Draft(_)) => "open",
        }
    }

    /// The draft's sub-tickets were filed into an existing epic, with no
    /// parent of their own: `filed` is then the epic, and the chat is about
    /// it.
    fn joined(&self) -> bool {
        self.draft().is_some_and(Draft::joined)
    }
}

/// A chat's kept draft, as its row holds it: a draft, or the text of one
/// that does not parse. The text of an unreadable draft is kept as it was
/// stored, for the record: it is never rendered, guessed at, or sent to
/// the pages (rule 4). Its users read it as no draft; the chat's view
/// alone says it is unreadable, and a draft kept again replaces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoredDraft {
    /// The draft, as kept.
    Draft(Draft),
    /// Stored text that does not parse, kept whole.
    Unreadable(String),
}

/// What a chat is about: a new ticket to shape (the wizard's), or one
/// ticket or epic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatKind {
    Wizard,
    Ticket,
    Epic,
}

impl ChatKind {
    /// The word a kind is kept under.
    pub fn as_str(self) -> &'static str {
        match self {
            ChatKind::Wizard => "wizard",
            ChatKind::Ticket => "ticket",
            ChatKind::Epic => "epic",
        }
    }

    /// The kind a stored word names; a word it does not name is none.
    pub fn of(word: &str) -> Option<ChatKind> {
        Some(match word {
            "wizard" => ChatKind::Wizard,
            "ticket" => ChatKind::Ticket,
            "epic" => ChatKind::Epic,
            _ => return None,
        })
    }
}

/// A chat as the pages list it, and as the live stream says it changed:
/// its own fields, and whether helper work runs in it and whether a choice
/// in it waits for the person.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub cid: String,
    pub helper: String,
    pub title: Option<String>,
    pub kind: ChatKind,
    pub ticket: Option<u64>,
    pub draft: &'static str,
    pub filed: Option<u64>,
    pub joined: bool,
    pub pinned: bool,
    pub unread: Option<String>,
    pub busy: bool,
    pub waiting: bool,
    pub at: i64,
    pub version: u32,
}

/// One line of a chat. It serialises as the page reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub seq: u64,
    pub at: i64,
    pub who: Speaker,
    pub text: String,
    /// Files, choices, a press, a draft, a status change, a queued mark.
    pub data: LineData,
}

/// The line as the page reads it: its data's fields beside its own, as
/// stored. A choice's action and Obeya's own marks stay here, and a press
/// Obeya makes no more is not offered.
impl Serialize for Line {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut v = json!({"seq": self.seq, "at": self.at, "who": self.who, "text": self.text});
        if let Ok(Value::Object(fields)) = serde_json::to_value(self.data.offered().as_ref()) {
            for (k, field) in &fields {
                if k == "choices" {
                    let mut c = field.clone();
                    if let Some(items) = c["items"].as_array_mut() {
                        for item in items {
                            if let Some(o) = item.as_object_mut() {
                                o.remove("action");
                            }
                        }
                    }
                    v["choices"] = c;
                } else if k != "internal" {
                    v[k] = field.clone();
                }
            }
        }
        v.serialize(s)
    }
}

impl Line {
    /// The helper's choices in it, not yet chosen and not an offer.
    pub fn open_question(&self) -> bool {
        self.data
            .choices
            .as_ref()
            .is_some_and(|c| c.chosen.is_none() && !c.offer)
    }
}

/// Who said a line: the person, their helper, Obeya's note, or a status
/// change of a ticket. A word this Obeya does not know, as a later one may
/// store, is kept as it was: the line is read, written back and sent to the
/// page as it was stored, and the page draws it as its text (D31).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Speaker {
    Person,
    Helper,
    Note,
    Status,
    Other(String),
}

impl Speaker {
    /// The word a speaker is kept under.
    pub fn as_str(&self) -> &str {
        match self {
            Speaker::Person => "person",
            Speaker::Helper => "helper",
            Speaker::Note => "note",
            Speaker::Status => "status",
            Speaker::Other(word) => word,
        }
    }

    /// The speaker a stored word names, as the store and memory's index
    /// keep it. A word none of the known speakers answers to is kept as
    /// it was (D31).
    pub fn of(word: &str) -> Speaker {
        [
            Speaker::Person,
            Speaker::Helper,
            Speaker::Note,
            Speaker::Status,
        ]
        .into_iter()
        .find(|s| s.as_str() == word)
        .unwrap_or_else(|| Speaker::Other(word.to_owned()))
    }
}

impl Serialize for Speaker {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

/// What a line carries beside its text. Each field is kept only when it is
/// there, in this order, as the lines have always been stored. It
/// serialises as it is written: the typed fields, then what was kept
/// unread, where a field set wins over the same key kept as stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct LineData {
    /// The line a turn that could not answer leaves: no later turn is
    /// given it as an answer.
    #[serde(default, skip_serializing_if = "is_false")]
    pub failed: bool,
    /// The files the person attached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<File>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Choices>,
    /// The press the line offers on its own, beside its choices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<Press>,
    /// The point "Add to the ticket" would add, shown above its button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adds: Option<Adds>,
    /// The change "Change the ticket" would make, shown above its button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit: Option<Edit>,
    /// The plugins' labels of a shaped line (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaped: Option<Vec<String>>,
    /// The draft card the line shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<Draft>,
    /// A request kept while the ticket was frozen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued: Option<Queued>,
    /// The press a note records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressed: Option<Pressed>,
    /// The move a status line tells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    /// Obeya's own marks, never shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal: Option<Internal>,
    /// What the store read and this Obeya does not know, kept as it was.
    #[serde(flatten)]
    pub rest: Rest,
    /// Stored data that is no JSON object, kept as it was stored. Obeya
    /// writes only objects, so it comes only from damage: it is never read
    /// and never sent to the page, and [`LineData::unread`] says so.
    #[serde(skip)]
    pub damaged: Option<String>,
}

impl Serialize for LineData {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let typed = LineData {
            rest: Rest::default(),
            damaged: None,
            ..self.clone()
        };
        let mut out = match LineData::serialize(&typed, serde_json::value::Serializer) {
            Ok(Value::Object(out)) => out,
            _ => Map::new(),
        };
        for (k, v) in &self.rest.kept {
            if !out.contains_key(k) {
                out.insert(k.clone(), v.clone());
            }
        }
        out.serialize(s)
    }
}

impl<'de> Deserialize<'de> for LineData {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<LineData, D::Error> {
        LineData::deserialize(d)
    }
}

impl LineData {
    /// Stored data read: as its type, or, when it does not read so, kept
    /// whole as it was, with no field read from it. Data that is not a JSON
    /// object is kept whole too, as damaged, never taken for no data.
    pub fn of(stored: Option<&str>) -> LineData {
        let Some(stored) = stored else {
            return LineData::default();
        };
        let Ok(Value::Object(map)) = serde_json::from_str(stored) else {
            return LineData {
                damaged: Some(stored.to_owned()),
                ..LineData::default()
            };
        };
        serde_json::from_value(Value::Object(map.clone())).unwrap_or_else(|_| LineData {
            rest: Rest { kept: map },
            ..LineData::default()
        })
    }

    /// The stored data did not read, so its fields read as absent and a
    /// change to them is not one a later reader would see.
    pub fn unread(&self) -> bool {
        // Keys this Obeya does not know always read; what is kept whole
        // did not read once and does not now.
        self.damaged.is_some()
            || !self.rest.kept.is_empty()
                && serde_json::from_value::<LineData>(Value::Object(self.rest.kept.clone()))
                    .is_err()
    }

    /// The data with no press offered that Obeya makes no more (D53), as a
    /// line kept from before may hold one: its button is closed and says
    /// why, and a press the line offers on its own is left out.
    fn offered(&self) -> Cow<'_, LineData> {
        let press_gone = self.press.as_ref().is_some_and(|p| p.action.gone());
        let choice_gone = |c: &Choices| c.items.iter().any(|i| i.action.gone());
        if !press_gone && !self.choices.as_ref().is_some_and(choice_gone) {
            return Cow::Borrowed(self);
        }
        let mut data = self.clone();
        data.press = data.press.filter(|p| !p.action.gone());
        let items = data.choices.iter_mut().flat_map(|c| &mut c.items);
        for item in items.filter(|i| i.action.gone()) {
            item.enabled = false;
            item.why = Some(REFINE_GONE.to_owned());
        }
        Cow::Owned(data)
    }

    /// The data as it is written: damaged data as it was stored, while no
    /// field is set on it; a field set wins over it, as over a key kept.
    pub fn written(&self) -> String {
        let written = serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned());
        match &self.damaged {
            Some(d) if written == "{}" => d.clone(),
            _ => written,
        }
    }

    /// The data as stored: none when there is none.
    pub fn stored(&self) -> Option<String> {
        (*self != LineData::default()).then(|| self.written())
    }
}

/// Stored data this Obeya does not read: keys it does not know, or a line's
/// data that does not read as [`LineData`], kept as stored so that writing
/// the line again loses nothing and the page is shown it as before.
/// It passes through as it was stored (R4's pass-through list in
/// docs/architecture.md).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rest {
    kept: Map<String, Value>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A file attached to a line, as the line lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub size: u64,
}

/// What a person's own chats hold in files: how many, and their bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holding {
    pub files: u64,
    pub bytes: u64,
}

/// The helper's choices in a line: a question (`offer` false) or buttons
/// that may be left (`offer` true), and the one chosen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    pub offer: bool,
    pub items: Vec<Choice>,
    pub chosen: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub why: Option<String>,
    /// What a press on it does. Never shown to the page.
    pub action: Action,
}

impl Choice {
    /// The `i`th choice of a line (from 0), open to press.
    pub fn new(i: usize, label: &str, action: Action) -> Choice {
        Choice {
            id: format!("c{}", i + 1),
            label: label.to_owned(),
            enabled: true,
            why: None,
            action,
        }
    }
}

/// What a choice does when pressed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Action {
    /// Its label is the person's answer, and the helper answers it.
    Reply,
    /// The helper tries a failed turn again.
    Again,
    /// The helper answers the chat as it stands.
    Keep,
    /// The releases open with a plan.
    Plan,
    /// The change shown in the line is made to ticket `n`'s text.
    Change { n: u64 },
    /// A press on ticket `n`.
    Press { n: u64, act: Act },
    /// A point added to ticket `n`'s text.
    Text { n: u64, point: String },
    /// Ticket `n`, held by `pin`, moved to release `to`.
    Move { pin: Pin, to: String, n: u64 },
    /// A chat about ticket `n` opens.
    Open { n: u64 },
    /// The talk goes on in chat `cid`, with the person's line `seq`.
    Continue {
        cid: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seq: Option<u64>,
    },
    /// The person's line `seq` is sent to chat `cid`.
    Sendto { cid: String, seq: u64 },
    /// The person's command `name` is shared.
    Share { name: String },
}

/// A press as industry takes it: its kind, and a hold's reason, an
/// answer's choice or a reply's words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Action {
    /// Whether it is a press Obeya makes no more.
    pub fn gone(&self) -> bool {
        matches!(self, Action::Press { act, .. } if act.gone())
    }
}

impl Act {
    /// Whether it is a press Obeya makes no more.
    pub fn gone(&self) -> bool {
        PressKind::gone(&self.kind)
    }

    /// An act of a kind, with nothing else.
    pub fn of(kind: &str) -> Act {
        Act {
            kind: kind.to_owned(),
            reason: None,
            choice: None,
            text: None,
        }
    }
}

/// What a move in the releases holds: one ticket, or an epic as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pin {
    Issue(u64),
    Epic(u64),
}

/// The press a line offers: its act on ticket `n`, and its label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Press {
    pub action: Act,
    pub label: String,
    pub n: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adds {
    pub n: u64,
    pub point: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaped: Option<Vec<String>>,
}

/// A change to ticket `n`'s text: its title and text before and after, the
/// base it was made on, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    pub n: u64,
    pub title_was: String,
    pub title: String,
    pub was: String,
    pub body: String,
    pub base: String,
    pub state: EditState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaped: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditState {
    Open,
    /// A later change to the same ticket took its place.
    Replaced,
    /// The text changed since.
    Stale,
    Made,
}

impl EditState {
    /// The word an edit's state is kept under.
    pub fn as_str(self) -> &'static str {
        match self {
            EditState::Open => "open",
            EditState::Replaced => "replaced",
            EditState::Stale => "stale",
            EditState::Made => "made",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Queued {
    Waiting,
    Answered,
}

/// A press a person made on ticket `n`: its kind, an answer's choice, and
/// when (ms).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pressed {
    pub n: u64,
    pub kind: String,
    pub choice: Option<String>,
    pub at: i64,
}

/// Ticket `n` moved from one stage to another, by a person or the factory;
/// the factory's words for it, where to try it (A22), and whether only its
/// preview came up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub n: u64,
    pub from: Option<Stage>,
    pub to: Option<Stage>,
    pub by: String,
    pub from_name: String,
    pub to_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<String>,
    #[serde(default, rename = "try", skip_serializing_if = "Option::is_none")]
    pub try_it: Option<TryIt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_up: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Internal {
    /// The millwright's action told in the line, so it is told once.
    pub millwright: String,
}

/// A ticket the helper drafted, as its card shows it: one ticket, or an
/// epic of sub-tickets, each of which may be left out; and what was filed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    /// The draft's kind: its words are the core's [`DraftKind`], read from
    /// the stored text. A stored kind of another word makes the whole
    /// draft unreadable, never a guess.
    pub kind: DraftKind,
    pub title: String,
    pub body: String,
    /// The epic its sub-tickets join, when they join one.
    pub epic: Option<u64>,
    pub split: bool,
    pub subs: Vec<Sub>,
    pub filed: Option<Filed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaped: Option<Shaped>,
}

impl Draft {
    /// The draft's sub-tickets were filed into an existing epic, with no
    /// parent of their own: `filed` is then the epic.
    fn joined(&self) -> bool {
        self.filed
            .as_ref()
            .is_some_and(|f| Some(f.number) == self.epic && !f.subs.is_empty())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sub {
    pub title: String,
    pub body: String,
    pub on: bool,
}

/// What filing a draft made: the ticket, or the epic joined, and the
/// sub-tickets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filed {
    pub number: u64,
    pub subs: Vec<u64>,
}

/// The plugin skills that shaped a draft, and their labels (D14).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shaped {
    pub skills: Vec<String>,
    pub labels: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stale {
    /// Another change came first; the version now.
    Changed(u32),
    Gone,
}

/// Why a choice was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    /// The chat changed since the caller saw it, in a way that touches the
    /// choice; the version now.
    Stale(u32),
    /// The caller saw the chat as it is, and the choice is not open.
    Closed,
    /// No such chat.
    Gone,
}

/// A command, as the page lists it: written in this order, the page's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Command {
    pub name: String,
    pub text: String,
    pub by: Option<String>,
    pub cid: Option<String>,
    pub shared: bool,
    pub builtin: bool,
}

/// A removal that was committed: `done` is what it removed, and `after`
/// a step after the commit that failed (the watch rows, the checkpoint,
/// the vacuum). The removal stands either way, so a caller tells the
/// pages it is gone and says the step's failure apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Removal<T> {
    pub done: T,
    pub after: Option<Fail>,
}

/// What clearing a person's history removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleared {
    pub chats: u64,
    pub drafts: u64,
    pub pins: u64,
    pub recent: u64,
}

/// A person's anchors in a factory: which board rows they keep shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Anchors {
    pub tasks: bool,
    pub milestones: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A person is their key. The login they go by is told apart by nobody
    /// who keeps something under an owner.
    #[test]
    fn an_owner_is_its_key_and_not_its_login() {
        let one = Owner::new("key-1", "alice");
        assert_eq!(one, Owner::new("key-1", "alicia"));
        assert_ne!(one, Owner::new("key-2", "alice"));
        let kept = std::collections::HashSet::from([one]);
        assert!(kept.contains(&Owner::new("key-1", "alicia")));
        assert!(!kept.contains(&Owner::new("key-2", "alice")));
    }

    /// A store that keeps no accounts says so by failing: it opens no file
    /// for one, gives none away, and never says that nothing is left.
    #[test]
    fn a_store_without_accounts_refuses_them() {
        struct NoAccounts;
        impl Shared for NoAccounts {
            fn owner(&self, login: &str) -> Result<Owner, Fail> {
                Ok(Owner::new("key-1", login))
            }
            fn owner_of(&self, _key: &str) -> Result<Option<Owner>, Fail> {
                Err(Fail::Unreadable)
            }
            fn watch(
                &self,
                _owner: &Owner,
                _factory: &str,
                _issue: u64,
                _cid: &str,
            ) -> Result<(), Fail> {
                Err(Fail::Unwritable)
            }
            fn watchers(&self, _factory: &str, _issue: u64) -> Result<Vec<(String, String)>, Fail> {
                Err(Fail::Unreadable)
            }
            fn watched(&self, _owner: &Owner, _factory: &str) -> Result<BTreeSet<u64>, Fail> {
                Err(Fail::Unreadable)
            }
            fn shared_commands(&self, _factory: &str) -> Result<Vec<Command>, Fail> {
                Ok(Vec::new())
            }
            fn share_command(
                &self,
                _factory: &str,
                _name: &str,
                _by: &Owner,
                _text: Option<&str>,
                _at: i64,
            ) -> Result<(), Fail> {
                Err(Fail::Unwritable)
            }
            fn remove_chat(
                &self,
                _owner: &Owner,
                _factory: &str,
                _cid: &str,
            ) -> Result<Removal<bool>, Fail> {
                Err(Fail::Unwritable)
            }
            fn clear(
                &self,
                _owner: &Owner,
                _factories: Option<&[&str]>,
            ) -> Result<Removal<Cleared>, Fail> {
                Err(Fail::Unwritable)
            }
            fn people(&self) -> Result<Vec<Owner>, Fail> {
                Ok(Vec::new())
            }
        }
        let s = NoAccounts;
        let account = Account::read("code.example", "7001").unwrap();
        let earlier = Owner::new("key-1", "alice");
        assert_eq!(
            s.known("alice", None),
            Ok(Known {
                own: None,
                is_own_empty: false,
                earlier: Some(earlier.clone()),
                is_theirs: false,
                is_numbered: false,
            })
        );
        assert_eq!(s.known("alice", Some(&account)), Err(Fail::Unreadable));
        assert_eq!(s.sign_in("alice", &account), Err(Fail::Unwritable));
        assert_eq!(
            s.take_over(&earlier, "alice", &account),
            Err(Fail::Unwritable)
        );
        assert_eq!(s.left_in_copy(), Err(Fail::Unreadable));
        assert_eq!(s.others_commands(&earlier, "acme"), Err(Fail::Unreadable));
    }

    /// G4: the holding default is the closed one. A store that does not
    /// answer its own rows refuses the totals, and they never read as
    /// empty: the reading side fails closed, as the upload does.
    #[test]
    fn the_holding_default_refuses_and_never_reads_empty() {
        struct NoHolding;
        impl Lines for NoHolding {
            fn lines(&self, _owner: &Owner, _cid: &str) -> Result<Vec<Line>, Fail> {
                Err(Fail::Unreadable)
            }
            fn line(&self, _owner: &Owner, _cid: &str, _seq: u64) -> Result<Option<Line>, Fail> {
                Err(Fail::Unreadable)
            }
            fn append(
                &self,
                _owner: &Owner,
                _cid: &str,
                _at: i64,
                _who: Speaker,
                _text: &str,
                _data: LineData,
            ) -> Result<(Line, u32), Fail> {
                Err(Fail::Unreadable)
            }
            fn set_line_data(
                &self,
                _owner: &Owner,
                _cid: &str,
                _seq: u64,
                _data: &LineData,
            ) -> Result<u32, Fail> {
                Err(Fail::Unreadable)
            }
            fn append_all(
                &self,
                _owner: &Owner,
                _cid: &str,
                _at: i64,
                _lines: &[(Speaker, &str, LineData)],
                _draft: Option<(&Draft, Option<&str>)>,
            ) -> Result<Vec<Line>, Fail> {
                Err(Fail::Unreadable)
            }
            fn cut_turns(
                &self,
                _owner: &Owner,
                _at: i64,
                _line: (Speaker, &str, &LineData),
            ) -> Result<Vec<String>, Fail> {
                Err(Fail::Unreadable)
            }
            fn claim_choice(
                &self,
                _owner: &Owner,
                _cid: &str,
                _seen: u32,
                _seq: u64,
                _choice: &str,
            ) -> Result<Result<(Line, u32), Claim>, Fail> {
                Err(Fail::Unreadable)
            }
            fn add_file(
                &self,
                _owner: &Owner,
                _cid: &str,
                _id: &str,
                _name: &str,
                _kind: &str,
                _bytes: &[u8],
                _at: i64,
            ) -> Result<(), Fail> {
                Err(Fail::Unreadable)
            }
            fn files(
                &self,
                _owner: &Owner,
                _cid: &str,
                _ids: &[String],
            ) -> Result<Vec<File>, Fail> {
                Err(Fail::Unreadable)
            }
        }
        assert_eq!(
            NoHolding.holding(&Owner::new("a1", "alice")),
            Err(Fail::Unreadable)
        );
    }

    #[test]
    fn a_summary_writes_the_fields_in_the_order_the_page_has_read_them() {
        let c = Chat {
            cid: "k7m2q9x4a".to_owned(),
            factory: "acme".to_owned(),
            helper: "millwright".to_owned(),
            title: Some("Fix the login".to_owned()),
            kind: ChatKind::Ticket,
            ticket: Some(431),
            draft: None,
            kept: false,
            filed: None,
            pinned_at: Some(5),
            unread: Some("a reply".to_owned()),
            at: 1_700_000_000_000,
            version: 3,
        };
        assert_eq!(
            serde_json::to_string(&c.summary(true, false)).unwrap(),
            concat!(
                r#"{"cid":"k7m2q9x4a","helper":"millwright","title":"Fix the login","kind":"ticket","#,
                r#""ticket":431,"draft":"none","filed":null,"joined":false,"pinned":true,"#,
                r#""unread":"a reply","busy":true,"waiting":false,"at":1700000000000,"version":3}"#
            )
        );
    }

    /// Rule 4, the charter's O1: a kept draft that does not parse is kept
    /// and says it is unreadable. Its users read it as none; the kept and
    /// filed words do not leak from a draft that did not read.
    #[test]
    fn a_damaged_draft_says_unreadable_and_reads_as_none() {
        let mut c = Chat {
            cid: "k7m2q9x4a".to_owned(),
            factory: "acme".to_owned(),
            helper: "millwright".to_owned(),
            title: Some("Fix the login".to_owned()),
            kind: ChatKind::Ticket,
            ticket: Some(431),
            draft: Some(StoredDraft::Unreadable("{".to_owned())),
            kept: false,
            filed: None,
            pinned_at: None,
            unread: None,
            at: 1_700_000_000_000,
            version: 3,
        };
        assert_eq!(c.summary(false, false).draft, "unreadable");
        assert_eq!(c.draft(), None, "its users read it as none");
        assert!(c.draft_unreadable());
        c.kept = true;
        assert_eq!(
            c.summary(false, false).draft,
            "unreadable",
            "kept is a word of a draft that read"
        );
    }

    #[test]
    fn a_chat_kind_reads_as_it_is_written() {
        for k in [ChatKind::Wizard, ChatKind::Ticket, ChatKind::Epic] {
            assert_eq!(ChatKind::of(k.as_str()), Some(k));
            assert_eq!(json!(k), json!(k.as_str()));
        }
        assert_eq!(ChatKind::of("Wizard"), None);
    }

    #[test]
    fn a_draft_reads_and_writes_its_kind_word() {
        let d = Draft {
            kind: DraftKind::Problem,
            title: "T".to_owned(),
            body: "B".to_owned(),
            epic: None,
            split: false,
            subs: Vec::new(),
            filed: None,
            shaped: None,
        };
        assert_eq!(json!(d)["kind"], json!("problem"));
        assert_eq!(serde_json::from_value::<Draft>(json!(&d)).unwrap(), d);
        // A stored kind outside the two words is never guessed: the draft
        // reads as unreadable, and the store keeps the text whole.
        let bad = json!({
            "kind": "wish", "title": "T", "body": "B", "epic": null,
            "split": false, "subs": [], "filed": null
        });
        assert!(serde_json::from_value::<Draft>(bad).is_err());
    }

    #[test]
    fn a_draft_joined_an_epic_when_its_subs_were_filed_into_it() {
        let mut d: Draft = serde_json::from_value(json!({
            "kind": DraftKind::Idea.word(), "title": "T", "body": "B", "epic": 421,
            "split": true, "subs": [], "filed": { "number": 421, "subs": [425] }
        }))
        .unwrap();
        assert!(d.joined());
        d.filed = Some(Filed {
            number: 426,
            subs: vec![427],
        });
        assert!(!d.joined());
        d.filed = Some(Filed {
            number: 421,
            subs: vec![],
        });
        assert!(!d.joined());
    }

    #[test]
    fn a_speaker_reads_as_it_is_written() {
        for w in [
            Speaker::Person,
            Speaker::Helper,
            Speaker::Note,
            Speaker::Status,
        ] {
            assert_eq!(json!(w), json!(w.as_str()));
            assert_eq!(Speaker::of(w.as_str()), w);
        }
        // A word this Obeya does not know is kept as it was (D31).
        for word in ["Person", "card"] {
            let w = Speaker::of(word);
            assert_eq!(w, Speaker::Other(word.to_owned()));
            assert_eq!(json!(w), json!(word));
        }
    }

    /// The act as the page sent it: a retry press, its word from
    /// `PressKind` (the R1 check holds the words in `asks.rs` alone).
    fn press() -> AsCame {
        AsCame::of(json!({"kind": PressKind::Retry.word()}))
    }

    /// The press as the sent record writes it.
    fn press_json() -> String {
        format!(r#"{{"kind":"{}"}}"#, PressKind::Retry.word())
    }

    fn sent(answer: &str, refused: Option<Refused>) -> Sent {
        Sent {
            n: 431,
            press: press(),
            answer: answer.to_owned(),
            refused,
        }
    }

    /// The stored row for the unreadable test: the press from its type,
    /// and a refusal that is no JSON.
    fn broken_row() -> String {
        format!(
            r#"{{"n":431,"press":{},"answer":"refused (409)","refused":oops}}"#,
            press_json()
        )
    }

    /// A refusal crosses the seam as the JSON text it has always been
    /// stored as, the way `Args` keeps its arguments: the bytes do not
    /// move, the three states read apart, and the carried null answers
    /// no sentence rather than quoting "null".
    #[test]
    fn a_refusal_is_stored_as_its_json_text_and_read_as_a_sentence() {
        // Not carried: no field, read as none.
        let s = sent("accepted", None);
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            format!(
                r#"{{"n":431,"press":{},"answer":"accepted"}}"#,
                press_json()
            )
        );
        assert_eq!(
            serde_json::from_str::<Sent>(&serde_json::to_string(&s).unwrap()).unwrap(),
            s
        );
        // A sentence, kept as its JSON text and read back as one.
        let s = sent(
            "refused (409)",
            Some(Refused::of_sentence("No fitting press.")),
        );
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            format!(
                r#"{{"n":431,"press":{},"answer":"refused (409)","refused":"No fitting press."}}"#,
                press_json()
            )
        );
        let back = serde_json::from_str::<Sent>(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(
            back.refused.as_ref().unwrap().sentence(),
            Some("No fitting press.")
        );
        // The carried null: stored as `null`, read as no sentence, never
        // as the word "null", and written again as the null it came as.
        let s = sent("refused (502)", Some(Refused::carried_null()));
        let written = serde_json::to_string(&s).unwrap();
        assert_eq!(
            written,
            format!(
                r#"{{"n":431,"press":{},"answer":"refused (502)","refused":null}}"#,
                press_json()
            )
        );
        let back = serde_json::from_str::<Sent>(&written).unwrap();
        assert_eq!(back, s);
        let null = back.refused.as_ref().unwrap();
        assert!(null.is_null());
        assert_eq!(null.sentence(), None);
        // Any other value the error was, kept whole (#271).
        let r = Refused::of_json(r#"{"why":"busy","codes":[409,503]}"#.to_owned()).unwrap();
        assert_eq!(r.json(), r#"{"why":"busy","codes":[409,503]}"#);
        assert_eq!(r.sentence(), None);
        assert!(!r.is_null());
        assert_eq!(
            serde_json::to_string(&sent("refused (409)", Some(r.clone()))).unwrap(),
            format!(
                concat!(
                    r#"{{"n":431,"press":{},"answer":"refused (409)","#,
                    r#""refused":{{"why":"busy","codes":[409,503]}}}}"#,
                ),
                press_json()
            )
        );
        assert_eq!(Refused::of_json(r.clone().json().to_owned()).unwrap(), r);
    }

    /// What does not read as JSON is not kept, and a stored row whose
    /// refusal is no JSON reads as unreadable, never guessed, the way
    /// `Args` reads only what reads.
    #[test]
    fn a_refusal_that_does_not_read_is_none_or_unreadable() {
        assert_eq!(Refused::of_json("not json".to_owned()), None);
        assert_eq!(Refused::of_json(String::new()), None);
        assert_eq!(RecordData::of(&RecordKind::Sent, &broken_row()), None);
    }
}
