//! The count row of one helper turn (spec
//! `docs/specs/2026-11-22-helper-learning-loop.md`, step 1): what the
//! helper offered and what was pressed, never what was said. Pure (AGENTS
//! rule 5); the caller reads the clock and writes the row. Tests are in
//! `tests/it/counts.rs`.
//!
//! Every field is a number, a yes or no, or a name from a fixed list in
//! the code. No field is free text, and [`row`] cannot be handed any: it
//! takes the turn's facts and proposals, not its lines. A row holds no
//! login, no chat and no ticket (rule 3).

use std::collections::BTreeSet;

use crate::skills::{Act, Chat, Fact, Facts, Open, Skill, Val};

/// The most replies one answer offers.
pub const REPLIES_AT_MOST: u8 = 3;

/// What one turn offered, as its facts and proposals.
#[derive(Clone, Debug)]
pub struct Turn<'a> {
    /// The day, as days since 1970-01-01. Only its week is kept.
    pub day: i64,
    pub factory: &'a str,
    /// The factories this installation serves: the fixed list a factory's
    /// name is held to.
    pub factories: &'a [&'a str],
    pub chat: Chat,
    pub facts: &'a Facts,
    pub loaded: &'a [&'a Skill],
    pub acts: &'a BTreeSet<Act>,
    pub opens: &'a BTreeSet<Open>,
    pub replies: u8,
    /// Whether "Something else" was among the replies.
    pub something_else: bool,
    /// The learnings served, by id.
    pub learnings: &'a [u64],
    /// Proposals the state did not allow.
    pub refused: &'a BTreeSet<Act>,
}

/// Why a row is not written. The turn goes on, with one log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unlisted {
    Factory,
    Replies,
}

/// The button the person pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Act(Act),
    Open(Open),
}

/// What the person did with the replies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replied {
    /// The reply at this place, from 1.
    At(u8),
    /// The person typed instead.
    TypedPast,
}

/// Why the server refused a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A newer answer carries an act, or the state changed since.
    Stale,
    /// The state as read at the press does not allow it.
    State,
    Invalid,
    Forbidden,
    Missing,
    Conflict,
    /// Industry or the factory did not answer.
    Down,
}

impl Refusal {
    pub fn word(self) -> &'static str {
        match self {
            Refusal::Stale => "stale",
            Refusal::State => "state",
            Refusal::Invalid => "invalid",
            Refusal::Forbidden => "forbidden",
            Refusal::Missing => "missing",
            Refusal::Conflict => "conflict",
            Refusal::Down => "down",
        }
    }
}

/// What the ticket did next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ran,
    StoppedSame,
    StoppedOther,
    Merged,
    Closed,
}

impl Outcome {
    pub fn word(self) -> &'static str {
        match self {
            Outcome::Ran => "ran",
            Outcome::StoppedSame => "stopped-same",
            Outcome::StoppedOther => "stopped-other",
            Outcome::Merged => "merged",
            Outcome::Closed => "closed",
        }
    }
}

/// One turn's counts. The first half is made at the end of the turn; the
/// second is filled in when the person does something with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The ISO week, "2026-W47": no day and no time.
    pub week: String,
    pub factory: String,
    pub chat: Chat,
    /// The ticket's state, and for a stop its kind. None in the wizard,
    /// or when it was not read.
    pub state: Option<&'static str>,
    pub stop: Option<&'static str>,
    /// The skills that loaded: id and version.
    pub skills: Vec<(String, u32)>,
    pub acts: BTreeSet<Act>,
    pub opens: BTreeSet<Open>,
    pub replies: u8,
    pub something_else: bool,
    pub learnings: Vec<u64>,
    pub refused: BTreeSet<Act>,

    pub pressed: Option<Pressed>,
    pub declined: bool,
    pub replied: Option<Replied>,
    pub press_refused: Option<Refusal>,
    pub followed: Option<Outcome>,
}

/// The row of one turn, or why none is written: a factory outside the
/// installation's list, or more replies than an answer may hold.
pub fn row(turn: &Turn<'_>) -> Result<Row, Unlisted> {
    if !turn.factories.contains(&turn.factory) {
        return Err(Unlisted::Factory);
    }
    if turn.replies > REPLIES_AT_MOST || (turn.something_else && turn.replies == 0) {
        return Err(Unlisted::Replies);
    }
    let word = |fact| match turn.facts.get(fact) {
        Some(Val::Word(w)) => Some(w),
        _ => None,
    };
    Ok(Row {
        week: week(turn.day),
        factory: turn.factory.to_owned(),
        chat: turn.chat,
        state: word(Fact::State),
        stop: word(Fact::StopKind),
        skills: turn
            .loaded
            .iter()
            .map(|s| (s.id.clone(), s.version))
            .collect(),
        acts: turn.acts.clone(),
        opens: turn.opens.clone(),
        replies: turn.replies,
        something_else: turn.something_else,
        learnings: turn.learnings.to_vec(),
        refused: turn.refused.clone(),
        pressed: None,
        declined: false,
        replied: None,
        press_refused: None,
        followed: None,
    })
}

impl Row {
    /// The person pressed an act or an open. False, and nothing changes,
    /// when the row did not offer it.
    pub fn press(&mut self, pressed: Pressed) -> bool {
        let offered = match pressed {
            Pressed::Act(a) => self.acts.contains(&a),
            Pressed::Open(o) => self.opens.contains(&o),
        };
        if offered {
            self.pressed = Some(pressed);
        }
        offered
    }

    /// The person pressed "Not now". False when nothing was offered.
    pub fn decline(&mut self) -> bool {
        let offered = !self.acts.is_empty() || !self.opens.is_empty();
        self.declined = offered;
        offered
    }

    /// The person pressed a reply, or typed past them. False when no
    /// reply was offered, or none at that place.
    pub fn reply(&mut self, replied: Replied) -> bool {
        let offered = match replied {
            Replied::At(i) => (1..=self.replies).contains(&i),
            Replied::TypedPast => self.replies > 0,
        };
        if offered {
            self.replied = Some(replied);
        }
        offered
    }

    /// Whether nothing more can arrive but what the ticket did next.
    pub fn answered(&self) -> bool {
        self.pressed.is_some() || self.declined || self.replied.is_some()
    }
}

/// The ISO week of a day given as days since 1970-01-01, as "2026-W47".
/// A week belongs to the year its Thursday falls in.
pub fn week(day: i64) -> String {
    // 1970-01-01 was a Thursday. Monday is 0.
    let weekday = (day + 3).rem_euclid(7);
    let thursday = day - weekday + 3;
    let year = year_of(thursday);
    let first = days_to(year);
    format!("{year}-W{:02}", (thursday - first) / 7 + 1)
}

/// The year a day falls in (the proleptic Gregorian calendar).
fn year_of(day: i64) -> i64 {
    let mut year = 1970 + day.div_euclid(146_097) * 400;
    let mut left = day.rem_euclid(146_097);
    loop {
        let len = if leap(year) { 366 } else { 365 };
        if left < len {
            return year;
        }
        left -= len;
        year += 1;
    }
}

/// Days from 1970-01-01 to the first day of `year`.
fn days_to(year: i64) -> i64 {
    let y = year - 1;
    let before = |y: i64| y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400);
    before(y) - before(1969)
}

fn leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}
