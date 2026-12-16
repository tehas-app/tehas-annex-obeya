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
/// The most bytes of an answer industry's relay passes on to the room,
/// and the host element takes: 1 MiB of JSON. An answer past it reaches
/// the room as a failed call, never as the answer.
pub const RELAY_ANSWER_BYTES: usize = 1 << 20;
/// The most bytes of JSON Obeya answers the room's calls with: under
/// [`RELAY_ANSWER_BYTES`], with room left for what the relay wraps it in.
pub const ANSWER_BYTES: usize = RELAY_ANSWER_BYTES - (64 << 10);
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

#[cfg(kani)]
mod proofs {
    use super::*;

    /// An Ok answer sits inside every limit at once, and a limit that is
    /// broken always answers with a refusal.
    #[kani::proof]
    fn may_send_ok_only_within_every_limit() {
        let limit: u32 = kani::any();
        let recent: u64 = kani::any();
        let chars: usize = kani::any();
        let files: usize = kani::any();
        if may_send(limit, recent, chars, files).is_ok() {
            assert!(chars > 0 || files > 0);
            assert!(chars <= MESSAGE_CHARS);
            assert!(files <= FILES_PER_MESSAGE);
            assert!(recent < u64::from(limit));
        }
        if chars > MESSAGE_CHARS {
            assert!(may_send(limit, recent, chars, files).is_err());
        }
        if files > FILES_PER_MESSAGE {
            assert!(may_send(limit, recent, chars, files).is_err());
        }
        if recent >= u64::from(limit) && (chars > 0 || files > 0) {
            assert!(may_send(limit, recent, chars, files).is_err());
        }
    }

    /// The rules answer in one fixed order: empty first, then length,
    /// then files, then the rate. A limit of zero never lets a message
    /// through.
    #[kani::proof]
    fn may_send_refusal_order() {
        let limit: u32 = kani::any();
        let recent: u64 = kani::any();
        let chars: usize = kani::any();
        let files: usize = kani::any();
        let expected = if chars == 0 && files == 0 {
            Err(Refusal::Empty)
        } else if chars > MESSAGE_CHARS {
            Err(Refusal::TooLong)
        } else if files > FILES_PER_MESSAGE {
            Err(Refusal::Files)
        } else if recent >= u64::from(limit) {
            Err(Refusal::Rate)
        } else {
            Ok(())
        };
        assert_eq!(may_send(limit, recent, chars, files), expected);
        if limit == 0 {
            assert!(may_send(0, recent, chars, files).is_err());
        }
    }

    /// A message that was sent at a recent count is still sent at any
    /// smaller one: the rate rule only ever refuses more.
    #[kani::proof]
    fn may_send_fewer_recent_never_refused() {
        let limit: u32 = kani::any();
        let recent: u64 = kani::any();
        let fewer: u64 = kani::any();
        let chars: usize = kani::any();
        let files: usize = kani::any();
        kani::assume(fewer <= recent);
        if may_send(limit, recent, chars, files).is_ok() {
            assert!(may_send(limit, fewer, chars, files).is_ok());
        }
    }

    /// A call may start exactly while the day's use stays under the
    /// limit, and the refusal for reaching it names the helper's tokens.
    #[kani::proof]
    fn may_call_only_under_limit() {
        let limit: u64 = kani::any();
        let used: u64 = kani::any();
        assert_eq!(may_call(limit, used).is_ok(), used < limit);
        if used >= limit {
            assert_eq!(may_call(limit, used), Err(Refusal::Tokens));
        }
    }

    /// An Ok answer keeps the person under both caps. Saturation lets no
    /// huge addition through: the two parts and their checked sum all
    /// stay within the bytes cap.
    #[kani::proof]
    fn may_keep_ok_only_within_caps() {
        let files: u64 = kani::any();
        let bytes: u64 = kani::any();
        let adding: u64 = kani::any();
        if may_keep(files, bytes, adding).is_ok() {
            assert!(files < u64::try_from(FILES_KEPT).unwrap_or(u64::MAX));
            assert!(bytes <= BYTES_KEPT);
            assert!(adding <= BYTES_KEPT);
            let sum = bytes.checked_add(adding);
            assert!(sum.is_some_and(|sum| sum <= BYTES_KEPT));
        }
    }

