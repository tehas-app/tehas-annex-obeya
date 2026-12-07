// The presses and the close as industry takes them: what an act reads of
// a body, and the answers a press gives besides the ticket's view.

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use obeya_core::asks::{Close, Press, PressKind};

/// An answer with only industry's sentence, or nothing: what a press
/// answers when its ticket's view cannot be made.
#[derive(Serialize)]
pub struct SentSaid {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

/// A field of an act's body as industry reads it: left out, of the type it
/// takes, null, or anything else.
#[derive(Default, Deserialize)]
#[serde(untagged)]
pub enum Came<T> {
    #[default]
    #[serde(skip)]
    Missing,
    Is(T),
    Null(()),
    Other(IgnoredAny),
}

impl<T> Came<T> {
    pub fn is(&self) -> Option<&T> {
        match self {
            Came::Is(v) => Some(v),
            _ => None,
        }
    }

    /// Whether the body says it at all, null among what it says.
    fn said(&self) -> bool {
        !matches!(self, Came::Missing)
    }

    /// Left out or null.
    pub fn none(&self) -> bool {
        matches!(self, Came::Missing | Came::Null(()))
    }
}

/// What industry's act reads a body as, from its `kind` and whether it
/// says who it is `by`: an answer is `{issue, choice, by}` (D26), and may
/// say its kind; any other press says it, and so does a close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acted<'a> {
    Press(PressKind),
    Close,
    /// A kind that is neither, as it came; empty when none is said.
    Other(&'a str),
}

impl<'a> Acted<'a> {
    pub fn of(kind: Option<&'a str>, by: bool) -> Acted<'a> {
        match kind {
            Some(Close::WORD) => Acted::Close,
            Some(k) => PressKind::of(k).map_or(Acted::Other(k), Acted::Press),
            None if by => Acted::Press(PressKind::Answer),
            None => Acted::Other(""),
        }
    }

    /// The press, when it is one.
    pub fn press(self) -> Option<PressKind> {
        match self {
            Acted::Press(k) => Some(k),
            Acted::Close | Acted::Other(_) => None,
        }
    }

    pub fn word(self) -> &'a str {
        match self {
            Acted::Press(k) => k.word(),
            Acted::Close => Close::WORD,
            Acted::Other(w) => w,
        }
    }
}

/// A press or a close on a ticket: both go to industry as one act.
pub enum Act<'a> {
    Press(&'a Press),
    Close(&'a Close),
}

/// What an `AsCame` holds, read as `T`, the type the stand-in acts on.
/// Obeya keeps only JSON of its own making this way, so what does not read
/// says there was nothing to act on. The stand-in reads a pass-on the way
/// industry would, and this is the one place the fixture names a wire
/// value for one.
pub fn wire<T: serde::de::DeserializeOwned>(v: &obeya_core::asks::AsCame) -> Option<T> {
    serde_json::from_value(serde_json::to_value(v).ok()?).ok()
}

/// What industry's act reads of a press's or a close's body.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ActBody {
    pub kind: Came<String>,
    pub by: Came<String>,
    pub issue: Came<u64>,
    pub choice: Came<String>,
    pub text: Came<String>,
    pub reason: Came<String>,
    pub note: Came<String>,
    pub of: Came<u64>,
}

impl ActBody {
    /// The body of `act` on ticket `n`, as the adapter writes it.
    pub fn of(n: u64, act: &Act<'_>) -> ActBody {
        let text = |s: &str| Came::Is(s.to_owned());
        match act {
            Act::Press(Press::Reply { text: t }) => ActBody {
                kind: text(PressKind::Reply.word()),
                text: text(t),
                ..ActBody::default()
            },
            Act::Press(Press::Answer(a)) => ActBody {
                issue: Came::Is(n),
                choice: Came::Is(a.choice.word()),
                by: text(&a.by),
                ..ActBody::default()
            },
            // A body that is not an object says nothing.
            Act::Press(Press::AsCame { act, .. }) => wire::<ActBody>(act).unwrap_or_default(),
            Act::Close(close) => ActBody {
                kind: text(Close::WORD),
                reason: text(close.reason.word()),
                of: close.of.map_or(Came::Missing, Came::Is),
                note: close.note.as_deref().map_or(Came::Missing, text),
                ..ActBody::default()
            },
        }
    }

    pub fn acted(&self) -> Acted<'_> {
        Acted::of(self.kind.is().map(String::as_str), self.by.said())
    }
}

/// A point added to a ticket's text.
#[derive(Serialize)]
pub struct SentAdded {
    pub ok: bool,
    pub url: String,
}

/// A ticket's text changed.
#[derive(Serialize)]
pub struct SentChanged {
    pub number: u64,
    pub changed: bool,
}

/// A comment posted.
#[derive(Serialize)]
pub struct SentUrl {
    pub url: String,
}

/// A ticket filed, its sub-tickets, its epic and its release.
#[derive(Serialize)]
pub struct SentFiled {
    pub number: u64,
    pub url: String,
    pub subs: Vec<SentIssue>,
    pub epic: Option<u64>,
    pub release: SentRelease,
}

#[derive(Serialize)]
pub struct SentIssue {
    pub number: u64,
    pub url: String,
}

#[derive(Serialize)]
pub struct SentRelease {
    pub slot: &'static str,
    pub title: &'static str,
}
