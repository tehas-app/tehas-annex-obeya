//! Industry's answers to Obeya, as types (spec section 7). Each route Obeya
//! calls has its answer here, with every field Obeya reads required, so an
//! answer industry renames or drops a field of fails to parse and is shown
//! as unreadable, never guessed. Fields Obeya does not read are left out;
//! industry may add fields freely.
//!
//! The samples in `tests/industry-samples/` are industry's own answers, made
//! by its tests; Obeya's tests parse every one of them through these types.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::asks::Choice;
use crate::decide::blueprint::Pressed;
use crate::decide::frozen::Progress;
use crate::decide::releases::Slot;
use crate::outcomes::Fail;

/// A field that must be there, null or not: serde would read a missing
/// `Option` as None, which would take a renamed field for an empty one.
fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d)
}

/// `value` read as `T`, or None: what cannot be read is unreadable.
pub fn read<T: DeserializeOwned>(value: &Value) -> Option<T> {
    T::deserialize(value).ok()
}

/// Any refusal: industry's sentence, which says why.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Refused {
    pub error: String,
}

/// N1 `POST /obeya/take`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Taken {
    pub session: String,
}

/// N1 `GET /obeya/who`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Me {
    pub login: String,
}

/// N1 `GET /obeya/who?factory=<f>`: what the person may do there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Standing {
    pub login: String,
    pub can_read: bool,
    pub can_file: bool,
    pub visibility: String,
    pub allowed: bool,
}

/// N1 `POST /obeya/signout`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SignedOut {
    pub signed_out: bool,
}

/// N2 `GET /obeya/serves`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Serves {
    pub factories: Vec<String>,
}

/// N3 `GET /obeya/f/<f>/tickets`. Before the first sync the list is empty
/// and `generatedAt` is null.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tickets {
    pub factory: String,
    pub managed: bool,
    #[serde(deserialize_with = "present")]
    pub generated_at: Option<String>,
    pub tickets: Vec<Row>,
    /// Industry writes this key in snake case, as R1 does.
    #[serde(default, rename = "left_out")]
    pub left_out: Vec<LeftOut>,
}

/// A ticket industry left out of an answer, as it could not read it: its
/// number, and `why` in industry's short words, in the answers' top-level
/// `left_out` (a row's own `unread` is reserved, not read). Absent is
/// none; a list or an entry that does not read makes the answer unreadable,
/// never one with fewer tickets (rule 4). A listed ticket is never a row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    pub issue: u64,
    /// In Obeya's words as it is read, so the tracker is never named.
    #[serde(deserialize_with = "plain_sentence")]
    pub why: String,
}

fn plain_sentence<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(crate::plain::sentence(&String::deserialize(d)?))
}

/// One open ticket in N3.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub issue: u64,
    pub title: String,
    #[serde(deserialize_with = "present")]
    pub url: Option<String>,
    #[serde(deserialize_with = "present")]
    pub author: Option<String>,
    pub state: RowState,
    #[serde(deserialize_with = "present")]
    pub hold: Option<Hold>,
    /// The epic it is a part of, and which part.
    #[serde(deserialize_with = "present")]
    pub epic: Option<PartOf>,
    pub is_epic: bool,
    pub parts: Vec<u64>,
    /// The version of its milestone, `X.Y.Z`; null when it has none.
    #[serde(deserialize_with = "present")]
    pub release: Option<String>,
    pub labels: Vec<String>,
    /// Its open pull requests: those read, when `changes_unread`.
    pub pulls: Vec<u64>,
    /// Reserved by industry for 2.2 (its contract, "Reserved for a later
    /// 2.x release"), read now: the row's other fields are last known, not
    /// current. Absent is false; one that is not a boolean fails the answer.
    #[serde(default)]
    pub unread: bool,
    /// Reserved as `unread` is: `pulls` is not the whole list.
    #[serde(default, rename = "changes_unread")]
    pub changes_unread: bool,
    pub urgent: bool,
    pub pinned: bool,
    pub asked: bool,
    /// The preview of its pull request, as the factory reports it (A22).
    /// Always there; null is none. One that is there and does not read is
    /// `Fail::Unreadable` with the row (A6, OB-46): the list says it could
    /// not be read, and no link to try a change is guessed.
    #[serde(deserialize_with = "present")]
    pub preview: Option<Preview>,
}

/// The preview of a ticket's pull request, in N3 and N6: the factory's own
/// word for its state, and its address while it serves.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Preview {
    #[serde(deserialize_with = "present")]
    pub url: Option<String>,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RowState {
    pub kind: String,
    pub says: String,
    /// A plugin's phase label, `tehas:p-<name>`, with the kind `phase`
    /// (D32). Absent for every other kind.
    #[serde(default)]
    pub phase: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Hold {
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct PartOf {
    pub epic: u64,
    pub part: u64,
}

/// A unit of the releases: a loose ticket or an epic whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    Issue(u64),
    Epic(u64),
}

/// `{"issue": n}` or `{"epic": n}`: exactly one of the two, a number. Any
/// other key is one a later 2.x added and is left unread, as everywhere in
/// industry's answers; neither or both does not read.
impl<'de> Deserialize<'de> for Pin {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Either {
            issue: Option<u64>,
            epic: Option<u64>,
        }
        match Either::deserialize(d)? {
            Either {
                issue: Some(n),
                epic: None,
            } => Ok(Pin::Issue(n)),
            Either {
                issue: None,
                epic: Some(n),
            } => Ok(Pin::Epic(n)),
            _ => Err(serde::de::Error::custom(
                "a pin names exactly one of issue or epic",
            )),
        }
    }
}

/// R1 `GET /obeya/f/<f>/releases`: the board, or why it is not there yet.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum ReleasesAnswer {
    Board(Releases),
    Unread(Refused),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Releases {
    pub slots: Vec<BoardSlot>,
    pub basis: String,
    #[serde(default)]
    pub left_out: Vec<LeftOut>,
}

