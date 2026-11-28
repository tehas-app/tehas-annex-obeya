use serde::Deserialize;

use super::*;

/// `GET ticket/<n>/session[?offset=<o>]`, as `decide::console::session_piece` takes
/// it. Its checks (a run of 1 to 100 bytes, `next >= offset`, at most
/// 64 KiB of text, control characters out) stay in the core.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Console {
    /// `{"run": null}`: nothing has a console.
    NoRun(NoRun),
    Piece(Piece),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct NoRun {
    pub run: (),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Piece {
    pub run: String,
    pub live: bool,
    pub offset: u64,
    pub next: u64,
    pub text: String,
    /// Always there; null is none, and `session_piece` then says `next`.
    /// One that is there and is not a whole number is `Fail::Unreadable`
    /// with the piece (A6, OB-46): a console's line count is not guessed.
    #[serde(deserialize_with = "present")]
    pub size: Option<u64>,
}
