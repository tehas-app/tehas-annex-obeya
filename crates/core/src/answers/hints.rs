use serde::Deserialize;

/// The kind words of N9 `GET /annex/obeya/f/<f>/events`, one constant each: the
/// one owner of the kinds. `HINTS` is built from them, and the industry
/// adapter's decode compares them by name, so the wire words are written
/// once, here (R1). A word Obeya does not act on, `chat` among them,
/// reads as [`Hint::Other`] where it is read.
pub const KIND_QUEUE: &str = "queue";
pub const KIND_TICKETS: &str = "tickets";
pub const KIND_RELEASES: &str = "releases";
pub const KIND_TICKET: &str = "ticket";
pub const KIND_CHAT: &str = "chat";
pub const KIND_REFILL: &str = "refill";
pub const KIND_SIGNED_OUT: &str = "signed_out";

/// The events of N9 `GET /annex/obeya/f/<f>/events` Obeya acts on. Any other is
/// passed over.
pub const HINTS: [&str; 7] = [
    KIND_QUEUE,
    KIND_TICKETS,
    KIND_RELEASES,
    KIND_TICKET,
    KIND_CHAT,
    KIND_REFILL,
    KIND_SIGNED_OUT,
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
