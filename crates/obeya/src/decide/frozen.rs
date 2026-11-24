//! Frozen work (A13, D6): where it stands and how long it takes yet.

use serde::Serialize;
use serde_json::{Value, json};

use super::state;
use super::text::text_frozen;

/// The fewest hours an estimate says (D6).
pub const ESTIMATE_FLOOR_HOURS: u64 = 3;
/// The most finished tickets an estimate goes by.
pub const ESTIMATE_PAST_MAX: usize = 10;
/// What a frozen ticket's chat keeps saying.
pub const FROZEN_CANNOT: &str =
    "It cannot be paused or pulled from the production line until the work is done.";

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

/// How long a finished ticket's work took, planning plus production, in
/// seconds, from industry's view of it. None when it is not finished or the
/// view does not say.
pub fn took(view: &Value) -> Option<i64> {
    if view["state"]["kind"] != json!("done") {
        return None;
    }
    let spans: Vec<i64> = view["progress"]["detail"]["rows"]
        .as_array()?
        .iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|p| p["kind"] == json!("took"))
        .filter_map(|p| p["seconds"].as_i64())
        .collect();
    (!spans.is_empty()).then(|| spans.iter().sum())
}

/// Where the work on a ticket stands, as industry's view says it. What
/// cannot be read stays None, never guessed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub doing: Option<String>,
    pub step: Option<(u32, u32)>,
    pub turn: Option<u32>,
    pub round: Option<(u32, Option<u32>)>,
    /// When the step or the turn began, in seconds since the epoch.
    pub since: Option<i64>,
}

impl Progress {
    pub fn json(&self) -> Value {
        json!({
            "doing": self.doing,
            "step": self.step.map(|(at, total)| json!({"at": at, "total": total})),
            "turn": self.turn,
            "round": self.round.map(|(at, limit)| json!({"at": at, "limit": limit})),
        })
    }
}

fn small(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|x| u32::try_from(x).ok())
}

/// The facts of industry's progress box: what it is doing, the step, the
/// turn, the round and since when.
pub fn progress_facts(view: &Value) -> Progress {
    let d = &view["progress"]["detail"];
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
        .find(|p| p["kind"] == json!("what"))
        .and_then(|p| p["text"].as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    let step = match (small(&d["ticks"]["at"]), small(&d["ticks"]["total"])) {
        (Some(at), Some(total)) if at >= 1 && at <= total => Some((at, total)),
        _ => None,
    };
    let turn = parts
        .iter()
        .find(|p| p["kind"] == json!("value") && p["pre"] == json!("turn "))
        .and_then(|p| p["value"].as_str())
        .and_then(|v| v.trim().parse().ok());
    let round = parts
        .iter()
        .find(|p| p["kind"] == json!("round"))
        .and_then(|p| Some((small(&p["at"])?, small(&p["limit"]))));
    let since = parts
        .iter()
        .find(|p| p["kind"] == json!("since"))
        .and_then(|p| p["at"].as_i64());
    Progress {
        doing,
        step,
        turn,
        round,
        since,
    }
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