/// A release slot as industry's answer names it: one a person plans with,
/// or a word Obeya does not know, kept as it came and planned with never.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum SlotWord {
    Plan(Slot),
    Other(String),
}

impl SlotWord {
    /// The slot a person plans with, if it is one.
    pub fn plan(&self) -> Option<Slot> {
        match self {
            SlotWord::Plan(s) => Some(*s),
            SlotWord::Other(_) => None,
        }
    }
}

impl From<String> for SlotWord {
    fn from(word: String) -> SlotWord {
        Slot::of(&word).map_or(SlotWord::Other(word), SlotWord::Plan)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BoardSlot {
    /// `current` (the latest release's minor, which takes patches), `next`
    /// (the minor worked toward) or `backlog`. Current's number, title and
    /// version are null before the first release.
    pub slot: SlotWord,
    #[serde(deserialize_with = "present")]
    pub number: Option<u64>,
    #[serde(deserialize_with = "present")]
    pub title: Option<String>,
    #[serde(deserialize_with = "present")]
    pub version: Option<String>,
    pub open: u64,
    #[serde(deserialize_with = "present")]
    pub cap: Option<u64>,
    pub units: Vec<Unit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Unit {
    pub pin: Pin,
    pub title: String,
    pub fixed: bool,
    pub frozen: bool,
    pub urgent: bool,
    pub pinned: bool,
    pub tickets: Vec<BoardTicket>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BoardTicket {
    pub issue: u64,
    pub title: String,
    /// `open`, `review`, `underway` or `finished`.
    pub stage: String,
    pub urgent: bool,
    pub chosen: bool,
    /// Reserved as a row's `unread` is (Row): last known, not current.
    #[serde(default)]
    pub unread: bool,
}

/// R2 `POST /obeya/f/<f>/releases/plan`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Planned {
    pub plan: Plan,
    pub moved: u64,
    pub urgent: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Plan {
    pub board: PlanBoard,
    pub moves: Vec<Move>,
    pub basis: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PlanBoard {
    pub current: Vec<PlanUnit>,
    pub next: Vec<PlanUnit>,
    pub backlog: Vec<PlanUnit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PlanUnit {
    pub pin: Pin,
    pub tickets: Vec<PlanTicket>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PlanTicket {
    pub issue: u64,
    pub stage: String,
    pub urgent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Move {
    pub pin: Pin,
    pub from: String,
    pub to: String,
    pub tickets: u64,
    pub urgent: bool,
}

/// R3 `POST /obeya/f/<f>/releases/apply`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Applied {
    pub ok: bool,
    pub said: String,
    pub moved: u64,
}

/// R4 `POST /obeya/f/<f>/releases/move`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Placed {
    pub ok: bool,
    pub said: String,
}

/// R1's `release` (tehas-industry#1504): the minor and the patch release a
/// person may make, each in two presses, prepare and release. Industry 2.0
/// always sends it or refuses; `plain_presses` says what an answer without
/// it means.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Offers {
    pub minor: Offer,
    pub patch: Offer,
}

/// One kind of release as industry offers it. Every key is always there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Offer {
    /// What the press makes, `X.Y.Z`; null when there is none to make.
    #[serde(deserialize_with = "present")]
    pub version: Option<String>,
    pub state: OfferState,
    pub prepare: Can,
    pub release: Can,
    /// The version bump's pull request while prepared.
    #[serde(deserialize_with = "present")]
    pub pull: Option<PullRef>,
    pub changes: Vec<ReleaseChange>,
    #[serde(deserialize_with = "present")]
    pub notes: Option<String>,
    /// The version bump's preview, as the factory reports it.
    #[serde(deserialize_with = "present")]
    pub uat: Option<Preview>,
    /// Whether it rolls forward on its own (tehas-industry#1512, D13).
    /// Always there; null is none. One that is there and does not read is
    /// `Fail::Unreadable` with the answer (A6, OB-46): the page says the
    /// presses cannot be read, never that they roll or do not. What does
    /// read but does not hang together is `plain_presses`' to leave out.
    #[serde(deserialize_with = "present")]
    pub roll: Option<Roll>,
}

/// Where a release stands on rolling forward on its own: the factory's
/// setting, the state, when that state was reached as far as industry
/// knows, why it waits, in industry's words, and whether it prepared the
/// bump itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Roll {
    pub mode: RollMode,
    pub state: RollState,
    #[serde(deserialize_with = "present")]
    pub at: Option<String>,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
    /// Whether the roll prepared the pending bump, not a person. Industry
    /// 2.0 sends it on every roll; a roll without it does not read.
    pub auto: bool,
}

/// `[release] roll`: off, or a finished release's bump prepared on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RollMode {
    Off,
    Prepare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RollState {
    /// It does not roll on its own.
    Off,
    /// Something keeps it back, which `why` says.
    Waiting,
    /// Done: the next pass prepares it.
    Due,
    /// Its bump is open, waiting on its checks or a person's Release press.
    Prepared,
}

impl Roll {
    /// Whether it hangs together: only a factory that rolls has a state
    /// other than off, and one that waits says why.
    fn sound(&self) -> bool {
        (self.state == RollState::Off || self.mode == RollMode::Prepare)
            && (self.state != RollState::Waiting || self.why.is_some())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OfferState {
    None,
    Prepared,
}

/// Whether a press can be made now, and why not.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Can {
    pub can: bool,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PullRef {
    pub number: u64,
    pub url: String,
}

/// A line of a prepared release's changelog.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReleaseChange {
    pub issue: u64,
    pub title: String,
    pub kind: ChangeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Bug,
    Chore,
    Feature,
    Other,
}

impl Offers {
    /// Whether the offers hang together: a prepared release names its
    /// version bump, and a press that cannot be made says why.
    pub fn sound(&self) -> bool {
        [&self.minor, &self.patch].iter().all(|o| {
            (o.state == OfferState::None || o.pull.is_some())
                && [&o.prepare, &o.release]
                    .iter()
                    .all(|c| c.can || c.why.is_some())
        })
    }
}

/// R5 `POST /obeya/f/<f>/releases/prepare` and R6 `.../releases/release`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReleasePressed {
    pub ok: bool,
    pub said: String,
    pub version: String,
    pub pull: PullRef,
}

/// N6 `GET /obeya/f/<f>/ticket/<n>`, and N7 act's answer: the ticket page's
/// view with Obeya's parts. Only what Obeya reads is named.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct View {
    pub issue: u64,
    pub title: String,
    #[serde(deserialize_with = "present")]
    pub url: Option<String>,
    pub state: ViewState,
    #[serde(deserialize_with = "present")]
    pub lock: Option<String>,
    #[serde(deserialize_with = "present")]
    pub question: Option<Question>,
    pub actions: Vec<Action>,
    pub logbook: Vec<Entry>,
    pub text: String,
    pub walk: Walk,
    pub millwright: Millwright,
    /// The press the factory has not acted on yet (D16), null when none
    /// waits. Always there; one that is there and does not read is
    /// `Fail::Unreadable` with the view (A6, OB-46): the view is shown as
    /// unreadable, never a press offered again that may already be sent.
    #[serde(deserialize_with = "present")]
    pub pending: Option<Pending>,
    /// Industry could not read the pull requests that close the ticket, so
    /// it sends none: the page says they cannot be read, never that there
    /// are none. Absent is false; one that is not a boolean fails the view,
    /// as any other field does.
    #[serde(default)]
    pub changes_unread: bool,
}

impl View {
    /// The press that waits for the factory, with an answer's word read
    /// back as the label the question shows for it (D26). One whose kind
    /// names no press is none, as a pending that does not read is.
    pub fn waiting(&self) -> Option<crate::decide::presses::Waiting<'_>> {
        let p = self.pending.as_ref()?;
        let kind = crate::asks::PressKind::of(&p.kind)?;
        let label = p
            .choice
            .as_deref()
            .and_then(|w| self.question.as_ref()?.label_of(w));
        Some(crate::decide::presses::Waiting {
            kind,
            label,
            stale: p.stale,
        })
    }
}

/// A press the factory acts on at its next look, kept by industry until it
/// has (D16): its kind, an answer's word (D26), who pressed and when, and
/// whether it has waited long enough to be pressed again.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Pending {
    pub kind: String,
    #[serde(deserialize_with = "present")]
    pub choice: Option<String>,
    pub by: String,
    pub at: i64,
    pub stale: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ViewState {
    pub kind: String,
    pub says: String,
    /// A plugin's phase label, `tehas:p-<name>`, with the kind `phase`
    /// (D32). Absent for every other kind.
    #[serde(default)]
    pub phase: Option<String>,
}

impl ViewState {
    /// Obeya's kind for this state: a plugin's phase by its label (D32).
    pub fn obeya_kind(&self) -> String {
        crate::decide::state::kind_of(&self.kind, self.phase.as_deref())
    }

