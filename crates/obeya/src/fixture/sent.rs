use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use obeya_core::answers::Skills;
use obeya_core::asks::{Close, Press, PressKind};

// Industry's answers as the fixture writes them. Each type writes its
// fields in industry's order, so the bytes the port's decoders read are
// those industry sends. A field written as `()` is always null here, and
// `[(); 0]` always an empty list.

/// A refusal: industry's sentence, and the millwright's ask when a comment
/// would answer it (A15).
#[derive(Serialize)]
pub(super) struct SentRefusal {
    pub(super) error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ask: Option<SentAsk>,
}

/// The millwright's ask, in a refusal and in a ticket's view.
#[derive(Serialize)]
pub(super) struct SentAsk {
    pub(super) question: &'static str,
    pub(super) options: [&'static str; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) answers: Option<bool>,
}

/// Industry's `state` for a ticket: a phase carries its label (D32).
#[derive(Serialize)]
pub(super) struct StateOf {
    pub(super) kind: String,
    pub(super) says: &'static str,
    pub(super) tone: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) phase: Option<&'static str>,
}

/// A ticket's view (`/ticket/<n>`), and a press's or a close's answer
/// with industry's sentence after it.
#[derive(Serialize)]
pub(super) struct SentView {
    pub(super) factory: &'static str,
    pub(super) issue: u64,
    pub(super) title: String,
    pub(super) url: String,
    pub(super) you: &'static str,
    pub(super) managed: bool,
    pub(super) state: StateOf,
    pub(super) lock: Option<&'static str>,
    pub(super) waits: (),
    pub(super) question: Option<SentQuestion>,
    pub(super) stop: (),
    pub(super) actions: Vec<SentAction>,
    pub(super) chat: [(); 0],
    pub(super) logbook: Vec<SentEntry>,
    pub(super) assistant: SentAssistant,
    pub(super) progress: Option<SentProgress>,
    pub(super) text: String,
    pub(super) walk: SentWalk,
    pub(super) millwright: SentMillwright,
    pub(super) preview: Option<SentPreview>,
    pub(super) pending: Option<SentPending>,
    pub(super) changes_unread: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) said: Option<String>,
}

/// An answer with only industry's sentence, or nothing: what a press
/// answers when its ticket's view cannot be made.
#[derive(Serialize)]
pub(super) struct SentSaid {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) said: Option<String>,
}

#[derive(Serialize)]
pub(super) struct SentAction {
    pub(super) kind: &'static str,
    pub(super) text: &'static str,
    pub(super) enabled: bool,
    pub(super) why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) reasons: Option<[&'static str; 3]>,
}

#[derive(Serialize)]
pub(super) struct SentQuestion {
    pub(super) answers: Vec<SentChoice>,
    pub(super) why: (),
}

#[derive(Serialize)]
pub(super) struct SentChoice {
    pub(super) label: &'static str,
    pub(super) choice: &'static str,
}

