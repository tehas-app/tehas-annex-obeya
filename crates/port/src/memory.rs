//! Obeya's memory, as Obeya asks it: what was said, found again by words
//! and by meaning. The port has two kinds, and each implementation says
//! which it is ([`Kind`]), so one port tells one privacy story:
//!
//! - A person's memory ([`Kind::Personal`]) holds what was said in their
//!   own chats. Every call names the login, and no call reads across
//!   logins (AGENTS rule 3). This is the sentence that pins the personal
//!   kind.
//! - The shared memory ([`Kind::Shared`]) holds shared, non-personal
//!   items alone (tickets, releases), in a store of its own that is no
//!   person's. No person's chats or private memory are ever in its reach:
//!   it is not handed a person's index, and it reads no person's folder,
//!   so no call to it can return a person's lines, whatever login it
//!   names. It holds the items of every factory any reader opened: the
//!   program reads it only for a reader of one factory, and keeps that
//!   factory's items alone.
//!
//! The adapters (a local index, and `vipune` for meaning) are
//! obeya-adapters'.
//!
//! Memory's adapters keep a person's index through [`Index`], the narrow
//! store port: the lines a person's memory holds and the folder of their
//! own, in memory's terms. The store answers it; the adapters name no
//! store.

use std::path::PathBuf;

/// Which memory an implementation is: what its calls may reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A person's own: each call reads the lines of the login it names,
    /// never another's.
    Personal,
    /// The shared memory: shared, non-personal items only, and never a
    /// person's lines.
    Shared,
}

pub trait Memory: Send + Sync {
    /// Which memory this is. The composition root holds each memory to
    /// the kind it is used as.
    fn kind(&self) -> Kind;
    fn add(&self, login: &str, doc: &Doc) -> Result<(), Fail>;
    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail>;
    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail>;
    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), Fail>;
    fn clear(&self, login: &str) -> Result<(), Fail>;
}

/// The index memory's adapters keep a person's lines in, for words: the
/// person's own, by login, never read across logins (AGENTS rule 3). A
/// store answers it, and fails as [`Fail::Down`] when the person's index
/// cannot be reached or read; it does not retry (R6).
pub trait Index: Send + Sync {
    /// Keeps `doc`, only while its chat is there: a line kept just after
    /// its chat was removed is not kept. Says whether it was kept, so an
    /// adapter keeps nothing of a line the index did not (#272).
    fn keep(&self, login: &str, doc: &Doc) -> Result<bool, Fail>;
    /// The lines `find` matches, best first, at most `limit`.
    fn find(&self, login: &str, find: &Find, limit: usize) -> Result<Vec<Doc>, Fail>;
    /// Every line kept.
    fn kept(&self, login: &str) -> Result<Vec<Doc>, Fail>;
    /// The lines of chat `cid` of `factory` forgotten.
    fn forget(&self, login: &str, factory: &str, cid: &str) -> Result<(), Fail>;
    /// Every line forgotten.
    fn forget_all(&self, login: &str) -> Result<(), Fail>;
    /// The person's own folder, where an adapter may keep files of its
    /// own (vipune's store).
    fn home(&self, login: &str) -> Result<PathBuf, Fail>;
}

/// What [`Index::find`] looks for: words, never a query language, so
/// nothing a person types is read as one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Find {
    /// Lines with every word, each as the start of a word of the line.
    Prefixes(Vec<String>),
    /// Lines with any of the words, each whole.
    AnyWord(Vec<String>),
}

/// Why a call to memory came to nothing, as on the industry port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    /// The index or `vipune` could not be reached, or did not answer in
    /// time.
    Down,
    /// `vipune` answered, and said no: it ended without success.
    Refused,
    /// `vipune` answered in a shape memory cannot read: never read as no
    /// hits.
    Unreadable,
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Fail::Down => "down",
            Fail::Refused => "refused",
            Fail::Unreadable => "unreadable",
        })
    }
}

impl std::error::Error for Fail {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub factory: String,
    pub cid: String,
    pub seq: u64,
    pub at: i64,
    pub who: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub factory: String,
    pub cid: String,
    pub seq: u64,
    pub at: i64,
    pub who: String,
    pub snippet: String,
    pub related: bool,
}
