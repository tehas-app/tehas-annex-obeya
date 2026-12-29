//! What Obeya asks industry to do, as types. The adapter writes them as
//! industry's bodies; nothing here knows a field name.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::decide::releases::Slot;

/// A value Obeya passes on as it came, unread, because it does not check
/// it today. Each use is an owner's call (`docs/architecture.md`, "Found on
/// the way"). Read from the page's request as it came too, and null
/// where the request left it out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AsCame(Value);

impl AsCame {
    /// The value as it came, kept for the pass-on. Every value Obeya
    /// keeps this way is already a `Value`: read off the wire, or written
    /// by `json!` here (a pin, a press's act, a board place). There is
    /// nothing left to serialise and nothing that can fail. The adapter
    /// embeds an `AsCame` whole, being itself the JSON it holds.
    pub fn of(v: Value) -> AsCame {
        AsCame(v)
    }
}

/// The kind of release a press prepares or makes (D10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseKind {
    Minor,
    Patch,
}

impl ReleaseKind {
    pub fn word(self) -> &'static str {
        match self {
            ReleaseKind::Minor => "minor",
            ReleaseKind::Patch => "patch",
        }
    }

    pub fn of(word: &str) -> Option<ReleaseKind> {
        [ReleaseKind::Minor, ReleaseKind::Patch]
            .into_iter()
            .find(|k| k.word() == word)
    }
}

/// A press on a ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressKind {
    Start,
    Hold,
    Release,
    Top,
    Retry,
    Plan,
    Answer,
    Reply,
}

impl PressKind {
    pub const ALL: [PressKind; 8] = [
        PressKind::Start,
        PressKind::Hold,
        PressKind::Release,
        PressKind::Top,
        PressKind::Retry,
        PressKind::Plan,
        PressKind::Answer,
        PressKind::Reply,
    ];

    /// The presses' words, in [`PressKind::ALL`]'s order: what the helper
    /// offers. Closing is not among them: the helper never offers it, and
    /// only the page's own dialog sends it, after asking first.
    pub const WORDS: [&'static str; 8] = [
        "start", "hold", "release", "top", "retry", "plan", "answer", "reply",
    ];

    /// The words of presses Obeya made once and makes no more (D53). A line
    /// kept from before may still offer one, and an open page may send one:
    /// it is refused by its name, never as a word nobody knows.
    const GONE: [&'static str; 1] = ["refine"];

    /// Whether `word` names a press Obeya makes no more.
    pub fn gone(word: &str) -> bool {
        PressKind::GONE.contains(&word)
    }

    pub fn word(self) -> &'static str {
        PressKind::WORDS[self as usize]
    }

    pub fn of(word: &str) -> Option<PressKind> {
        PressKind::ALL.into_iter().find(|k| k.word() == word)
    }
}

/// The word an answer to a ticket's question sends (D26): `option:<k>`
/// (from 1), `update` or `end`. It is only ever one the question lists
/// beside its label, never made from a label or a place in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Option(u32),
    Update,
    End,
}

impl Choice {
    pub fn word(self) -> String {
        match self {
            Choice::Option(k) => format!("option:{k}"),
            Choice::Update => "update".to_owned(),
            Choice::End => "end".to_owned(),
        }
    }

    /// The choice `word` names, written exactly as `word` writes it; none
    /// for any other word.
    pub fn of(word: &str) -> Option<Choice> {
        let c = match word {
            "update" => Choice::Update,
            "end" => Choice::End,
            w => Choice::Option(w.strip_prefix("option:")?.parse().ok()?),
        };
        (c != Choice::Option(0) && c.word() == word).then_some(c)
    }
}

/// An answer to a ticket's question, as the person signed in (D26).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerAsk {
    pub choice: Choice,
    /// The person's login.
    pub by: String,
}

/// How a ticket is closed (D15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    Completed,
    NotPlanned,
    Duplicate,
}

impl CloseReason {
    pub const ALL: [CloseReason; 3] = [
        CloseReason::Completed,
        CloseReason::NotPlanned,
        CloseReason::Duplicate,
    ];

    /// The ways a person closes a ticket, as the tracker names them, in
    /// [`CloseReason::ALL`]'s order.
    pub const WORDS: [&'static str; 3] = ["completed", "not_planned", "duplicate"];

    pub fn word(self) -> &'static str {
        CloseReason::WORDS[self as usize]
    }

    pub fn of(word: &str) -> Option<CloseReason> {
        CloseReason::ALL.into_iter().find(|r| r.word() == word)
    }
}

/// The releases' plan applied, on the board it was made on: the page's
/// basis as it came, null if none (owner's call 4).
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyAsk {
    pub basis: AsCame,
}

/// A unit of the releases moved.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveAsk {
    /// As the page or the stored offer gave it (owner's call 3).
    pub pin: AsCame,
    pub to: Place,
    /// Where in the release; none is its end, as industry takes it.
    pub at: Option<u64>,
    /// The board the move was made on; none is left out.
    pub basis: Option<String>,
}

