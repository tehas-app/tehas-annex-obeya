use serde::Deserialize;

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