    /// A file that could be kept is still kept when any part of the
    /// person's hold is lowered: the caps only ever refuse more.
    #[kani::proof]
    fn may_keep_less_never_refused() {
        let files: u64 = kani::any();
        let bytes: u64 = kani::any();
        let adding: u64 = kani::any();
        let fewer_files: u64 = kani::any();
        let fewer_bytes: u64 = kani::any();
        let fewer_adding: u64 = kani::any();
        kani::assume(fewer_files <= files);
        kani::assume(fewer_bytes <= bytes);
        kani::assume(fewer_adding <= adding);
        if may_keep(files, bytes, adding).is_ok() {
            assert!(may_keep(fewer_files, fewer_bytes, fewer_adding).is_ok());
        }
    }

    /// An upload's read never ends before the quiet window, and never
    /// later than the whole size limit taken at the rate: the end sits
    /// between the two bounds the rules are built from.
    #[kani::proof]
    #[kani::unwind(3)]
    fn upload_end_within_body_ms_and_cap() {
        let data_at: u64 = kani::any();
        let bytes: u64 = kani::any();
        let max: u64 = kani::any();
        let (end, _cut) = upload_end(data_at, bytes, max);
        assert!(end >= BODY_MS);
        let at_rate = |n: u64| n.saturating_mul(1000) / UPLOAD_RATE;
        assert!(end <= BODY_MS.saturating_add(at_rate(max)));
    }

    /// The end is the earliest of the three rule times, and a tie goes
    /// to the earlier rule: Quiet, then Slow, then Cap.
    #[kani::proof]
    #[kani::unwind(3)]
    fn upload_end_first_rule_wins() {
        let data_at: u64 = kani::any();
        let bytes: u64 = kani::any();
        let max: u64 = kani::any();
        let (end, cut) = upload_end(data_at, bytes, max);
        let at_rate = |n: u64| n.saturating_mul(1000) / UPLOAD_RATE;
        let quiet = data_at.saturating_add(BODY_MS);
        let slow = BODY_MS.saturating_add(at_rate(bytes));
        let cap = BODY_MS.saturating_add(at_rate(max));
        assert_eq!(end, quiet.min(slow).min(cap));
        match cut {
            UploadCut::Quiet => assert_eq!(end, quiet),
            UploadCut::Slow => {
                assert_eq!(end, slow);
                assert!(quiet > slow);
            }
            UploadCut::Cap => {
                assert_eq!(end, cap);
                assert!(quiet > cap && slow > cap);
            }
        }
    }

    /// Later data never ends the read sooner: raising when the last data
    /// came can only push the end back.
    #[kani::proof]
    #[kani::unwind(3)]
    fn upload_end_later_data_never_sooner() {
        let data_at: u64 = kani::any();
        let bytes: u64 = kani::any();
        let max: u64 = kani::any();
        let later_data: u64 = kani::any();
        kani::assume(later_data >= data_at);
        let (end, _cut) = upload_end(data_at, bytes, max);
        let (end_later, _cut) = upload_end(later_data, bytes, max);
        assert!(end_later >= end);
    }

    /// More bytes never ends the read sooner: raising what has been sent
    /// can only push the end back. The byte counts are taken within u32
    /// because every body the server reads is capped by a fixed size far
    /// below that (the largest, an upload, is 14 MiB) and the read never
    /// counts past its cap. The corner where the count saturates stays
    /// proved: upload_end_first_rule_wins pins the end to the exact
    /// saturating formula over the whole range, and
    /// upload_end_within_body_ms_and_cap proves its bounds there.
    #[kani::proof]
    #[kani::unwind(3)]
    fn upload_end_more_bytes_never_sooner() {
        let data_at: u64 = kani::any();
        let bytes: u32 = kani::any();
        let max: u64 = kani::any();
        let more_bytes: u32 = kani::any();
        let bytes = u64::from(bytes);
        let more_bytes = u64::from(more_bytes);
        kani::assume(more_bytes >= bytes);
        let (end, _cut) = upload_end(data_at, bytes, max);
        let (end_more, _cut) = upload_end(data_at, more_bytes, max);
        assert!(end_more >= end);
    }
}
