//! Industry's answers to Obeya, as types (spec section 7). Each route Obeya
//! calls has its answer here, with every field Obeya reads required, so an
//! answer industry renames or drops a field of fails to parse and is shown
//! as unreadable, never guessed. Fields Obeya does not read are left out;
//! industry may add fields freely.
//!
//! The samples in `tests/industry-samples/` are industry's own answers, made
//! by its tests; Obeya's tests parse every one of them through these types.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A field that must be there, null or not: serde would read a missing
/// `Option` as None, which would take a renamed field for an empty one.
fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d)
}

/// A field that may be missing or may not read: None either way, and the
/// rest of the answer still reads. For what an older industry or a factory
/// with the feature off does not send.
fn lenient<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: DeserializeOwned,
{
    Ok(read(&Value::deserialize(d)?))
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
    /// Its open pull requests. An industry before them sends none.
    #[serde(default)]
    pub pulls: Vec<u64>,
    pub urgent: bool,
    pub pinned: bool,
    pub asked: bool,
    /// The preview of its pull request, as the factory reports it (A22).
    /// Missing or unreadable is none: a link to try a change is never
    /// guessed, and the row still reads.
    #[serde(default, deserialize_with = "lenient")]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pin {
    Issue(u64),
    Epic(u64),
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
    pub slots: Vec<Slot>,
    pub basis: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Slot {
    /// `current` (the latest release's minor, which takes patches), `next`
    /// (the minor worked toward) or `backlog`, in industry's words and
    /// Obeya's. Current's number, title and version are null before the
    /// first release.
    pub slot: String,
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
/// person may make, each in two presses, prepare and release. An industry
/// before it sends no `release` at all.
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

/// The release presses of an R1 answer as the page may read them. A
/// `release` that does not read, or does not hang together, is null: the
/// page shows both presses off and says they cannot be read, never on. One
/// left out stays out, as an industry before the presses sends it. Pure.
pub fn release_presses(body: &mut Value) {
    if let Some(r) = body.get_mut("release")
        && !read::<Offers>(r).is_some_and(|o| o.sound())
    {
        *r = Value::Null;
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
}

/// N7 act's answer to a close (D15): industry's sentence and the ticket's
/// view after it.
#[derive(Deserialize)]
struct Closed {
    said: String,
    view: Value,
}

/// The answer to a close: industry's sentence, if it said one, and the
/// view after it. An industry that answers a close as any other press,
/// with the view alone, says nothing of its own. None when the view does
/// not read.
pub fn closed(body: &Value) -> Option<(Option<String>, Value)> {
    if let Some(c) = read::<Closed>(body) {
        return read::<View>(&c.view).map(|_| (Some(c.said), c.view));
    }
    read::<View>(body).map(|_| (None, body.clone()))
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ViewState {
    pub kind: String,
    pub says: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Question {
    pub choices: Vec<String>,
    #[serde(deserialize_with = "present")]
    pub why: Option<String>,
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
    pub kind: String,
    pub text: String,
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
    pub slot: Option<String>,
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