    /// The stage's name as a person reads it: "audit-review" for the phase
    /// `tehas:p-audit-review`, "phase" for a phase with no readable label.
    pub fn stage_name(&self) -> String {
        crate::decide::state::stage_name(&self.obeya_kind()).into_owned()
    }

    /// Whether the ticket's own work is under way (planned, built, or in a
    /// plugin's phase), which freezes it. Its epic's work is the list's.
    pub fn own_frozen(&self) -> bool {
        crate::decide::state::own_frozen(&self.obeya_kind())
    }
}

/// The question a ticket waits on (D26): each answer it offers, the words
/// a person sees and the word an answer sends, in the factory's order, and
/// why none may be sent now, if so.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Question {
    pub answers: Vec<Offered>,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
}

/// One answer a question offers: its label, and the word it sends.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Offered {
    pub label: String,
    pub choice: String,
}

impl Question {
    /// The answers that may be sent: those whose word Obeya can send. A
    /// label without such a word is not offered.
    pub fn offered(&self) -> impl Iterator<Item = (&str, Choice)> {
        self.answers
            .iter()
            .filter_map(|a| Some((a.label.as_str(), Choice::of(&a.choice)?)))
    }

    /// The word the answer labelled `label` sends, if one is offered.
    pub fn choice_of(&self, label: &str) -> Option<Choice> {
        self.offered().find(|(l, _)| *l == label).map(|(_, c)| c)
    }

