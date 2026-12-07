// The releases and their plan as the state answers them: what each
// release can do now, its roll, its changes, and what Auto release deals.

use std::collections::BTreeSet;

use super::super::data::{STATE_QUEUE, STATE_REVIEW, STATE_SHIP, busy};
use super::super::releases::{
    BUMP, BUMP_UAT, NOTHING_CLOSED, OTHER_WAITS, PATCH_CHANGES, PATCH_FIRST, PATCH_NOTES,
    PREPARE_FIRST, RELEASES, ROLL_OFF, WAITS, open_said,
};
use super::super::sent::{
    SentBump, SentCan, SentChange, SentMove, SentOffer, SentPin, SentRoll, SentUat,
};
use super::super::{CAP, NEXT};
use super::State;
use obeya_core::decide::state::BoardStage;

impl State {
    /// What release `kind` makes now: `X.Y.Z`.
    pub(in super::super) fn version(&self, kind: &str) -> String {
        if kind == "patch" {
            format!("{}.{}", RELEASES[0].2, self.patches + 1)
        } else {
            format!("{}.0", RELEASES[NEXT].2)
        }
    }

    /// Whether release `kind` can be prepared now, as industry's
    /// `milestones::offers` says: no bump pending, and for a minor no open
    /// ticket in next.
    pub(in super::super) fn can_prepare(&self, kind: &str) -> Result<(), String> {
        if self.pending.is_some() {
            return Err(WAITS.to_owned());
        }
        let open = self.order[NEXT]
            .iter()
            .filter(|n| self.stage_of(**n) != BoardStage::Finished)
            .count();
        if kind == "minor" && open > 0 {
            return Err(open_said(open, RELEASES[NEXT].2));
        }
        Ok(())
    }

