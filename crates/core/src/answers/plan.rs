use serde::Deserialize;

use super::*;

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