    /// The label of the answer that sends `word`, if one is offered.
    pub fn label_of(&self, word: &str) -> Option<&str> {
        self.offered()
            .find(|(_, c)| c.word() == word)
            .map(|(l, _)| l)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Action {
    pub kind: String,
    pub enabled: bool,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Entry {
    #[serde(deserialize_with = "present")]
    pub who: Option<String>,
    /// Industry's word, kept as it came: a kind Obeya does not name is a
    /// comment's own, and reads as one. The words Obeya names are
    /// [`EntryKind`]'s.
    pub kind: String,
    pub text: String,
}

/// The logbook entry kinds Obeya names: a ticket opened, closed or
/// reopened, and the factory's question. The page compares them in
/// obeya-text.js alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Opened,
    Closed,
    Reopened,
    Question,
}

impl EntryKind {
    pub fn word(self) -> &'static str {
        match self {
            EntryKind::Opened => "opened",
            EntryKind::Closed => "closed",
            EntryKind::Reopened => "reopened",
            EntryKind::Question => "question",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Walk {
    pub may_withdraw: bool,
    pub may_change: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Millwright {
    #[serde(deserialize_with = "present")]
    pub ask: Option<AskOpen>,
    pub acts: Vec<Act>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Ask {
    pub question: String,
    pub options: Vec<String>,
}

/// The ticket view's open ask, with whether this person's comment would be
/// taken as the answer (B10): only then are its options offered.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskOpen {
    pub question: String,
    pub options: Vec<String>,
    pub answers: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Act {
    pub what: String,
    #[serde(deserialize_with = "present")]
    pub at: Option<i64>,
}

/// N7 `POST /obeya/f/<f>/ticket/<n>/comment`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Commented {
    pub url: String,
}

/// N7 `POST /obeya/f/<f>/ticket/<n>/text`: a point added to the ticket's
/// text, as the person.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TextAdded {
    pub ok: bool,
    pub url: String,
}

/// `POST /obeya/f/<f>/ticket/<n>/change`: the ticket's title and text
/// changed, as the person.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Changed {
    pub number: u64,
    pub changed: bool,
}

/// N7 comment's 409 where the millwright waits on an answer.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct AskWaits {
    pub error: String,
    pub ask: Ask,
}

/// N13 `POST /obeya/f/<f>/file`. Sub-tickets filed into an epic join it
/// with no parent: then `number` and `url` are the epic's.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Filed {
    pub number: u64,
    pub url: String,
    pub subs: Vec<FiledSub>,
    /// The epic it was filed into; null for none, never left out.
    #[serde(deserialize_with = "present")]
    pub epic: Option<u64>,
    pub release: FiledRelease,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct FiledSub {
    pub number: u64,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct FiledRelease {
    /// None when the release is not one of the three a person plans with.
    #[serde(deserialize_with = "present")]
    pub slot: Option<SlotWord>,
    pub title: String,
}

/// The events of N9 `GET /obeya/f/<f>/events` Obeya acts on. Any other is
/// passed over.
pub const HINTS: [&str; 7] = [
    "queue",
    "tickets",
    "releases",
    "ticket",
    "chat",
    "refill",
    "signed_out",
];

/// The factory's events: the names of tehas api/events.txt, in its order,
/// as the kit's events.js lists them in `names`. Industry's stream carries
/// each as its envelope (industry#1608). Obeya passes it on to the person's
/// pages as it came, and the page hands it to the kit's `raise`, which
/// checks it. A test holds this list equal to the kit's.
pub const FACTORY_EVENTS: [&str; 9] = [
    "cycle.started",
    "cycle.parked",
    "question.asked",
    "cycle.ended",
    "change.offered",
    "factory.limit-changed",
    "ticket.acted",
    "ticket.closed",
    "change.merged",
];

/// A `ticket` or `chat` hint: the ticket it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct TicketHint {
    pub issue: u64,
}

/// A `refill` hint: the milestones pass filled the next release, by its
/// title, from the backlog with these tickets.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RefillHint {
    pub release: String,
    pub tickets: Vec<u64>,
}

/// `GET /obeya/f/<f>/skills`: the plugin skills the factory's people granted
/// for Obeya's chat, in order. An empty list for a factory without plugins.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Skills {
    pub api: u64,
    pub chat: String,
    pub skills: Vec<Skill>,
}

/// One plugin skill: instruction text, named by its plugin and pin.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Skill {
    pub plugin: String,
    pub label: String,
    pub commit: String,
    pub id: String,
    pub chats: Vec<String>,
    pub text: String,
    pub sha256: String,
}

/// A JSON field or document in the order it came, read and written by
/// name: what an industry event holds beyond its named fields, and what a
/// debug event holds. Values stay inside it: a reader never takes one, and
/// what a writer puts back keeps the place it came from, so the JSON the
/// debug output writes is the bytes the answer was. Obeya's Rust reads the
/// named fields beside it, never through here.
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    val: Value,
}

impl Default for Fields {
    fn default() -> Fields {
        Fields {
            val: Value::Object(Default::default()),
        }
    }
}

