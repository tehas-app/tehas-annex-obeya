// The ticket view (`/ticket/<n>`) as industry answers it, its progress
// and the presses it lists, and the logbook entries beside them.

use serde::Serialize;

use super::StateOf;
use super::refusals::SentAsk;
use obeya_core::asks::PressKind;

/// A ticket's view (`/ticket/<n>`), and a press's or a close's answer
/// with industry's sentence after it.
#[derive(Serialize)]
pub struct SentView {
    pub factory: &'static str,
    pub issue: u64,
    pub title: String,
    pub url: String,
    pub you: &'static str,
    pub managed: bool,
    pub state: StateOf,
    pub lock: Option<&'static str>,
    pub waits: (),
    pub question: Option<SentQuestion>,
    pub stop: (),
    pub actions: Vec<SentAction>,
    pub chat: [(); 0],
    pub logbook: Vec<SentEntry>,
    pub assistant: SentAssistant,
    pub progress: Option<SentProgress>,
    pub text: String,
    pub walk: SentWalk,
    pub millwright: SentMillwright,
    pub preview: Option<SentPreview>,
    pub pending: Option<SentPending>,
    pub changes_unread: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

#[derive(Serialize)]
pub struct SentAction {
    pub kind: &'static str,
    pub text: &'static str,
    pub enabled: bool,
    pub why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasons: Option<[&'static str; 3]>,
}

#[derive(Serialize)]
pub struct SentQuestion {
    pub answers: Vec<SentChoice>,
    pub why: (),
}

#[derive(Serialize)]
pub struct SentChoice {
    pub label: &'static str,
    pub choice: &'static str,
}

/// An entry of a ticket's logbook: the issue as opened, a comment, a
/// plugin's answer, the closing. Written by hand so the keys come in the
/// order the untyped `json!` literals wrote them: `Serialize` puts
/// flattened fields last, and the sample's bytes must not move (D34's
/// fields exist to be unread; a reader could not tell the difference,
/// but the byte snapshot holds the fixture's answers key for key).
pub struct SentEntry {
    pub id: String,
    pub at: i64,
    pub who: &'static str,
    pub kind: &'static str,
    pub answered: Option<SentAnswered>,
    pub text: String,
    pub more: u64,
    pub closing: Option<SentClosing>,
    pub url: String,
}

impl Serialize for SentEntry {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap as _;
        let n =
            7 + usize::from(self.answered.is_some()) * 3 + usize::from(self.closing.is_some()) * 2;
        let mut m = s.serialize_map(Some(n))?;
        m.serialize_entry("id", &self.id)?;
        m.serialize_entry("at", &self.at)?;
        m.serialize_entry("who", &self.who)?;
        m.serialize_entry("kind", &self.kind)?;
        if let Some(a) = &self.answered {
            m.serialize_entry("how", &a.how)?;
            m.serialize_entry("by", &a.by)?;
            m.serialize_entry("plugin", &a.plugin)?;
        }
        m.serialize_entry("text", &self.text)?;
        m.serialize_entry("more", &self.more)?;
        if let Some(c) = &self.closing {
            m.serialize_entry("reason", &c.reason)?;
            m.serialize_entry("of", &c.of)?;
        }
        m.serialize_entry("url", &self.url)?;
        m.end()
    }
}

/// How a plugin's answer came (D34): fields Obeya does not read.
#[derive(Serialize)]
pub struct SentAnswered {
    pub how: &'static str,
    pub by: &'static str,
    pub plugin: SentPlugin,
}

#[derive(Serialize)]
pub struct SentPlugin {
    pub name: &'static str,
    pub commit: &'static str,
}

/// The closing, as industry is asked to send it (D15).
#[derive(Serialize)]
pub struct SentClosing {
    pub reason: &'static str,
    pub of: Option<u64>,
}

#[derive(Serialize)]
pub struct SentAssistant {
    pub on: bool,
    pub thinking: bool,
}

#[derive(Serialize)]
pub struct SentWalk {
    pub may_withdraw: bool,
    pub may_change: bool,
}

/// Where the work stands: its stages, and the detail of the one it is at.
#[derive(Serialize)]
pub struct SentProgress {
    pub stages: Vec<SentStage>,
    pub detail: SentDetail,
}

#[derive(Serialize)]
pub struct SentStage {
    pub key: &'static str,
    pub name: &'static str,
    pub mark: &'static str,
    pub fact: SentFact,
}

#[derive(Serialize)]
pub struct SentFact {
    pub text: String,
}

#[derive(Serialize)]
pub struct SentDetail {
    pub at: u64,
    pub tone: &'static str,
    pub ask: bool,
    pub ticks: Option<SentTicks>,
    pub rows: Vec<Vec<SentCell>>,
}

#[derive(Serialize)]
pub struct SentTicks {
    pub at: u64,
    pub total: u64,
}

/// A cell of the detail's rows, by its kind.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SentCell {
    What {
        text: String,
    },
    Since {
        pre: &'static str,
        at: i64,
    },
    #[serde(rename = "value")]
    Count {
        pre: &'static str,
        value: &'static str,
        post: &'static str,
    },
    Took {
        pre: &'static str,
        seconds: i64,
    },
    Link {
        pre: &'static str,
        href: String,
        text: String,
        post: &'static str,
    },
    Text {
        text: String,
    },
}