/// An entry of a ticket's logbook: the issue as opened, a comment, a
/// plugin's answer, the closing. Written by hand so the keys come in the
/// order the untyped `json!` literals wrote them: `Serialize` puts
/// flattened fields last, and the sample's bytes must not move (D34's
/// fields exist to be unread; a reader could not tell the difference,
/// but the byte snapshot holds the fixture's answers key for key).
pub(super) struct SentEntry {
    pub(super) id: String,
    pub(super) at: i64,
    pub(super) who: &'static str,
    pub(super) kind: &'static str,
    pub(super) answered: Option<SentAnswered>,
    pub(super) text: String,
    pub(super) more: u64,
    pub(super) closing: Option<SentClosing>,
    pub(super) url: String,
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
pub(super) struct SentAnswered {
    pub(super) how: &'static str,
    pub(super) by: &'static str,
    pub(super) plugin: SentPlugin,
}

#[derive(Serialize)]
pub(super) struct SentPlugin {
    pub(super) name: &'static str,
    pub(super) commit: &'static str,
}

/// The closing, as industry is asked to send it (D15).
#[derive(Serialize)]
pub(super) struct SentClosing {
    pub(super) reason: &'static str,
    pub(super) of: Option<u64>,
}

#[derive(Serialize)]
pub(super) struct SentAssistant {
    pub(super) on: bool,
    pub(super) thinking: bool,
}

#[derive(Serialize)]
pub(super) struct SentWalk {
    pub(super) may_withdraw: bool,
    pub(super) may_change: bool,
}

/// Where the work stands: its stages, and the detail of the one it is at.
#[derive(Serialize)]
pub(super) struct SentProgress {
    pub(super) stages: Vec<SentStage>,
    pub(super) detail: SentDetail,
}

#[derive(Serialize)]
pub(super) struct SentStage {
    pub(super) key: &'static str,
    pub(super) name: &'static str,
    pub(super) mark: &'static str,
    pub(super) fact: SentFact,
}

#[derive(Serialize)]
pub(super) struct SentFact {
    pub(super) text: String,
}

#[derive(Serialize)]
pub(super) struct SentDetail {
    pub(super) at: u64,
    pub(super) tone: &'static str,
    pub(super) ask: bool,
    pub(super) ticks: Option<SentTicks>,
    pub(super) rows: Vec<Vec<SentCell>>,
}

#[derive(Serialize)]
pub(super) struct SentTicks {
    pub(super) at: u64,
    pub(super) total: u64,
}

/// A cell of the detail's rows, by its kind.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum SentCell {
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
pub(super) struct SentMillwright {
    pub(super) ask: Option<SentAsk>,
    pub(super) acts: Vec<SentAct>,
}

#[derive(Serialize)]
pub(super) struct SentAct {
    pub(super) what: &'static str,
    pub(super) at: (),
}

#[derive(Serialize)]
pub(super) struct SentPreview {
    pub(super) url: &'static str,
    pub(super) state: &'static str,
}

/// The press the factory has not acted on yet (D26).
#[derive(Serialize)]
pub(super) struct SentPending {
    pub(super) kind: &'static str,
    pub(super) choice: Option<String>,
    pub(super) by: &'static str,
    pub(super) at: i64,
    pub(super) stale: bool,
}

/// One of [`super::LEFT_OUT`] as industry lists it.
#[derive(Serialize)]
pub(super) struct LeftOutRow {
    pub(super) issue: u64,
    pub(super) why: &'static str,
}

/// The open tickets (`/tickets`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SentTickets {
    pub(super) factory: &'static str,
    pub(super) managed: bool,
    pub(super) generated_at: &'static str,
    pub(super) age: u64,
    pub(super) tickets: Vec<SentRow>,
    #[serde(rename = "left_out", skip_serializing_if = "Option::is_none")]
    pub(super) left_out: Option<Vec<LeftOutRow>>,
}

/// A ticket's row in the open list.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SentRow {
    pub(super) issue: u64,
    pub(super) title: String,
    pub(super) url: String,
    pub(super) author: &'static str,
    pub(super) created_at: i64,
    pub(super) state: StateOf,
    pub(super) hold: Option<SentHold>,
    pub(super) waits: [(); 0],
    pub(super) epic: Option<SentPart>,
    pub(super) is_epic: bool,
    pub(super) parts: Vec<u64>,
    pub(super) release: Option<String>,
    pub(super) queue: (),
    pub(super) place: (),
    pub(super) labels: Vec<&'static str>,
    pub(super) urgent: bool,
    pub(super) pinned: bool,
    pub(super) asked: bool,
    pub(super) pulls: Vec<u64>,
    pub(super) preview: Option<SentPreview>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) unread: bool,
    #[serde(rename = "changes_unread", skip_serializing_if = "std::ops::Not::not")]
    pub(super) changes_unread: bool,
}

#[derive(Serialize)]
pub(super) struct SentHold {
    pub(super) reason: String,
}

/// The epic a ticket is a part of, and which part.
#[derive(Serialize)]
pub(super) struct SentPart {
    pub(super) epic: u64,
    pub(super) part: usize,
}

