// The releases board (`/releases`) as the state answers it: each slot's
// units, their stages and urgency, and the basis the board pins.

use std::collections::BTreeSet;

use super::super::data::{STATE_REVIEW, STATE_SHIP, URGENT, busy, kind_of, urgent};
use super::super::releases::RELEASES;
use super::super::sent::{
    SentBoard, SentOffers, SentPin, SentPlanTicket, SentPlanUnit, SentSlot, SentUnit,
    SentUnitTicket,
};
use super::super::{CAP, NEXT};
use super::State;
use obeya_core::decide::state::BoardStage;

impl State {
    /// The stage as industry's releases name it.
    pub(super) fn stage_of(&self, n: u64) -> BoardStage {
        match self.items.get(&n).map(|i| i.state.as_str()) {
            Some(STATE_SHIP) => BoardStage::Finished,
            Some(s) if busy(s) => BoardStage::Underway,
            Some(STATE_REVIEW) => BoardStage::Review,
            _ => BoardStage::Open,
        }
    }

    pub(super) fn urgent(&self, n: u64) -> bool {
        let Some(i) = self.items.get(&n) else {
            return false;
        };
        let labels: Vec<String> = if URGENT.contains(&n) {
            vec!["urgent".into()]
        } else {
            vec![]
        };
        urgent(kind_of(&i.state).word(), &labels)
    }

    /// Each release's units as a plan's board has them: the pin and each
    /// ticket's stage and urgency, nothing more.
    pub(in super::super) fn plan_units(&self, order: &[Vec<u64>; 3]) -> [Vec<SentPlanUnit>; 3] {
        self.units(order).map(|list| {
            list.into_iter()
                .map(|u| SentPlanUnit {
                    pin: u.pin,
                    tickets: u
                        .tickets
                        .into_iter()
                        .map(|t| SentPlanTicket {
                            issue: t.issue,
                            stage: t.stage,
                            urgent: t.urgent,
                        })
                        .collect(),
                })
                .collect()
        })
    }

    /// Each release's units: an epic with its parts, or a loose ticket.
    pub(super) fn units(&self, order: &[Vec<u64>; 3]) -> [Vec<SentUnit>; 3] {
        order.each_ref().map(|list| {
            let mut seen = BTreeSet::new();
            let mut units = Vec::new();
            for n in list {
                let g = self.group(*n);
                if !seen.insert(g) {
                    continue;
                }
                let members: Vec<u64> = list
                    .iter()
                    .copied()
                    .filter(|m| self.group(*m) == g)
                    .collect();
                let tickets = members
                    .iter()
                    .map(|m| SentUnitTicket {
                        issue: *m,
                        title: self.items.get(m).map(|i| i.title.clone()),
                        stage: self.stage_of(*m).word(),
                        urgent: self.urgent(*m),
                        chosen: false,
                        unread: self.row_unread(*m),
                    })
                    .collect();
                let pin = if g == *n && self.items.get(n).is_some_and(|i| i.parent.is_none()) {
                    SentPin::Issue(*n)
                } else {
                    SentPin::Epic(g)
                };
                units.push(SentUnit {
                    pin,
                    title: self.items.get(&g).map(|i| i.title.clone()),
                    fixed: members
                        .iter()
                        .any(|m| self.stage_of(*m) != BoardStage::Open),
                    frozen: members
                        .iter()
                        .any(|m| self.stage_of(*m) == BoardStage::Underway),
                    urgent: members.iter().any(|m| self.urgent(*m)),
                    pinned: false,
                    tickets,
                });
            }
            units
        })
    }

    pub(in super::super) fn basis(&self) -> String {
        let text = format!(
            "{:?}{:?}",
            self.order,
            self.items
                .iter()
                .map(|(n, i)| (n, i.state.clone()))
                .collect::<Vec<_>>()
        );
        obeya_core::digest::hex(&obeya_core::digest::sha256(text.as_bytes()))[..16].to_owned()
    }

    pub(in super::super) fn board(&self) -> SentBoard {
        let order = self
            .order
            .clone()
            .map(|list| list.into_iter().filter(|n| !self.leaves_out(*n)).collect());
        let slots = RELEASES
            .iter()
            .zip(self.units(&order))
            .enumerate()
            .map(|(k, ((slot, title, version, number), units))| {
                let open = order[k]
                    .iter()
                    .filter(|n| self.stage_of(**n) != BoardStage::Finished)
                    .count();
                SentSlot {
                    slot: slot.word(),
                    number: *number,
                    title,
                    version,
                    open,
                    cap: (k == NEXT).then_some(CAP),
                    units,
                }
            })
            .collect();
        SentBoard {
            slots,
            basis: self.basis(),
            generated_at: "2026-11-18T12:00:00Z",
            release: (!self.presses_left_out).then(|| SentOffers {
                minor: self.offer("minor"),
                patch: self.offer("patch"),
            }),
            left_out: self.left_out_list(),
        }
    }
}
