//! Exploration time (spec 8): every action costs minutes; each 10 minutes
//! is a turn, with random encounters, trap re-arming and turn triggers.

use super::cond::EvalCtx;
use super::effects::Event;
use super::*;
use crate::scenario::{EventKind, Trigger};

/// [A] Chance of a random encounter per turn when the table gives none.
const RANDOM_CHANCE: f64 = 1.0 / 6.0;

impl Game {
    pub(super) fn advance(&mut self, minutes: u32) {
        for _ in 0..minutes {
            if self.st.ended.is_some() || self.st.mode == Mode::Combat {
                return;
            }
            self.st.now += 1;
            self.time_triggers();
            self.run_schedules();
            self.rearm_timed();
            if (self.st.now - self.st.start_minute).is_multiple_of(10) {
                self.turn();
            }
        }
    }

    fn time_triggers(&mut self) {
        let now = self.st.now;
        let since = now - self.st.start_minute;
        let due: Vec<Trigger> = self
            .live_triggers()
            .into_iter()
            .filter(|t| t.on == EventKind::Time && self.armed(t))
            .filter(|t| {
                t.at.as_deref()
                    .and_then(crate::scenario::validate::parse_clock)
                    .is_some_and(|at| now % 1440 == at)
                    || t.after.is_some_and(|a| since == a)
                    || t.every
                        .is_some_and(|e| e > 0 && since > 0 && since.is_multiple_of(e))
            })
            .collect();
        for t in due {
            if self.st.ended.is_some() {
                return;
            }
            if t.every.is_some()
                && let Some(u) = &t.until
                && self.eval(u, &mut EvalCtx::default())
            {
                continue;
            }
            self.run_trigger(&t);
        }
    }

    fn run_schedules(&mut self) {
        let now = self.st.now;
        let mut i = 0;
        while i < self.st.schedules.len() {
            if self.st.schedules[i].next != now {
                i += 1;
                continue;
            }
            let s = self.st.schedules[i].clone();
            let stop = s
                .until
                .as_ref()
                .is_some_and(|u| self.eval(u, &mut EvalCtx::default()));
            if stop {
                self.st.schedules.remove(i);
                continue;
            }
            self.run_effects(&s.effects);
            match s.every {
                Some(e) if e > 0 => {
                    self.st.schedules[i].next = now + e;
                    i += 1;
                }
                _ => {
                    self.st.schedules.remove(i);
                }
            }
        }
    }

    fn rearm_timed(&mut self) {
        let now = self.st.now;
        self.st
            .unarmed
            .retain(|_, u| !matches!(u, Unarmed::At(t) if *t <= now));
    }

    fn turn(&mut self) {
        self.fire(Event::new(EventKind::Turn));
        // Manual traps: 10% after the first turn in their area, 20% after the
        // second, and so on (spec 6.5).
        let area = self.current_area();
        let ids: Vec<String> = self.st.unarmed.keys().cloned().collect();
        for id in ids {
            let roll = self.rng.unit();
            if let Some(Unarmed::Manual {
                area: a,
                per_turn,
                turns,
            }) = self.st.unarmed.get_mut(&id)
                && *a == area
            {
                *turns += 1;
                if roll < *per_turn * *turns as f64 {
                    self.st.unarmed.remove(&id);
                }
            }
        }
        self.random_encounter();
    }

    fn random_encounter(&mut self) {
        let sc = self.sc.clone();
        if self.st.mode == Mode::Combat || self.st.ended.is_some() {
            return;
        }
        let Some(scene) = sc.scene(&self.st.scene) else {
            return;
        };
        if scene.safe {
            return;
        }
        let table_id = scene.random.clone().unwrap_or_else(|| "default".into());
        if table_id == "none" {
            return;
        }
        let Some(table) = sc.random_tables.get(&table_id) else {
            return;
        };
        let mut chance = table.chance.unwrap_or(RANDOM_CHANCE);
        if self.st.loud {
            chance *= 2.0; // [A] noise doubles the chance for one turn
            self.st.loud = false;
        }
        if !self.rng.chance(chance) {
            return;
        }
        let weights: Vec<u32> = table
            .table
            .iter()
            .map(|e| {
                let used = self
                    .st
                    .random_counts
                    .get(&format!("{table_id}/{}", e.id))
                    .copied()
                    .unwrap_or(0);
                if e.limit.is_some_and(|l| used >= l) {
                    0
                } else {
                    e.weight
                }
            })
            .collect();
        let Some(i) = self.rng.weighted(&weights) else {
            return;
        };
        let entry = &table.table[i];
        *self
            .st
            .random_counts
            .entry(format!("{table_id}/{}", entry.id))
            .or_insert(0) += 1;
        if let Some(t) = &entry.text {
            let s = self.render(t);
            self.say(s);
        }
        if let Some(enc) = &entry.encounter {
            let here = self.st.scene.clone();
            if let Some(es) = self.st.encounters.get_mut(enc) {
                es.scene = Some(here);
            }
            self.meet(enc);
        }
    }
}