impl Fields {
    /// The text under `name`, when the field is there and a string.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.val.get(name).and_then(Value::as_str)
    }

    /// The field under `name` as the debug output says it: a string as it
    /// is, none or missing as "none", anything else as its JSON.
    pub fn plain(&self, name: &str) -> String {
        self.at(name).plain_it()
    }

    /// This field itself, in the same words: a string as it is, null as
    /// "none", anything else as its JSON.
    pub fn plain_it(&self) -> String {
        match &self.val {
            Value::Null => "none".to_owned(),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }

    /// Whether `name` is there and not null.
    pub fn present(&self, name: &str) -> bool {
        self.val.get(name).is_some_and(|v| !v.is_null())
    }

    /// Whether `name` is the JSON `true`.
    pub fn truthy(&self, name: &str) -> bool {
        self.val.get(name) == Some(&Value::Bool(true))
    }

    /// Whether `name` holds an object.
    pub fn is_object(&self, name: &str) -> bool {
        self.val.get(name).is_some_and(Value::is_object)
    }

    /// The field under `name`, when it is there.
    pub fn get(&self, name: &str) -> Option<Fields> {
        self.val.get(name).cloned().map(|val| Fields { val })
    }

    /// The items of this field itself, when it is an array.
    pub fn items(&self) -> Option<Vec<Fields>> {
        self.val
            .as_array()
            .map(|a| a.iter().cloned().map(|val| Fields { val }).collect())
    }

    /// The items of `name`, when it is an array.
    pub fn array(&self, name: &str) -> Option<Vec<Fields>> {
        self.val
            .get(name)
            .and_then(Value::as_array)
            .map(|a| a.iter().cloned().map(|val| Fields { val }).collect())
    }

    /// `name` as JSON text, `null` when it is not there: as the debug
    /// output has always printed a value it did not name.
    pub fn json_of(&self, name: &str) -> String {
        self.get(name)
            .map_or_else(|| "null".to_owned(), |v| v.json())
    }

    /// `name` becomes `value`: in place when it was there, last when it
    /// was not, as a set of fields writes.
    pub fn set(&mut self, name: &str, value: &impl Serialize) {
        let written = serde_json::to_value(value).unwrap_or(Value::Null);
        if !self.val.is_object() {
            self.val = Value::Object(Default::default());
        }
        if let Value::Object(map) = &mut self.val {
            map.insert(name.to_owned(), written);
        }
    }

    /// The fields of `other`, in their order: one that was there keeps its
    /// place and takes the new value, a new one comes last.
    pub fn extend(&mut self, other: &Fields) {
        let Value::Object(theirs) = &other.val else {
            return;
        };
        if !self.val.is_object() {
            self.val = Value::Object(Default::default());
        }
        if let Value::Object(mine) = &mut self.val {
            for (k, v) in theirs {
                mine.insert(k.clone(), v.clone());
            }
        }
    }

    /// These fields out of it.
    pub fn drop_keys(&mut self, names: &[&str]) {
        if let Value::Object(map) = &mut self.val {
            for k in names {
                map.remove(*k);
            }
        }
    }

    /// This field as JSON: the bytes the debug output writes.
    pub fn json(&self) -> String {
        self.val.to_string()
    }

    /// A field holding `null`, as a key missing from an answer reads.
    pub fn null() -> Fields {
        Fields { val: Value::Null }
    }

    /// Whether this field itself is an object.
    pub fn is_object_it(&self) -> bool {
        self.val.is_object()
    }

    /// The `i`-th item of this array, `null` when it is not there.
    pub fn item(&self, i: usize) -> Fields {
        Fields {
            val: self.val.get(i).cloned().unwrap_or(Value::Null),
        }
    }

    /// The field under `name`, `null` when it is not there: a key the
    /// reader does not name holds null, as it did under the brackets.
    pub fn at(&self, name: &str) -> Fields {
        Fields {
            val: self.val.get(name).cloned().unwrap_or(Value::Null),
        }
    }

    /// The field under `name` read as `T`, or None: the typed twin of a
    /// field the answer names.
    pub fn read_as<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        self.val.get(name).and_then(read)
    }

    /// `inner` of the object under `name`, when both are there: the value
    /// keeps its place, as it did under the two keys.
    pub fn set_in(&mut self, name: &str, inner: &str, value: &impl Serialize) {
        let written = serde_json::to_value(value).unwrap_or(Value::Null);
        if let Some(Value::Object(outer)) = self.val.get_mut(name) {
            outer.insert(inner.to_owned(), written);
        }
    }

    /// The fields of a JSON text. Text that is not an object holds none,
    /// as an answer that cannot be read holds none.
    pub fn parse(text: &str) -> Fields {
        match serde_json::from_str(text) {
            Ok(val @ Value::Object(_)) => Fields { val },
            _ => Fields::default(),
        }
    }

    /// Every string in it masked by `mask_text`, and the value of a field
    /// whose name `names` calls a secret hidden whole, with `hidden` in
    /// its place, when it is a string, number or boolean: the rules the
    /// debug output has always kept, the field names left as they are.
    pub fn mask(
        &mut self,
        names: &dyn Fn(&str) -> bool,
        hidden: &str,
        mask_text: &dyn Fn(&str) -> String,
    ) {
        Marker { v: &mut self.val }.keep(names, hidden, mask_text);
    }
}

/// A field of a document, one place deep at a time, while it is masked.
struct Marker<'a> {
    v: &'a mut Value,
}

impl Marker<'_> {
    /// The rules the debug output has always kept, at every depth: every
    /// string masked, the value of a field whose name `names` calls a
    /// secret hidden whole with `hidden` when it is a string, number or
    /// boolean, and its place otherwise gone deeper into.
    fn keep(self, names: &dyn Fn(&str) -> bool, hidden: &str, mask_text: &dyn Fn(&str) -> String) {
        match self.v {
            Value::String(s) => *s = mask_text(s),
            Value::Array(items) => {
                for it in items {
                    Marker { v: it }.keep(names, hidden, mask_text);
                }
            }
            Value::Object(fields) => {
                for (k, f) in fields.iter_mut() {
                    if names(k) && matches!(f, Value::String(_) | Value::Number(_) | Value::Bool(_))
                    {
                        *f = Value::String(hidden.to_owned());
                    } else {
                        Marker { v: f }.keep(names, hidden, mask_text);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Serialize for Fields {
    fn serialize<S: serde::ser::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.val.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Value::deserialize(deserializer).map(|val| Fields { val })
    }
}

/// `GET /obeya/f/<f>/ticket/<n>/debug` (D17): a ticket's flow, verbatim,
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

/// One event of a ticket's flow: when, to the second in UTC, who (none for
/// the factory), what kind, and the rest as industry gave it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FlowEvent {
    pub at: String,
    #[serde(deserialize_with = "present")]
    pub who: Option<String>,
    pub kind: String,
    #[serde(flatten)]
    rest: Fields,
}

impl FlowEvent {
    /// The fields beyond the named ones, as industry gave them.
    pub fn rest(&self) -> &Fields {
        &self.rest
    }
}

/// `GET /obeya/f/<f>/report`: whether the person may file a debug output in
/// industry's one repository for it, and whether that is private. What the
/// person cannot see is private.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ReportCan {
    pub can: bool,
    pub repo: String,
    pub private: bool,
}

/// `POST /obeya/f/<f>/report`: the issue filed, as the person.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Reported {
    pub url: String,
    pub number: u64,
    pub repo: String,
    pub private: bool,
}

// ------------------------------------------------- answers at the port

/// Industry's JSON of an answer as it came, for the page and the helper to
/// be shown. Obeya's Rust reads the typed twin beside it and the fields
/// within it by name. Its edits are the ones Obeya makes before showing it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Verbatim {
    doc: Fields,
}

impl Verbatim {
    /// The document in `bytes`, industry's JSON. Bytes that are not JSON
    /// are `Fail::Unreadable`: never read as an empty answer.
    pub fn parse(bytes: &[u8]) -> Result<Verbatim, Fail> {
        serde_json::from_slice(bytes)
            .map(|doc| Verbatim { doc })
            .map_err(|_| Fail::Unreadable)
    }

