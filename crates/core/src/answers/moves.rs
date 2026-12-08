use serde::Deserialize;

use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Move {
    pub pin: Pin,
    pub from: String,
    pub to: String,
    pub tickets: u64,
    pub urgent: bool,
}

/// R3 `POST /annex/obeya/f/<f>/releases/apply`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Applied {
    pub ok: bool,
    pub said: String,
    pub moved: u64,
}

/// R4 `POST /annex/obeya/f/<f>/releases/move`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Placed {
    pub ok: bool,
    pub said: String,
}