/// A release's unit: a loose ticket or an epic.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum SentPin {
    Issue(u64),
    Epic(u64),
}

/// The releases (`/releases`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SentBoard {
    pub(super) slots: Vec<SentSlot>,
    pub(super) basis: String,
    pub(super) generated_at: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) release: Option<SentOffers>,
    #[serde(rename = "left_out", skip_serializing_if = "Option::is_none")]
    pub(super) left_out: Option<Vec<LeftOutRow>>,
}

/// The releases refused with the board beside industry's sentence
/// (`{"board": "refused"}`, OB-107): a shape industry never sends.
#[derive(Serialize)]
pub(super) struct SentRefusedBoard {
    #[serde(flatten)]
    pub(super) board: SentBoard,
    pub(super) error: &'static str,
}

#[derive(Serialize)]
pub(super) struct SentSlot {
    pub(super) slot: &'static str,
    pub(super) number: u64,
    pub(super) title: &'static str,
    pub(super) version: &'static str,
    pub(super) open: usize,
    pub(super) cap: Option<usize>,
    pub(super) units: Vec<SentUnit>,
}

#[derive(Serialize)]
pub(super) struct SentUnit {
    pub(super) pin: SentPin,
    pub(super) title: Option<String>,
    pub(super) fixed: bool,
    pub(super) frozen: bool,
    pub(super) urgent: bool,
    pub(super) pinned: bool,
    pub(super) tickets: Vec<SentUnitTicket>,
}

#[derive(Serialize)]
pub(super) struct SentUnitTicket {
    pub(super) issue: u64,
    pub(super) title: Option<String>,
    pub(super) stage: &'static str,
    pub(super) urgent: bool,
    pub(super) chosen: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) unread: bool,
}

/// The release presses on the board (D24).
#[derive(Serialize)]
pub(super) struct SentOffers {
    pub(super) minor: SentOffer,
    pub(super) patch: SentOffer,
}

#[derive(Serialize)]
pub(super) struct SentOffer {
    pub(super) version: String,
    pub(super) state: &'static str,
    pub(super) prepare: SentCan,
    pub(super) release: SentCan,
    pub(super) pull: Option<SentBump>,
    pub(super) changes: Vec<SentChange>,
    pub(super) notes: Option<&'static str>,
    pub(super) uat: Option<SentUat>,
    pub(super) roll: SentRoll,
}

#[derive(Serialize)]
pub(super) struct SentCan {
    pub(super) can: bool,
    pub(super) why: Option<String>,
}

/// The version bump's pull request.
#[derive(Serialize)]
pub(super) struct SentBump {
    pub(super) number: u64,
    pub(super) url: String,
}

#[derive(Serialize)]
pub(super) struct SentChange {
    pub(super) issue: u64,
    pub(super) title: Option<String>,
    pub(super) kind: &'static str,
}

#[derive(Serialize)]
pub(super) struct SentUat {
    pub(super) url: &'static str,
    pub(super) state: &'static str,
}

/// A release's roll (`milestones::offers`).
#[derive(Serialize)]
pub(super) struct SentRoll {
    pub(super) mode: &'static str,
    pub(super) state: &'static str,
    pub(super) at: Option<String>,
    pub(super) why: Option<String>,
    pub(super) auto: bool,
}

/// An Auto release plan (`/releases/plan`).
#[derive(Serialize)]
pub(super) struct SentPlanned {
    pub(super) plan: SentPlan,
    pub(super) moved: usize,
    pub(super) urgent: usize,
}

#[derive(Serialize)]
pub(super) struct SentPlan {
    pub(super) board: SentPlanBoard,
    pub(super) moves: Vec<SentMove>,
    pub(super) basis: String,
}

#[derive(Serialize)]
pub(super) struct SentPlanBoard {
    pub(super) current: Vec<SentPlanUnit>,
    pub(super) next: Vec<SentPlanUnit>,
    pub(super) backlog: Vec<SentPlanUnit>,
}

