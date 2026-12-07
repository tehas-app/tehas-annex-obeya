// The Auto release plan (`/releases/plan`) as industry answers it: its
// board, its units and the moves it deals.

use serde::Serialize;

use super::board::SentPin;

/// An Auto release plan (`/releases/plan`).
#[derive(Serialize)]
pub struct SentPlanned {
    pub plan: SentPlan,
    pub moved: usize,
    pub urgent: usize,
}

#[derive(Serialize)]
pub struct SentPlan {
    pub board: SentPlanBoard,
    pub moves: Vec<SentMove>,
    pub basis: String,
}

#[derive(Serialize)]
pub struct SentPlanBoard {
    pub current: Vec<SentPlanUnit>,
    pub next: Vec<SentPlanUnit>,
    pub backlog: Vec<SentPlanUnit>,
}

/// A unit as a plan's board has it: the pin and each ticket's stage and
/// urgency, nothing more.
#[derive(Serialize)]
pub struct SentPlanUnit {
    pub pin: SentPin,
    pub tickets: Vec<SentPlanTicket>,
}

#[derive(Serialize)]
pub struct SentPlanTicket {
    pub issue: u64,
    pub stage: &'static str,
    pub urgent: bool,
}

#[derive(Serialize)]
pub struct SentMove {
    pub pin: SentPin,
    pub from: &'static str,
    pub to: &'static str,
    pub tickets: usize,
    pub urgent: bool,
}