    /// Whether release `kind` can be released now: its bump is the one
    /// pending, and its checks pass.
    pub(in super::super) fn can_release(&self, kind: &str) -> Result<(), &'static str> {
        match self.pending {
            Some(k) if k == kind => Ok(()),
            Some(_) => Err(OTHER_WAITS),
            None => Err(PREPARE_FIRST),
        }
    }

    /// The changelog of a prepared `kind`: for a patch the sample's, for a
    /// minor next's finished tickets.
    fn changes(&self, kind: &str) -> Vec<SentChange> {
        let change = |issue: u64, kind| SentChange {
            issue,
            title: self.items.get(&issue).map(|i| i.title.clone()),
            kind,
        };
        if kind == "patch" {
            return PATCH_CHANGES.iter().map(|(n, k)| change(*n, k)).collect();
        }
        self.order[NEXT]
            .iter()
            .filter(|n| self.stage_of(**n) == BoardStage::Finished)
            .map(|n| change(*n, "feature"))
            .collect()
    }

    /// The release of `kind`: current for a patch, next for a minor.
    pub(in super::super) fn slot_for(kind: &str) -> usize {
        if kind == "patch" { 0 } else { NEXT }
    }

    /// The open tickets of release `k`.
    pub(in super::super) fn open_in(&self, k: usize) -> usize {
        self.order[k]
            .iter()
            .filter(|n| self.stage_of(**n) != BoardStage::Finished)
            .count()
    }

    /// What keeps release `kind` from being done, as industry's
    /// `release::NotYet` says it, or None when it is done.
    fn not_yet(&self, kind: &str) -> Option<String> {
        let k = Self::slot_for(kind);
        let (open, all) = (self.open_in(k), self.order[k].len());
        if open > 0 {
            return Some(open_said(open, RELEASES[k].2));
        }
        if kind == "patch" {
            return (self.patches > 0 || all == 0).then(|| NOTHING_CLOSED.to_owned());
        }
        (all == 0).then(|| format!("{} holds no finished ticket yet.", RELEASES[k].2))
    }

    /// Release `kind`'s roll as industry sends it (`milestones::offers`).
    fn roll(&self, kind: &str) -> SentRoll {
        let roll = |state, at, why, auto| SentRoll {
            mode: "prepare",
            state,
            at,
            why,
            auto,
        };
        if !self.rolls {
            return SentRoll {
                mode: "off",
                ..roll("off", None, Some(ROLL_OFF.to_owned()), false)
            };
        }
        if self.pending == Some(kind) {
            let at = self.prepared_at.map(obeya_core::bridge::rfc3339);
            return roll("prepared", at, None, self.auto);
        }
        let why = if self.pending.is_some() {
            Some(OTHER_WAITS.to_owned())
        } else {
            self.can_prepare(kind)
                .err()
                .or_else(|| self.not_yet(kind))
                .or_else(|| {
                    (kind == "minor" && self.not_yet("patch").is_none())
                        .then(|| PATCH_FIRST.to_owned())
                })
        };
        match why {
            Some(why) => roll("waiting", None, Some(why), false),
            None => roll("due", None, None, false),
        }
    }

    /// Release `kind` as industry offers it on the board.
    pub(super) fn offer(&self, kind: &str) -> SentOffer {
        let can = |r: Result<(), String>| SentCan {
            can: r.is_ok(),
            why: r.err(),
        };
        let prepared = self.pending == Some(kind);
        SentOffer {
            version: self.version(kind),
            state: if prepared { "prepared" } else { "none" },
            prepare: can(self.can_prepare(kind)),
            release: can(self.can_release(kind).map_err(str::to_owned)),
            pull: prepared.then(Self::bump),
            changes: if prepared {
                self.changes(kind)
            } else {
                Vec::new()
            },
            notes: (prepared && kind == "patch").then_some(PATCH_NOTES),
            uat: prepared.then_some(SentUat {
                url: BUMP_UAT,
                state: "serving",
            }),
            roll: self.roll(kind),
        }
    }

    pub(in super::super) fn bump() -> SentBump {
        SentBump {
            number: BUMP,
            url: format!("https://example.com/acme/acme-web/pull/{BUMP}"),
        }
    }

    /// Auto release, the prototype's rules (the same as industry's
    /// `queue::release::auto`): it deals into next only. What is in current
    /// stays, and nothing is put there. In next and the backlog, work under
    /// way and finished stays; the rest move as units, urgent ones first,
    /// to next while it has room for ten open tickets, else to the backlog.
    pub(in super::super) fn auto(&self) -> [Vec<u64>; 3] {
        let state = |n: u64| {
            self.items
                .get(&n)
                .map_or(STATE_QUEUE.to_owned(), |i| i.state.clone())
        };
        let movable: Vec<u64> = self.order[NEXT..].iter().flatten().copied().collect();
        let fixed_group: BTreeSet<u64> = movable
            .iter()
            .filter(|n| {
                busy(&state(**n)) || matches!(state(**n).as_str(), STATE_REVIEW | STATE_SHIP)
            })
            .map(|n| self.group(*n))
            .collect();
        let fixed: Vec<Vec<u64>> = self
            .order
            .iter()
            .map(|l| {
                l.iter()
                    .copied()
                    .filter(|n| fixed_group.contains(&self.group(*n)))
                    .collect()
            })
            .collect();
        let mut units: Vec<Vec<u64>> = Vec::new();
        let mut keys: Vec<u64> = Vec::new();
        for n in &movable {
            let g = self.group(*n);
            if fixed_group.contains(&g) {
                continue;
            }
            match keys.iter().position(|k| *k == g) {
                Some(i) => units[i].push(*n),
                None => {
                    keys.push(g);
                    units.push(vec![*n]);
                }
            }
        }
        let load = fixed[NEXT]
            .iter()
            .filter(|n| state(**n) != STATE_SHIP)
            .count();
        let mut next: Vec<u64> = Vec::new();
        let fits = |next: &[u64], u: &[u64]| {
            let used = load + next.len();
            used + u.len() <= CAP || used == 0
        };
        let (mut front, mut back): (Vec<u64>, Vec<u64>) = (Vec::new(), Vec::new());
        for u in units.iter().filter(|u| u.iter().any(|n| self.urgent(*n))) {
            if fits(&next, u) {
                next.extend(u);
            } else {
                front.extend(u);
            }
        }
        for u in units.iter().filter(|u| !u.iter().any(|n| self.urgent(*n))) {
            if fits(&next, u) {
                next.extend(u);
            } else {
                back.extend(u);
            }
        }
        let dealt: [Vec<u64>; 3] = [Vec::new(), next, front.into_iter().chain(back).collect()];
        let mut result: [Vec<u64>; 3] = [self.order[0].clone(), Vec::new(), Vec::new()];
        for k in NEXT..3 {
            let busy = fixed[k].iter().copied().filter(|n| state(*n) != STATE_SHIP);
            let done: Vec<u64> = fixed[k]
                .iter()
                .copied()
                .filter(|n| state(*n) == STATE_SHIP)
                .collect();
            result[k] = busy.chain(dealt[k].iter().copied()).chain(done).collect();
        }
        result
    }

    pub(in super::super) fn moves(&self, to: &[Vec<u64>; 3]) -> (Vec<SentMove>, usize, usize) {
        let mut moves = Vec::new();
        let mut seen = BTreeSet::new();
        let (mut moved, mut urgent) = (0, 0);
        for (k, list) in to.iter().enumerate() {
            for n in list {
                let from = self.order.iter().position(|l| l.contains(n)).unwrap_or(k);
                if from == k {
                    continue;
                }
                moved += 1;
                if self.urgent(*n) {
                    urgent += 1;
                }
                let g = self.group(*n);
                if seen.insert(g) {
                    let count = list.iter().filter(|m| self.group(**m) == g).count();
                    let pin = if g == *n {
                        SentPin::Issue(*n)
                    } else {
                        SentPin::Epic(g)
                    };
                    moves.push(SentMove {
                        pin,
                        from: RELEASES[from].0.word(),
                        to: RELEASES[k].0.word(),
                        tickets: count,
                        urgent: list.iter().any(|m| self.group(*m) == g && self.urgent(*m)),
                    });
                }
            }
        }
        (moves, moved, urgent)
    }
}