/// A unit as a plan's board has it: the pin and each ticket's stage and
/// urgency, nothing more.
#[derive(Serialize)]
pub(super) struct SentPlanUnit {
    pub(super) pin: SentPin,
    pub(super) tickets: Vec<SentPlanTicket>,
}

#[derive(Serialize)]
pub(super) struct SentPlanTicket {
    pub(super) issue: u64,
    pub(super) stage: &'static str,
    pub(super) urgent: bool,
}

#[derive(Serialize)]
pub(super) struct SentMove {
    pub(super) pin: SentPin,
    pub(super) from: &'static str,
    pub(super) to: &'static str,
    pub(super) tickets: usize,
    pub(super) urgent: bool,
}

/// A ticket's flow (`/ticket/<n>/debug`, D17).
#[derive(Serialize)]
pub(super) struct SentFlow {
    pub(super) api: u64,
    pub(super) issue: u64,
    pub(super) events: Vec<SentEvent>,
    pub(super) capped: bool,
    pub(super) unread: [(); 0],
}

/// An event of the flow: when, who, and what by its kind.
#[derive(Clone, Serialize)]
pub(super) struct SentEvent {
    pub(super) at: String,
    pub(super) who: Option<&'static str>,
    #[serde(flatten)]
    pub(super) what: SentWhat,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum SentWhat {
    Label {
        action: &'static str,
        label: &'static str,
    },
    Comment {
        id: String,
        url: String,
        body: String,
        by_bot: bool,
    },
    Press {
        press_kind: (),
        choice: (),
        words: String,
        wrote: Option<SentWrote>,
        refused: Option<String>,
    },
    Factory {
        from: &'static str,
        plan_line: SentPlanLine,
        turn: u64,
        started: String,
        ended: (),
        input: (),
    },
    StateNow {
        state: &'static str,
    },
}

/// What a press wrote on the tracker.
#[derive(Clone, Serialize)]
pub(super) struct SentWrote {
    pub(super) what: &'static str,
    pub(super) url: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SentPlanLine {
    pub(super) id: String,
    pub(super) issue: u64,
    pub(super) kind: &'static str,
    pub(super) turn: u64,
    pub(super) started_at: String,
}

/// A console of the work on a ticket (`/ticket/<n>/session`).
#[derive(Serialize)]
pub(super) struct SentRun {
    pub(super) run: String,
    pub(super) live: bool,
    pub(super) offset: usize,
    pub(super) next: usize,
    pub(super) size: usize,
    pub(super) text: String,
}

/// No work running on the ticket.
#[derive(Serialize)]
pub(super) struct SentNoRun {
    pub(super) run: (),
}

/// The plugin skills (`/skills`, D14).
#[derive(Serialize)]
pub(super) struct SentSkills {
    pub(super) api: u64,
    pub(super) chat: &'static str,
    pub(super) skills: Vec<SentSkill>,
}

#[derive(Serialize)]
pub(super) struct SentSkill {
    pub(super) plugin: &'static str,
    pub(super) label: &'static str,
    pub(super) commit: &'static str,
    pub(super) id: &'static str,
    pub(super) about: &'static str,
    pub(super) chats: [&'static str; 1],
    pub(super) text: &'static str,
    pub(super) sha256: String,
}

#[derive(Serialize)]
pub(super) struct SentSession {
    pub(super) session: &'static str,
}

#[derive(Serialize)]
pub(super) struct SentLogin {
    pub(super) login: &'static str,
}

#[derive(Serialize)]
pub(super) struct SentSignedOut {
    pub(super) signed_out: bool,
}

#[derive(Serialize)]
pub(super) struct SentAccess {
    pub(super) login: &'static str,
    pub(super) can_read: bool,
    pub(super) can_file: bool,
    pub(super) visibility: &'static str,
    pub(super) allowed: bool,
}

/// Whether the person may file a debug output, and where (D17).
#[derive(Serialize)]
pub(super) struct SentMayReport {
    pub(super) can: bool,
    pub(super) repo: &'static str,
    pub(super) private: bool,
}

/// A debug output filed as an issue.
#[derive(Serialize)]
pub(super) struct SentReported {
    pub(super) url: String,
    pub(super) number: u64,
    pub(super) repo: &'static str,
    pub(super) private: bool,
}

/// A release prepared or released.
#[derive(Serialize)]
pub(super) struct SentStepped {
    pub(super) ok: bool,
    pub(super) said: String,
    pub(super) version: String,
    pub(super) pull: SentBump,
}

/// A plan applied.
#[derive(Serialize)]
pub(super) struct SentApplied {
    pub(super) ok: bool,
    pub(super) said: String,
    pub(super) moved: usize,
}

/// A unit moved.
#[derive(Serialize)]
pub(super) struct SentPlaced {
    pub(super) ok: bool,
    pub(super) said: String,
}

/// A point added to a ticket's text.
#[derive(Serialize)]
pub(super) struct SentAdded {
    pub(super) ok: bool,
    pub(super) url: String,
}

/// A ticket's text changed.
#[derive(Serialize)]
pub(super) struct SentChanged {
    pub(super) number: u64,
    pub(super) changed: bool,
}

/// A comment posted.
#[derive(Serialize)]
pub(super) struct SentUrl {
    pub(super) url: String,
}

/// A ticket filed, its sub-tickets, its epic and its release.
#[derive(Serialize)]
pub(super) struct SentFiled {
    pub(super) number: u64,
    pub(super) url: String,
    pub(super) subs: Vec<SentIssue>,
    pub(super) epic: Option<u64>,
    pub(super) release: SentRelease,
}

#[derive(Serialize)]
pub(super) struct SentIssue {
    pub(super) number: u64,
    pub(super) url: String,
}

#[derive(Serialize)]
pub(super) struct SentRelease {
    pub(super) slot: &'static str,
    pub(super) title: &'static str,
}

/// A field of an act's body as industry reads it: left out, of the type it
/// takes, null, or anything else.
#[derive(Default, Deserialize)]
#[serde(untagged)]
pub(super) enum Came<T> {
    #[default]
    #[serde(skip)]
    Missing,
    Is(T),
    Null(()),
    Other(IgnoredAny),
}

impl<T> Came<T> {
    pub(super) fn is(&self) -> Option<&T> {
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
    pub(super) fn none(&self) -> bool {
        matches!(self, Came::Missing | Came::Null(()))
    }
}

/// What industry's act reads a body as, from its `kind` and whether it
/// says who it is `by`: an answer is `{issue, choice, by}` (D26), and may
/// say its kind; any other press says it, and so does a close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Acted<'a> {
    Press(PressKind),
    Close,
    /// A kind that is neither, as it came; empty when none is said.
    Other(&'a str),
}

impl<'a> Acted<'a> {
    pub(super) fn of(kind: Option<&'a str>, by: bool) -> Acted<'a> {
        match kind {
            Some(Close::WORD) => Acted::Close,
            Some(k) => PressKind::of(k).map_or(Acted::Other(k), Acted::Press),
            None if by => Acted::Press(PressKind::Answer),
            None => Acted::Other(""),
        }
    }

    /// The press, when it is one.
    pub(super) fn press(self) -> Option<PressKind> {
        match self {
            Acted::Press(k) => Some(k),
            Acted::Close | Acted::Other(_) => None,
        }
    }

    pub(super) fn word(self) -> &'a str {
        match self {
            Acted::Press(k) => k.word(),
            Acted::Close => Close::WORD,
            Acted::Other(w) => w,
        }
    }
}

/// A press or a close on a ticket: both go to industry as one act.
pub(super) enum Act<'a> {
    Press(&'a Press),
    Close(&'a Close),
}

/// What an `AsCame` holds, read as `T`, the type the stand-in acts on.
/// Obeya keeps only JSON of its own making this way, so what does not read
/// says there was nothing to act on. The stand-in reads a pass-on the way
/// industry would, and this is the one place the fixture names a wire
/// value for one.
pub(super) fn wire<T: serde::de::DeserializeOwned>(v: &obeya_core::asks::AsCame) -> Option<T> {
    serde_json::from_value(serde_json::to_value(v).ok()?).ok()
}

/// What industry's act reads of a press's or a close's body.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct ActBody {
    pub(super) kind: Came<String>,
    pub(super) by: Came<String>,
    pub(super) issue: Came<u64>,
    pub(super) choice: Came<String>,
    pub(super) text: Came<String>,
    pub(super) reason: Came<String>,
    pub(super) note: Came<String>,
    pub(super) of: Came<u64>,
}

impl ActBody {
    /// The body of `act` on ticket `n`, as the adapter writes it.
    pub(super) fn of(n: u64, act: &Act<'_>) -> ActBody {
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

    pub(super) fn acted(&self) -> Acted<'_> {
        Acted::of(self.kind.is().map(String::as_str), self.by.said())
    }
}

/// The one repository a debug output is filed in, as industry names it.
pub(super) const REPORT_REPO: &str = "tehas-app/tehas-obeya";

/// The plugin skills the sample factory serves (D14): none, the sample
/// plugin, or an industry that cannot read them, which answers 503.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Plugins {
    #[default]
    None,
    Sample,
    Down,
}

/// The sample plugin's skills, as industry serves them: the prototype's
/// "Spec interview".
pub(super) fn sample_skills() -> SentSkills {
    let skill = |id: &'static str, about: &'static str, text: &'static str| SentSkill {
        plugin: "specs",
        label: "Spec interview",
        commit: "0123456789abcdef0123456789abcdef01234567",
        id,
        about,
        chats: [Skills::CHAT],
        text,
        sha256: obeya_core::digest::hex(&obeya_core::digest::sha256(text.as_bytes())),
    };
    SentSkills {
        api: Skills::API,
        chat: Skills::CHAT,
        skills: vec![
            skill(
                "grill",
                "Interview the person until the ticket has no open decision",
                "## Interview until nothing is assumed\n\nAsk one question at a time, with your recommended answer first.\n",
            ),
            skill(
                "spec",
                "Write the agreed ticket as a specification",
                "## Write the ticket as a specification\n\nProblem, solution, who it is for, decisions, out of scope, acceptance criteria.\n",
            ),
        ],
    }
}

/// What the sample helper adds to a draft's words in a turn the sample
/// plugin shapes: a link, which the page shows as text.
pub(super) const SHAPED_SAID: &str =
    " It is written as a specification, as [the spec guide](https://example.org/spec-guide) asks.";

/// How industry says a closing after "closed": "as completed", "as not
/// planned", "as a duplicate of #m".
pub(super) fn industry_how(reason: &str, of: Option<u64>) -> String {
    match (reason, of) {
        ("duplicate", Some(m)) => format!("as a duplicate of #{m}"),
        ("not_planned", _) => "as not planned".to_owned(),
        _ => "as completed".to_owned(),
    }
}

/// The sample's ticket on hold, and why.
pub(super) const HELD: (u64, &str) = (450, "Waits on the export format");

/// Industry's refusal of a plan or a refine on a held ticket.
pub(super) const HELD_REFUSED: &str = "It is on hold. Lift the hold first.";

/// Industry's refusal of a press on a ticket of a factory kept by labels
/// alone (D25), as its `ticket_chat::LABELS_ONLY` says it.
pub(super) const LABELS_ONLY: &str =
    "This factory's tickets are kept on GitHub alone. Change it there.";

/// A logbook entry with nothing but its id, time, author, kind, text and
/// address.
pub(super) fn entry(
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
pub(super) fn rule(
    kind: PressKind,
    text: &'static str,
    enabled: bool,
    why: Option<&str>,
) -> SentAction {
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
pub(super) const STAGES: [(&'static str, &'static str); 6] = [
    ("idea", "Idea"),
    ("line", "In line"),
    ("plan", "Blueprint"),
    ("prod", "Production"),
    ("review", "Review"),
    ("ship", "Shipped"),
];

/// The six stages of a ticket's progress, each with its mark and its fact.
pub(super) fn stages(marks: [&'static str; 6], facts: [&str; 6]) -> Vec<SentStage> {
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
