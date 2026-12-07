//! What a person may send, and how much is listed.

const MESSAGE_CHARS: usize = 4000;
pub const WINDOW_MS: i64 = 600_000;
pub const DAY_MS: i64 = 86_400_000;
pub const PINS_MAX: usize = 5;
pub const FILE_BYTES: usize = 10 << 20;
const FILES_PER_MESSAGE: usize = 5;
/// The most files one person may keep across their chats.
pub const FILES_KEPT: usize = 200;
/// The most bytes of files one person may keep across their chats.
pub const BYTES_KEPT: u64 = 200 << 20;
pub const CHATS_LISTED: usize = 200;
/// A file's name: one plain line of 1 to this many characters.
pub const FILE_NAME_CHARS: usize = 200;
/// The words of a search: past this many characters a search finds
/// nothing, and the page's address keeps no more of them.
pub const SEARCH_CHARS: usize = 200;
/// A hold's reason, posted on the ticket: one line, 1 to this many characters.
pub const HOLD_REASON_CHARS: usize = 300;
/// How fresh the factory's ticket list must be before a press on a ticket
/// acts, in milliseconds: those presses read whether the ticket is frozen
/// from a fresh read, never from an older list. The shell's ticket presses
/// all ask this one age (`web/chat/presses.rs`, and `App::frozen_now` in
/// `web.rs`).
pub const TICKETS_FRESH_MS: i64 = 30_000;
/// How fresh the list must be for the page's state, in milliseconds: the
/// state shows the factory's needs from the tickets, and a list this age
/// answers them well enough to show.
pub const TICKETS_FRESH_FOR_STATE_MS: i64 = 15_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Empty,
    TooLong,
    Rate,
    Tokens,
    Files,
    FilesKept,
    BytesKept,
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
            Refusal::FilesKept => format!(
                "You keep {} files already. Delete a chat to free room.",
                count_word(FILES_KEPT)
            ),
            Refusal::BytesKept => format!(
                "You keep {} MB of files already. Delete a chat to free room.",
                BYTES_KEPT >> 20
            ),
        }
    }
}

/// The refusal sentence when a pin goes past the cap. It names the count
/// `PINS_MAX` sets, never a second copy of it (R1); the words are byte for
/// byte what they were before OB-7B, when they were written apart from the
/// cap.
pub fn pins_full() -> String {
    let count = count_word(PINS_MAX);
    let (first, rest) = count.split_at(1);
    format!(
        "{}{} chats are pinned. Unpin one first.",
        first.to_uppercase(),
        rest
    )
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

/// Whether a person who keeps `files` files of `bytes` bytes may keep
/// one more file of `adding` bytes. The caps are the ones in this file:
/// they hold what the person holds, so removing a chat frees room.
pub fn may_keep(files: u64, bytes: u64, adding: u64) -> Result<(), Refusal> {
    if files >= u64::try_from(FILES_KEPT).unwrap_or(u64::MAX) {
        return Err(Refusal::FilesKept);
    }
    if bytes.saturating_add(adding) > BYTES_KEPT {
        return Err(Refusal::BytesKept);
    }
    Ok(())
}

/// How long a body may take to arrive, in milliseconds: every body but a
/// steady upload's, which has [`upload_end`]. It is also how long an
/// upload may go with no data, and how long any upload is given before
/// its rate counts.
pub const BODY_MS: u64 = 30_000;

/// The slowest upload that is still read whole, in bytes a second:
/// 512 kbit/s. A judgement, not a measurement: about the upload speed of
/// a slow home line or a weak mobile one. Nothing is known of how Obeya's
/// people connect.
pub const UPLOAD_RATE: u64 = 65_536;

/// Which rule ends an upload's read once its time is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadCut {
    /// No data came for [`BODY_MS`].
    Quiet,
    /// Slower overall than [`UPLOAD_RATE`]: each byte adds its own time
    /// at that rate to the first [`BODY_MS`], and nothing more.
    Slow,
    /// The most an upload may take: [`BODY_MS`] and the whole size limit
    /// at [`UPLOAD_RATE`].
    Cap,
}

/// When an upload's read ends, in milliseconds from its start, and by
/// which rule: its last data came `data_at` ms after the start (0 when
/// none has), it has sent `bytes` so far, and its body may be at most
/// `max` bytes. The first rule to end it wins, in the order of
/// [`UploadCut`] when two end it at once.
///
/// Whole numbers that saturate, so nothing wraps; a byte's time is
/// rounded down. None of the rules ends a read before [`BODY_MS`], so
/// every body that was read in time before is still read in time.
pub fn upload_end(data_at: u64, bytes: u64, max: u64) -> (u64, UploadCut) {
    let at_rate = |n: u64| n.saturating_mul(1000) / UPLOAD_RATE;
    let quiet = (data_at.saturating_add(BODY_MS), UploadCut::Quiet);
    let mut end = quiet;
    for rule in [
        (BODY_MS.saturating_add(at_rate(bytes)), UploadCut::Slow),
        (BODY_MS.saturating_add(at_rate(max)), UploadCut::Cap),
    ] {
        if rule.0 < end.0 {
            end = rule;
        }
    }
    end
}
