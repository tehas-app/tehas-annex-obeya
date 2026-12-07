// The console of the work on a ticket (`/ticket/<n>/session`) as industry
// answers it, and the sign of no work running.

use serde::Serialize;

/// A console of the work on a ticket (`/ticket/<n>/session`).
#[derive(Serialize)]
pub struct SentRun {
    pub run: String,
    pub live: bool,
    pub offset: usize,
    pub next: usize,
    pub size: usize,
    pub text: String,
}

/// No work running on the ticket.
#[derive(Serialize)]
pub struct SentNoRun {
    pub run: (),
}
