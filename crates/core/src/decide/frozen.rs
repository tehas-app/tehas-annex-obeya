//! Frozen work (A13, D6): where it stands and how long it takes yet.

use serde::{Serialize, Serializer};

use super::state;
use super::text::text_frozen;

/// The fewest hours an estimate says (D6).
pub const ESTIMATE_FLOOR_HOURS: u64 = 3;
/// The most finished tickets an estimate goes by.
pub const ESTIMATE_PAST_MAX: usize = 10;
/// What a frozen ticket's chat keeps saying.
pub const FROZEN_CANNOT: &str =
    "It cannot be paused or pulled from the production line until the work is done.";
/// Why frozen work stays where it is, said at the refusal, the fixture,
/// the session view and the helper's prompt. One owner; the page's copy,
/// held equal by `assets/test/words.test.mjs` (A13), went with the pages.
pub const NEVER_PULLED: &str = "Work in progress is never pulled from the production line.";

/// How long the work on a frozen ticket takes yet, at the least (D6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    #[serde(rename = "atLeastHours")]
    pub hours: u64,
    /// How many finished tickets it went by.
    pub from: usize,
    /// The work has run longer than tickets usually take.
    pub longer_than_usual: bool,
}

/// The estimate for work under way, never under [`ESTIMATE_FLOOR_HOURS`].
/// `past` holds the planning plus production seconds of finished tickets,
/// newest last; `elapsed` the seconds this ticket's work has run, None when
/// not known; `steps` the step it is on and how many there are. The
/// typical span is the upper quartile of the last ten, so one slow ticket
/// does not decide it and it still errs long. What is left is the typical
/// span less what has run, or the share of steps left if that is more.
pub fn estimate(past: &[i64], elapsed: Option<i64>, steps: Option<(u32, u32)>) -> Estimate {
    let kept: Vec<i64> = past.iter().copied().filter(|s| *s > 0).collect();
    let mut last = kept[kept.len().saturating_sub(ESTIMATE_PAST_MAX)..].to_vec();
    if last.is_empty() {
        return Estimate {
            hours: ESTIMATE_FLOOR_HOURS,
            from: 0,
            longer_than_usual: false,
        };
    }
    last.sort_unstable();
    let rank = (3 * last.len()).div_ceil(4).max(1);
    let typical = last[rank - 1];
    // Unknown counts as nothing run yet: the longer side.
    let by_time = typical.saturating_sub(elapsed.unwrap_or(0).max(0));
    let by_steps = match steps {
        Some((at, total)) if at >= 1 && at <= total => {
            let left = i64::from(total - at + 1);
            let total = i64::from(total);
            typical.saturating_mul(left).saturating_add(total - 1) / total
        }
        _ => 0,
    };
    let left = by_time.max(by_steps);
    if left <= 0 {
        return Estimate {
            hours: ESTIMATE_FLOOR_HOURS,
            from: last.len(),
            longer_than_usual: true,
        };
    }
    let hours = u64::try_from(left)
        .unwrap_or(u64::MAX)
        .div_ceil(3600)
        .max(ESTIMATE_FLOOR_HOURS);
    Estimate {
        hours,
        from: last.len(),
        longer_than_usual: false,
    }
}

/// The estimate in the product's words: the one timing Obeya says (D6).
pub fn estimate_said(e: &Estimate) -> String {
    let hours = format!("at least {} hours more", e.hours);
    let lead = if e.from == 0 {
        format!("There is no finished ticket to go by yet, so it takes {hours}.")
    } else if e.longer_than_usual {
        format!("It is taking longer than tickets usually do; it takes {hours}.")
    } else if e.from == 1 {
        format!("Going by the last finished ticket, it takes {hours}.")
    } else {
        format!(
            "Going by the last {} finished tickets, it takes {hours}.",
            e.from
        )
    };
    format!("{lead} It may take longer.")
}

/// Where the work on a ticket stands, as industry's view says it. What
/// cannot be read stays None, never guessed.
/// Given to the helper as `doing`, `step`, `turn` and `round`, in that
/// order, each null when it cannot be read; `since` stays out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub doing: Option<String>,
    #[serde(serialize_with = "step_said")]
    pub step: Option<(u32, u32)>,
    pub turn: Option<u32>,
    #[serde(serialize_with = "round_said")]
    pub round: Option<(u32, Option<u32>)>,
    /// When the step or the turn began, in seconds since the epoch.
    #[serde(skip)]
    pub since: Option<i64>,
}

#[derive(Serialize)]
struct Step {
    at: u32,
    total: u32,
}

#[derive(Serialize)]
struct Round {
    at: u32,
    limit: Option<u32>,
}

fn step_said<S: Serializer>(step: &Option<(u32, u32)>, s: S) -> Result<S::Ok, S::Error> {
    step.map(|(at, total)| Step { at, total }).serialize(s)
}

fn round_said<S: Serializer>(round: &Option<(u32, Option<u32>)>, s: S) -> Result<S::Ok, S::Error> {
    round.map(|(at, limit)| Round { at, limit }).serialize(s)
}

/// Where frozen ticket `n` stands, in one or two sentences, ending with
/// [`FROZEN_CANNOT`]. `kind` is its own state kind.
pub fn progress_said(n: u64, kind: &str, p: &Progress) -> String {
    let planning = state::stage(kind) == Some(state::Stage::Plan);
    let mut s = if planning {
        format!("#{n}'s blueprint is being drawn")
    } else {
        format!("#{n} is being built")
    };
    if !planning && let Some(d) = &p.doing {
        let mut c = d.chars();
        let first: String = c
            .next()
            .map(|f| f.to_lowercase().collect())
            .unwrap_or_default();
        s.push_str(&format!(": {first}{}", c.as_str()));
    }
    match (p.step, p.turn) {
        (Some((at, total)), _) => s.push_str(&format!(", at step {at} of {total}")),
        (None, Some(t)) => s.push_str(&format!(", on turn {t}")),
        _ => {}
    }
    format!("{s}. {FROZEN_CANNOT}")
}

/// What the helper says when it keeps a person's line for when the work on
/// ticket `n` is done. `kind` is the ticket's own state kind.
pub fn kept_said(n: u64, kind: &str) -> String {
    if state::own_frozen(kind) {
        let what = if state::stage(kind) == Some(state::Stage::Plan) {
            "'s blueprint is being drawn"
        } else {
            " is being built"
        };
        format!(
            "Kept. #{n}{what}, so its work cannot be paused or changed now. This is answered when the work is done."
        )
    } else {
        format!(
            "Kept. {} This is answered when that work is done.",
            text_frozen(n, kind)
        )
    }
}
