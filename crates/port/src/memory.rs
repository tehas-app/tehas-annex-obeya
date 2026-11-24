//! A person's memory, as Obeya asks it: what was said in their own chats,
//! found again by words and by meaning. Every call names the login, and no
//! call reads across logins. The adapters (a local index, and `vipune` for
//! meaning) are the program's.

pub trait Memory: Send + Sync {
    fn add(&self, login: &str, doc: &Doc) -> Result<(), Fail>;
    fn search_words(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail>;
    fn search_meaning(&self, login: &str, words: &str, limit: usize) -> Result<Vec<Hit>, Fail>;
    fn remove(&self, login: &str, factory: &str, cid: &str) -> Result<(), Fail>;
    fn clear(&self, login: &str) -> Result<(), Fail>;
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
