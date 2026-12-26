//! A person's memory, as Obeya asks it: what was said in their own chats,
//! found again by words and by meaning. Every call names the person as the
//! store's own [`Owner`], and no call reads across persons. The adapters (a
//! local index, and `vipune` for meaning) are obeya-adapters'.
//!
//! Memory's adapters keep their index through [`Index`], the narrow store
//! port: the lines a person's memory holds and the folder of their own,
//! in memory's terms. The store answers it; the adapters name no store.

use std::path::PathBuf;

use crate::store::Owner;

pub trait Memory: Send + Sync {
    fn add(&self, owner: &Owner, doc: &Doc) -> Result<(), Fail>;
    fn search_words(&self, owner: &Owner, words: &str, limit: usize) -> Result<Vec<Hit>, Fail>;
    fn search_meaning(&self, owner: &Owner, words: &str, limit: usize) -> Result<Vec<Hit>, Fail>;
    fn remove(&self, owner: &Owner, factory: &str, cid: &str) -> Result<(), Fail>;
    /// Every line of the person's forgotten, or only the lines of the
    /// `factories` that are named.
    fn clear(&self, owner: &Owner, factories: Option<&[&str]>) -> Result<(), Fail>;
}

/// The index memory's adapters keep a person's lines in, for words: the
/// person's own, never read across persons (AGENTS rule 3). A
/// store answers it, and fails as [`Fail::Down`] when the person's index
/// cannot be reached or read; it does not retry (R6).
pub trait Index: Send + Sync {
    /// Keeps `doc`, only while its chat is there: a line kept just after
    /// its chat was removed is not kept.
    fn keep(&self, owner: &Owner, doc: &Doc) -> Result<(), Fail>;
    /// The lines `find` matches, best first, at most `limit`.
    fn find(&self, owner: &Owner, find: &Find, limit: usize) -> Result<Vec<Doc>, Fail>;
    /// Every line kept.
    fn kept(&self, owner: &Owner) -> Result<Vec<Doc>, Fail>;
    /// The lines of chat `cid` of `factory` forgotten.
    fn forget(&self, owner: &Owner, factory: &str, cid: &str) -> Result<(), Fail>;
    /// Every line forgotten, or every line of the `factories` that are
    /// named, all or none.
    fn forget_all(&self, owner: &Owner, factories: Option<&[&str]>) -> Result<(), Fail>;
    /// The person's own folder, where an adapter may keep files of its
    /// own (vipune's store).
    fn home(&self, owner: &Owner) -> Result<PathBuf, Fail>;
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