#[derive(Serialize)]
pub struct SentMillwright {
    pub ask: Option<SentAsk>,
    pub acts: Vec<SentAct>,
}

#[derive(Serialize)]
pub struct SentAct {
    pub what: &'static str,
    pub at: (),
}

#[derive(Serialize)]
pub struct SentPreview {
    pub url: &'static str,
    pub state: &'static str,
}

/// The press the factory has not acted on yet (D26).
#[derive(Serialize)]
pub struct SentPending {
    pub kind: &'static str,
    pub choice: Option<String>,
    pub by: &'static str,
    pub at: i64,
    pub stale: bool,
}

/// How industry says a closing after "closed": "as completed", "as not
/// planned", "as a duplicate of #m".
pub fn industry_how(reason: &str, of: Option<u64>) -> String {
    match (reason, of) {
        ("duplicate", Some(m)) => format!("as a duplicate of #{m}"),
        ("not_planned", _) => "as not planned".to_owned(),
        _ => "as completed".to_owned(),
    }
}

/// A logbook entry with nothing but its id, time, author, kind, text and
/// address.
pub fn entry(
    id: String,
    at: i64,
    who: &'static str,
    kind: &'static str,
    text: String,
    url: String,
) -> SentEntry {
    SentEntry {
        id,
        at,
        who,
        kind,
        answered: None,
        text,
        more: 0,
        closing: None,
        url,
    }
}

/// A press a ticket's view lists: its kind, its words, and why it is off.
pub fn rule(kind: PressKind, text: &'static str, enabled: bool, why: Option<&str>) -> SentAction {
    SentAction {
        kind: kind.word(),
        text,
        enabled,
        why: why.map(str::to_owned),
        reasons: None,
    }
}

/// The six stages of a ticket's progress, their words and their names. The
/// one spelling of these words: the sample's state words that share a word
/// with a stage are named from this table (R1, #457).
pub const STAGES: [(&str, &str); 6] = [
    ("idea", "Idea"),
    ("line", "In line"),
    ("plan", "Blueprint"),
    ("prod", "Production"),
    ("review", "Review"),
    ("ship", "Shipped"),
];

/// The six stages of a ticket's progress, each with its mark and its fact.
pub fn stages(marks: [&'static str; 6], facts: [&str; 6]) -> Vec<SentStage> {
    STAGES
        .into_iter()
        .zip(marks.into_iter().zip(facts))
        .map(|((key, name), (mark, fact))| SentStage {
            key,
            name,
            mark,
            fact: SentFact {
                text: fact.to_owned(),
            },
        })
        .collect()
}