    /// The body of a no as Obeya writes it: industry's sentence, when there
    /// is one, or nothing. Only a no carries a body Obeya wrote: a yes that
    /// cannot be read is `Fail::Unreadable`.
    pub fn of_no(said: Option<&str>) -> Verbatim {
        let doc = match said {
            Some(s) => serde_json::json!({ "error": s }),
            None => Value::Object(Default::default()),
        };
        Verbatim {
            doc: Fields { val: doc },
        }
    }

    /// The document read as `T`, or None.
    pub fn read<T: DeserializeOwned>(&self) -> Option<T> {
        read(&self.doc.val)
    }

    /// Industry's own sentence in it, when it gave one.
    pub fn said(&self) -> Option<&str> {
        self.doc.val["error"].as_str()
    }

    /// The sentences of a ticket view that are industry's (N6, N7 act),
    /// in Obeya's words: what the state says, the lock, why a press is
    /// greyed out, why a question cannot be answered, what it waits on. A
    /// person's words, as the logbook, the ticket's text and a hold's
    /// reason, are never changed.
    pub fn plain_view(&mut self) {
        use crate::decide::state::{PHASE_PREFIX, is_held};
        use crate::plain::{sentence, unlabelled};
        // An optional sentence at `v[key]`, in Obeya's words.
        let at = |v: &mut Value, key: &str| {
            if let Some(s) = v.get(key).and_then(Value::as_str) {
                let plain = sentence(s);
                v[key] = Value::from(plain);
            }
        };
        let v = &mut self.doc.val;
        // The state's kind read as text: one that does not read decides
        // nothing, and its sentence is left as industry sent it.
        if let Some(state) = v.get_mut("state").filter(|s| {
            s.get("kind")
                .and_then(Value::as_str)
                .is_some_and(|k| !is_held(k))
        }) {
            at(state, "says");
        }
        at(v, "lock");
        if let Some(q) = v.get_mut("question").filter(|q| q.is_object()) {
            at(q, "why");
        }
        if let Some(w) = v.get_mut("waits").filter(|w| w.is_object()) {
            at(w, "text");
        }
        if let Some(list) = v.get_mut("actions").and_then(Value::as_array_mut) {
            for a in list {
                at(a, "why");
            }
        }
        // The progress line's facts name a plugin's phase by its label.
        let unlabel = |text: Option<&mut Value>| {
            if let Some(text) = text
                && let Some(t) = text.as_str().filter(|t| t.contains(PHASE_PREFIX))
            {
                *text = Value::from(unlabelled(t));
            }
        };
        let Some(p) = v.get_mut("progress") else {
            return;
        };
        if let Some(list) = p.get_mut("stages").and_then(Value::as_array_mut) {
            for s in list {
                unlabel(s.get_mut("fact").and_then(|f| f.get_mut("text")));
            }
        }
        let rows = p.get_mut("detail").and_then(|d| d.get_mut("rows"));
        for r in rows.and_then(Value::as_array_mut).into_iter().flatten() {
            for c in r.as_array_mut().into_iter().flatten() {
                unlabel(c.get_mut("text"));
            }
        }
    }

    /// An answer's `said` and `error`, in Obeya's words.
    pub fn plain_answer(&mut self) {
        let v = &mut self.doc.val;
        if v.is_object() {
            for key in ["said", "error"] {
                if let Some(s) = v.get(key).and_then(Value::as_str) {
                    let plain = crate::plain::sentence(s);
                    v[key] = Value::from(plain);
                }
            }
        }
    }

    /// The release presses of a releases answer as the page may read them
    /// (D10), each reason in Obeya's words. A `release` that is left out,
    /// does not read, or does not hang together, is null: the page shows
    /// both presses off and says they cannot be read, never on (D24). A roll
    /// that does not read, or does not hang together, is left out of its
    /// offer: the page then says nothing of it, never that it rolls (D13).
    pub fn plain_presses(&mut self) {
        let body = &mut self.doc.val;
        if let Some(b) = body.as_object_mut() {
            let r = b.entry("release").or_insert(Value::Null);
            if !read::<Offers>(r).is_some_and(|o| o.sound()) {
                *r = Value::Null;
            } else {
                for kind in ["minor", "patch"] {
                    if let Some(o) = r.get_mut(kind).and_then(Value::as_object_mut)
                        && o.get("roll")
                            .is_some_and(|x| !read::<Roll>(x).is_some_and(|x| x.sound()))
                    {
                        o.remove("roll");
                    }
                }
            }
        }
        for kind in ["minor", "patch"] {
            for press in ["prepare", "release", "roll"] {
                if let Some(why) = body["release"][kind][press]["why"].as_str() {
                    body["release"][kind][press]["why"] =
                        Value::String(crate::plain::sentence(why));
                }
            }
        }
    }

    /// An answer's `left_out` as the page may read it: each why in Obeya's
    /// words, as `LeftOut` reads it. A list that does not read is left as
    /// it came, for the answer is unreadable then and never passed on.
    pub fn plain_left_out(&mut self) {
        if let Some(l) = self.doc.val.get("left_out").and_then(read::<Vec<LeftOut>>)
            && let Ok(v) = serde_json::to_value(l)
        {
            self.doc.val["left_out"] = v;
        }
    }

    /// The document's fields, to be read by name and written back as they
    /// came: what the page and the helper show is the JSON of these.
    pub fn fields(&self) -> &Fields {
        &self.doc
    }

    /// The document's fields, taken: for a view the page will carry on
    /// writing, the fields kept in the order they came.
    pub fn into_fields(self) -> Fields {
        self.doc
    }

