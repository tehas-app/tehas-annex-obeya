use serde::Deserialize;

use super::*;

/// `GET /annex/obeya/f/<f>/ticket/<n>/debug` (D17): a ticket's flow, verbatim,
/// oldest first, as industry read it from the tracker, its own records and
/// the factory API. Each event is `{"at", "who", "kind", ...}`; a kind
/// Obeya does not know is shown as it came. `unread` names the reads that
/// failed, `capped` that the oldest were left out.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Flow {
    pub api: u64,
    pub issue: u64,
    pub events: Vec<FlowEvent>,
    pub capped: bool,
    pub unread: Vec<String>,
}

/// What a flow event is, in Obeya's words. Industry's word for each kind
/// is named here, where its answer is read, and nowhere else: the debug
/// output matches these variants and never one of industry's words. A
/// word this Obeya does not know is `Other`, its spelling kept inside it
/// to be said in the output, never compared as one of industry's kinds.
/// The output does compare it with the words of Obeya's own records, so
/// one spelled as a record of Obeya's own is said as that record is. The
/// one owner, as `decide::state::Kind` and `decide::state::BoardStage` are
/// for their word sets.
#[derive(Clone, Debug, PartialEq)]
pub enum FlowKind {
    Label,
    State,
    StateNow,
    Comment,
    Press,
    Factory,
    Other(String),
}

impl FlowKind {
    /// The kind an industry word names; one this Obeya does not know is
    /// kept as it was, inside `Other`.
    pub fn of(word: &str) -> FlowKind {
        match word {
            "label" => FlowKind::Label,
            "state" => FlowKind::State,
            "state_now" => FlowKind::StateNow,
            "comment" => FlowKind::Comment,
            "press" => FlowKind::Press,
            "factory" => FlowKind::Factory,
            _ => FlowKind::Other(word.to_owned()),
        }
    }

    /// The word a kind is written under: industry's own, as the answer
    /// gave it. The output says it, never compares it.
    pub fn word(&self) -> &str {
        match self {
            FlowKind::Label => "label",
            FlowKind::State => "state",
            FlowKind::StateNow => "state_now",
            FlowKind::Comment => "comment",
            FlowKind::Press => "press",
            FlowKind::Factory => "factory",
            FlowKind::Other(word) => word,
        }
    }

    /// What an event of this kind holds, read from its fields `f` as they
    /// are now: hand it masked fields and the parts are masked. None for
    /// a kind Obeya does not know, whose fields mean nothing here.
    pub fn parts(&self, f: &Fields) -> Option<FlowParts> {
        Some(match self {
            FlowKind::Label => FlowParts::Label {
                action: f.plain("action"),
                label: f.plain("label"),
            },
            FlowKind::State => FlowParts::State {
                from: f.plain("from"),
                to: f.plain("to"),
                read_from: f.plain("read_from"),
                says: f.text("says").map(str::to_owned),
            },
            FlowKind::StateNow => FlowParts::StateNow {
                state: f.plain("state"),
            },
            FlowKind::Comment => FlowParts::Comment {
                id: f.plain("id"),
                by_bot: f.truthy("by_bot"),
                url: f.plain("url"),
                body: f.plain("body"),
            },
            FlowKind::Press => FlowParts::Press {
                press_kind: NamedPart::of(f, "press_kind"),
                choice: NamedPart::of(f, "choice"),
                words: f.plain("words"),
                wrote: f
                    .get("wrote")
                    .filter(Fields::is_object_it)
                    .map(|w| WrotePart {
                        what: w.plain("what"),
                        url: w.plain("url"),
                    }),
                refused: given(f, "refused"),
            },
            FlowKind::Factory => FlowParts::Factory {
                turn: f.plain("turn"),
                from: f.plain("from"),
                started: f.plain("started"),
                ended: f.plain("ended"),
                input: given(f, "input"),
                plan_line: f.json_of("plan_line"),
            },
            FlowKind::Other(_) => return None,
        })
    }
}

impl<'de> Deserialize<'de> for FlowKind {
    /// The word read as it came, and named: a kind that is not a text is
    /// unreadable, never guessed.
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<FlowKind, D::Error> {
        String::deserialize(d).map(|w| FlowKind::of(&w))
    }
}

/// One event of a ticket's flow: when, to the second in UTC, who (none for
/// the factory), what kind, and the rest as industry gave it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlowEvent {
    pub at: String,
    #[serde(deserialize_with = "present")]
    pub who: Option<String>,
    /// Industry's kind, read to the variant by the answer's own decoding.
    pub kind: FlowKind,
    #[serde(flatten)]
    rest: Fields,
}

impl FlowEvent {
    /// The fields beyond the named ones, as industry gave them.
    pub fn rest(&self) -> &Fields {
        &self.rest
    }
}

/// What a flow event holds beyond its time, who and kind, by its kind.
/// The program reads industry's name for each field in
/// [`FlowKind::parts`] and nowhere else. The output shows industry's
/// record whatever it holds, so a part is the words for it, as
/// [`Fields::plain`] gives them: no field makes an event unreadable. An
/// `Option` is none when the field is missing or null.
#[derive(Clone, Debug, PartialEq)]
pub enum FlowParts {
    Label {
        action: String,
        label: String,
    },
    State {
        from: String,
        to: String,
        read_from: String,
        /// None also when it is not a text.
        says: Option<String>,
    },
    StateNow {
        state: String,
    },
    Comment {
        id: String,
        /// Only when industry says `true`.
        by_bot: bool,
        url: String,
        body: String,
    },
    Press {
        press_kind: Option<NamedPart>,
        choice: Option<NamedPart>,
        words: String,
        /// None also when it is not an object.
        wrote: Option<WrotePart>,
        refused: Option<String>,
    },
    Factory {
        turn: String,
        from: String,
        started: String,
        ended: String,
        input: Option<String>,
        /// Its JSON, `null` when it is missing.
        plan_line: String,
    },
}

/// A field the output says by industry's own name for it, with the name,
/// so the output never spells it.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedPart {
    pub name: &'static str,
    pub says: String,
}

impl NamedPart {
    fn of(f: &Fields, name: &'static str) -> Option<NamedPart> {
        given(f, name).map(|says| NamedPart { name, says })
    }
}

/// What a press wrote on the tracker, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct WrotePart {
    pub what: String,
    pub url: String,
}

/// The words for the field under `name`, none when it is missing or null.
fn given(f: &Fields, name: &str) -> Option<String> {
    f.present(name).then(|| f.plain(name))
}
