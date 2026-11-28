//! What a person may send, and how much is listed.

const MESSAGE_CHARS: usize = 4000;
pub const WINDOW_MS: i64 = 600_000;
pub const DAY_MS: i64 = 86_400_000;
pub const PINS_MAX: usize = 5;
pub const FILE_BYTES: usize = 10 << 20;
const FILES_PER_MESSAGE: usize = 5;
pub const CHATS_LISTED: usize = 200;
/// A file's name: one plain line of 1 to this many characters.
pub const FILE_NAME_CHARS: usize = 200;
/// The words of a search: past this many characters a search finds
/// nothing, and the page's address keeps no more of them.
pub const SEARCH_CHARS: usize = 200;
/// A hold's reason, posted on the ticket: one line, 1 to this many characters.
pub const HOLD_REASON_CHARS: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Empty,
    TooLong,
    Rate,
    Tokens,
    Files,
}

impl Refusal {
    /// The person's sentence. A refusal that quotes a count builds it
    /// from the constant that sets the limit, never a second copy of it
    /// (R1); the words are byte for byte what they were before OB-77g.
    pub fn text(self) -> String {
        match self {
            Refusal::Empty => "Write something first.".to_owned(),
            Refusal::TooLong => {
                format!("That message is too long. Keep it under {MESSAGE_CHARS} characters.")
            }
            Refusal::Rate => {
                "That is a lot of messages in a short time. Wait a while, then send it.".to_owned()
            }
            Refusal::Tokens => {
                "The helper has done all it can for you today. It is back tomorrow.".to_owned()
            }
            Refusal::Files => {
                format!(
                    "At most {} files go with one message.",
                    count_word(FILES_PER_MESSAGE)
                )
            }
        }
    }
}

/// The word for a count, as a refusal sentence names it: only the words
/// live here, the count itself comes from its constant.
fn count_word(n: usize) -> String {
    const WORDS: [&str; 11] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    WORDS
        .get(n)
        .copied()
        .map_or_else(|| n.to_string(), str::to_owned)
}

/// Whether a message of `chars` characters with `files` files may be sent
/// by a person who sent `recent` messages in the last ten minutes.
pub fn may_send(limit: u32, recent: u64, chars: usize, files: usize) -> Result<(), Refusal> {
    if chars == 0 && files == 0 {
        return Err(Refusal::Empty);
    }
    if chars > MESSAGE_CHARS {
        return Err(Refusal::TooLong);
    }
    if files > FILES_PER_MESSAGE {
        return Err(Refusal::Files);
    }
    if recent >= u64::from(limit) {
        return Err(Refusal::Rate);
    }
    Ok(())
}

/// Whether a model call may start for a person who used `used` tokens
/// today.
pub fn may_call(limit: u64, used: u64) -> Result<(), Refusal> {
    if used >= limit {
        Err(Refusal::Tokens)
    } else {
        Ok(())
    }
}