/// Where a move goes: a slot the page named and Obeya checked, or the
/// stored offer's word as it came (owner's call 5).
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Slot(Slot),
    AsCame(AsCame),
}

/// A press on a ticket.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    /// A reply to the planner: the person's words, and only them; the
    /// adapter writes the body industry takes.
    Reply { text: String },
    /// An answer to the ticket's question, by its word (D26).
    Answer(AnswerAsk),
    /// Any other press, as the page or the helper's offer gave it (owner's
    /// call 2). `kind` is the checked word; `act`
    /// goes whole.
    AsCame { kind: PressKind, act: AsCame },
}

/// A close of a ticket (D15), checked by `decide::closing::close_request`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Close {
    pub reason: CloseReason,
    /// The ticket it duplicates.
    pub of: Option<u64>,
    /// The person's note; none is left out.
    pub note: Option<String>,
}

impl Close {
    /// The kind a close is sent with, which no press shares: only the
    /// page's own dialog sends it, after asking first.
    pub const WORD: &'static str = "close";
}

/// A ticket's title and text changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeAsk {
    pub title: String,
    pub body: String,
}

/// A comment on a ticket, and whether it answers the millwright's ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentAsk {
    pub text: String,
    pub answers_ask: bool,
    /// Obeya's own id for a press that may be retried, industry's `key`:
    /// a repeat with the same key posts nothing more, while a comment
    /// with no key presses every time. A chat's removal sends one, and a
    /// comment whose page names its press (`decide::logbook::comment_key`).
    pub key: Option<String>,
}

/// What a draft is: an idea to build, or a problem to fix. The two words
/// are written and read here, as [`PressKind`] does its words. The tool
/// offers them and the store keeps a draft's. The page's own copy, held
/// equal in `assets/test/words.test.mjs`, went with the pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DraftKind {
    Idea,
    Problem,
}

impl DraftKind {
    pub const ALL: [DraftKind; 2] = [DraftKind::Idea, DraftKind::Problem];

    /// The kind words, in [`DraftKind::ALL`]'s order: the helper's tool
    /// offers them in this order, and a stored draft holds one.
    pub const WORDS: [&'static str; 2] = ["idea", "problem"];

    /// The kind's word, as the draft stores it and the file ask sends it.
    pub fn word(self) -> &'static str {
        DraftKind::WORDS[self as usize]
    }

    /// The kind of a word: none when it is neither, so an unknown word is
    /// read as unreadable, never as a default kind.
    pub fn of(word: &str) -> Option<DraftKind> {
        DraftKind::ALL.into_iter().find(|k| k.word() == word)
    }
}

/// A draft filed as tickets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileAsk {
    /// The draft's id at industry, so a filing tried again is not filed twice.
    pub draft: String,
    /// The draft's kind as its [`DraftKind::word`], for industry's body.
    pub kind: String,
    pub title: String,
    pub body: String,
    /// The epic its sub-tickets join; none is null.
    pub epic: Option<u64>,
    pub subs: Vec<SubAsk>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubAsk {
    pub title: String,
    pub body: String,
}

/// A debug output filed as an issue (D17), each part masked already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportAsk {
    pub title: String,
    pub expected: String,
    pub instead: String,
    pub body: String,
}

impl ReportAsk {
    /// The longest title of a debug output filed as an issue (D17), in
    /// characters, as industry takes it.
    pub const TITLE_MAX: usize = 200;
    /// What a person says in each of the two answers of a filing, at most,
    /// in characters.
    pub const SAID_MAX: usize = 4000;
    /// The most a debug output filed may be, in bytes: 960 KiB, the most
    /// one answer to the room holds (`decide::limits::ANSWER_BYTES`, held
    /// equal where the report is read), so whatever the room shows of an
    /// output can be filed whole.
    pub const OUTPUT_MAX: usize = (1 << 20) - (64 << 10);
}

#[cfg(test)]
mod tests {
    use super::DraftKind;
    use serde_json::{from_str, json};

    #[test]
    fn the_draft_kind_words_round_trip_and_refuse_any_other() {
        assert_eq!(DraftKind::WORDS, ["idea", "problem"]);
        for k in DraftKind::ALL {
            assert_eq!(DraftKind::of(k.word()), Some(k));
        }
        // An unknown word, however near, is none: never a default kind.
        assert_eq!(DraftKind::of("wish"), None);
        assert_eq!(DraftKind::of("Idea"), None);
        assert_eq!(DraftKind::of("idea "), None);
        // The stored word is the lowercase word, as the drafts always held it.
        assert_eq!(json!(DraftKind::Problem), json!("problem"));
        assert_eq!(from_str::<DraftKind>("\"idea\"").unwrap(), DraftKind::Idea);
    }
}