    /// The ticket finished, when its view says it is done: None when it is
    /// not, or does not say.
    pub fn finished(&self) -> Option<Finished> {
        let kind = self.doc.val["state"]["kind"].as_str()?;
        if crate::decide::state::stage(kind) != Some(crate::decide::state::Stage::Ship) {
            return None;
        }
        let spans: Vec<i64> = self.doc.val["progress"]["detail"]["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
            .filter(|p| p["kind"] == "took")
            .filter_map(|p| p["seconds"].as_i64())
            .collect();
        Some(Finished {
            took: (!spans.is_empty()).then(|| spans.iter().sum()),
        })
    }

    /// The facts of industry's progress box: what it is doing, the step,
    /// the turn, the round and since when. What cannot be read stays None.
    pub fn progress(&self) -> Progress {
        let d = &self.doc.val["progress"]["detail"];
        let parts: Vec<&Value> = d["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
            .collect();
        let first = d["rows"][0].as_array();
        let doing = first
            .into_iter()
            .flatten()
            .find(|p| p["kind"] == "what")
            .and_then(|p| p["text"].as_str())
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned);
        let step = match (
            small(d["ticks"]["at"].as_u64()),
            small(d["ticks"]["total"].as_u64()),
        ) {
            (Some(at), Some(total)) if at >= 1 && at <= total => Some((at, total)),
            _ => None,
        };
        let turn = parts
            .iter()
            .find(|p| p["kind"] == "value" && p["pre"] == "turn ")
            .and_then(|p| p["value"].as_str())
            .and_then(|v| v.trim().parse().ok());
        let round = parts
            .iter()
            .find(|p| p["kind"] == "round")
            .and_then(|p| Some((small(p["at"].as_u64())?, small(p["limit"].as_u64()))));
        let since = parts
            .iter()
            .find(|p| p["kind"] == "since")
            .and_then(|p| p["at"].as_i64());
        Progress {
            doing,
            step,
            turn,
            round,
            since,
        }
    }

    /// Everyone's presses in a ticket's chat, as industry lists them there,
    /// each with an integer time.
    pub fn presses(&self) -> Vec<Pressed> {
        self.doc.val["chat"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["kind"] == "press")
            .filter_map(|r| {
                Some(Pressed {
                    who: r["who"].as_str().map(str::to_owned),
                    at: r["at"].as_i64()?,
                })
            })
            .collect()
    }

    /// A close's answer (D15), as industry sends it: the ticket's view
    /// after it, with industry's sentence beside the view's own fields as
    /// `said`. The sentence and the document without it; None when `said`
    /// is not text, or not there. Whether the rest reads as a view is
    /// `industry::read::close`'s.
    pub fn closed(&self) -> Option<(String, Verbatim)> {
        let mut view = self.doc.val.clone();
        match view.as_object_mut()?.remove("said") {
            Some(Value::String(said)) => Some((
                said,
                Verbatim {
                    doc: Fields { val: view },
                },
            )),
            _ => None,
        }
    }
}

/// A small count in a view, or None.
fn small(x: Option<u64>) -> Option<u32> {
    x.and_then(|x| u32::try_from(x).ok())
}

/// A finished ticket: how long its work took, planning plus production,
/// in seconds, when its view says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    pub took: Option<i64>,
}

/// An answer read as `T`, with industry's document as it came.
#[derive(Clone, Debug, PartialEq)]
pub struct Answered<T> {
    pub read: T,
    pub doc: Verbatim,
}

/// `GET ticket/<n>`: the view when it reads as `View`, and the document
/// whole either way. Four readers use an answer that does not read as a
/// view today (owner's call 1); `read` is the strict form every other
/// caller takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub view: Option<View>,
    pub doc: Verbatim,
}

impl Ticket {
    /// The view, or `Fail::Unreadable` when the answer does not read as one.
    pub fn read(self) -> Result<Answered<View>, Fail> {
        match self.view {
            Some(read) => Ok(Answered {
                read,
                doc: self.doc,
            }),
            None => Err(Fail::Unreadable),
        }
    }
}

/// `GET releases`.
#[derive(Clone, Debug, PartialEq)]
pub enum Board {
    /// The board, or industry's sentence that it is not read yet.
    Read(Answered<ReleasesAnswer>),
    /// A factory that plans no releases: its milestones kept by hand, or
    /// none. The page reads it as an empty plan. `said` is industry's
    /// sentence, passed on as it came.
    NotPlanned { said: String },
}

/// `GET /obeya/who?factory=<f>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    Granted(Standing),
    /// Obeya is not on for the factory.
    NotServed,
    /// The tracker hides the factory from the person.
    Hidden,
}

/// A close's answer (D15).
#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    pub said: String,
    /// The view, with `said` taken out of the document.
    pub view: Answered<View>,
}

/// A comment's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comment {
    Posted(Commented),
    /// The millwright waits on an answer this comment would be taken as.
    AskWaits(AskWaits),
}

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

/// A hint on industry's stream: something changed, read it again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    Tickets,
    Queue,
    Releases,
    /// The ticket it names. An event whose data does not read is no hint
    /// at all (A6, OB-46): Obeya never refreshes for a ticket it guessed.
    Ticket(u64),
    /// The refill, as its data read.
    Refill(RefillHint),
    SignedOut,
    /// A factory event, by its name in `FACTORY_EVENTS`, with its envelope
    /// as the text it came as: one line of JSON, an object.
    Factory {
        name: &'static str,
        envelope: String,
    },
    /// Any other kind, `chat` among them, passed on and passed over where
    /// it is read, as today.
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_writes_a_field_and_keeps_the_others() {
        let mut f = Fields::parse(r#"{"b":1,"a":2}"#);
        f.set("c", &3);
        assert_eq!(f.json(), r#"{"b":1,"a":2,"c":3}"#);
        // One that was there keeps its place and takes the new value.
        f.set("b", &"x");
        assert_eq!(f.json(), r#"{"b":"x","a":2,"c":3}"#);
    }

    #[test]
    fn a_document_that_is_not_an_object_holds_none_and_takes_writes_as_a_new_object() {
        // `Fields::parse` only ever holds an object; a document that came
        // from bytes may be anything, and the page passes it through as it
        // came. A write turns it into an object of its one field: the page
        // is served what the server can vouch for.
        let s = Verbatim::parse(r#""as it came""#.as_bytes())
            .unwrap()
            .into_fields();
        assert_eq!(s.json(), r#""as it came""#);
        assert!(!s.is_object_it());
        let mut f = Verbatim::parse(b"[1,2]").unwrap().into_fields();
        assert_eq!(f.json(), "[1,2]", "a list is left as it came");
        f.drop_keys(&["a"]);
        assert_eq!(f.json(), "[1,2]", "a named key of a list removes nothing");
        f.set("tryIt", &true);
        assert_eq!(f.json(), r#"{"tryIt":true}"#);
    }

    #[test]
    fn set_in_writes_only_when_the_outer_field_is_an_object() {
        let mut f = Fields::parse(r#"{"state":{"kind":"built"},"lock":null,"n":3}"#);
        f.set_in("state", "kind", &"running");
        assert_eq!(
            f.json(),
            r#"{"state":{"kind":"running"},"lock":null,"n":3}"#
        );
        // A null, a number, a string or no field at all: nothing is written
        // into them, and none is made of them.
        f.set_in("lock", "kind", &"x");
        f.set_in("n", "kind", &"x");
        f.set_in("text", "kind", &"x");
        f.set_in("missing", "kind", &"x");
        assert_eq!(
            f.json(),
            r#"{"state":{"kind":"running"},"lock":null,"n":3}"#
        );
    }

    #[test]
    fn drop_keys_removes_only_named_fields_of_an_object() {
        let mut f = Fields::parse(r#"{"preview":1,"a":2,"previewz":3}"#);
        f.drop_keys(&["preview", "missing"]);
        // The named keys go, the rest stay with their values: a key of a
        // like name is never dropped with them.
        assert_eq!(
            serde_json::from_str::<serde_json::Map<String, Value>>(&f.json()).unwrap(),
            serde_json::from_str::<serde_json::Map<String, Value>>(r#"{"a":2,"previewz":3}"#)
                .unwrap()
        );
    }

    #[test]
    fn a_field_that_must_be_there_fails_the_answer_when_it_does_not_read() {
        use serde_json::json;
        let view = |v: Value| read::<View>(&v);
        let base = json!({
            "issue": 7, "title": "t", "url": null,
            "state": {"kind": "built", "says": "Building.", "phase": null},
            "lock": null, "question": null, "actions": [], "logbook": [],
            "text": "", "walk": {"may_withdraw": false, "may_change": false},
            "millwright": {"ask": null, "acts": []}, "pending": null,
        });
        assert!(view(base.clone()).is_some(), "the whole view reads");
        // A state without what it must say is unreadable, never a state
        // with a blank to say (A6, OB-46).
        let mut no_says = base.clone();
        no_says["state"].as_object_mut().unwrap().remove("says");
        assert!(view(no_says).is_none());
        let mut says_5 = base.clone();
        says_5["state"]["says"] = json!(5);
        assert!(view(says_5).is_none());
        // A pending that does not read is unreadable with the view: the
        // press is never offered again on a guess (D16, A6).
        let mut odd_pending = base.clone();
        odd_pending["pending"] = json!({"kind": 3});
        assert!(view(odd_pending).is_none());
        let mut null_pending = base.clone();
        null_pending["pending"] = json!(null);
        assert_eq!(
            view(null_pending).map(|v| v.pending),
            Some(None),
            "null waits nothing"
        );
        // A press rule without its enabled does not read: no enabled is
        // made of it, so no press can be offered from it.
        let mut rule = base.clone();
        rule["actions"] = json!([{"kind": crate::asks::PressKind::Hold.word(), "why": null}]);
        assert!(view(rule).is_none());
    }

    #[test]
    fn read_as_reads_a_field_as_its_own_type_or_none() {
        let f = Fields::parse(r#"{"state":{"kind":"built","says":"Building."},"n":3}"#);
        #[derive(serde::Deserialize, PartialEq, Debug)]
        struct St {
            kind: String,
        }
        assert_eq!(
            f.read_as::<St>("state"),
            Some(St {
                kind: "built".to_owned()
            })
        );
        // A field that is there and does not read is none, as a missing
        // one is: the reader says its own unreadable, never a guess.
        assert_eq!(f.read_as::<St>("n"), None);
        assert_eq!(f.read_as::<St>("missing"), None);
    }

    #[test]
    fn present_asks_only_whether_a_field_is_there_and_not_null() {
        let f = Fields::parse(r#"{"a":1,"b":null}"#);
        assert!(f.present("a"));
        assert!(!f.present("b"), "a null is not there");
        assert!(!f.present("missing"));
    }

    #[test]
    fn mask_hides_named_secrets_whole_and_masks_every_string() {
        let mut f = Fields::parse(
            r#"{"token":"abc","port":80,"on":true,"deep":{"token":"x","note":"a Bearer key","keep":{"token":{"object":1}}}}"#,
        );
        f.mask(
            &|k| matches!(k, "token" | "port" | "on"),
            "[hidden]",
            &|s| s.replace("Bearer", "[gone]"),
        );
        // A secret's string, number and boolean go whole, and only a
        // secret's; an object under a secret name keeps its place and is
        // gone deeper into, and every string is masked, secret-named or
        // not.
        assert_eq!(
            f.json(),
            r#"{"token":"[hidden]","port":"[hidden]","on":"[hidden]","deep":{"token":"[hidden]","note":"a [gone] key","keep":{"token":{"object":1}}}}"#
        );
    }

    #[test]
    fn plain_says_a_field_as_the_debug_output_says_it() {
        let f = Fields::parse(r#"{"s":"word","n":3,"list":[1],"nul":null}"#);
        assert_eq!(f.plain("s"), "word", "a string as it is");
        assert_eq!(f.plain("n"), "3", "a number as its JSON");
        assert_eq!(f.plain("list"), "[1]", "anything else as its JSON");
        assert_eq!(f.plain("nul"), "none");
        assert_eq!(f.plain("missing"), "none");
    }
}
