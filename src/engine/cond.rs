//! Conditions (spec 6.3), ability checks and `who` selectors (spec 6.6).

use super::*;
use crate::scenario::{Check, Condition, Who, WhoFilter};
use crate::tables::{ability_name, save_name};

/// What happened while evaluating a condition.
#[derive(Default)]
pub struct EvalCtx {
    /// A `check` was rolled and failed (prints "You fail." when no `else`).
    pub check_failed: bool,
}

impl Game {
    pub(super) fn eval(&mut self, c: &Condition, ctx: &mut EvalCtx) -> bool {
        let sc = self.sc.clone();
        if let Some(f) = &c.flag
            && !self.st.flag(f)
        {
            return false;
        }
        if let Some(m) = &c.counter {
            for (name, cmp) in m {
                if !cmp.test(self.st.counters.get(name).copied().unwrap_or(0)) {
                    return false;
                }
            }
        }
        if let Some(m) = &c.state {
            for (key, want) in m {
                let (obj, k) = key.split_once('.').unwrap_or((key, ""));
                let have = self
                    .st
                    .object_state
                    .get(obj)
                    .and_then(|s| s.get(k))
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);
                let have = if have.is_null() && want.is_boolean() {
                    serde_json::Value::Bool(false)
                } else {
                    have
                };
                if &have != want {
                    return false;
                }
            }
        }
        if let Some(o) = &c.has_item
            && !self.st.carried(&self.instance_held(o))
        {
            return false;
        }
        if let Some(a) = &c.amount
            && !self.with_money.is_some_and(|v| a.test(v))
        {
            return false;
        }
        if let Some(k) = &c.contains {
            let any = self.contents(&k.container).iter().any(|id| {
                k.tag
                    .as_ref()
                    .is_none_or(|t| self.sc.objects[id].tags.contains(t))
                    && k.object
                        .as_ref()
                        .is_none_or(|o| crate::scenario::base_id(id) == o)
            });
            if !any {
                return false;
            }
        }
        if let Some(s) = &c.in_scene
            && !s.contains(&self.st.scene)
        {
            return false;
        }
        if let Some(a) = &c.in_area {
            match sc.scene(&self.st.scene).and_then(|s| s.area.clone()) {
                Some(area) if a.contains(&area) => {}
                _ => return false,
            }
        }
        if let Some(v) = &c.visited
            && !self.st.visited.contains(v)
        {
            return false;
        }
        if let Some(l) = &c.light
            && (l == "lit") != self.scene_lit()
        {
            return false;
        }
        if let Some(m) = &c.mode {
            let now = if self.st.mode == Mode::Combat {
                "combat"
            } else {
                "exploration"
            };
            if m != now {
                return false;
            }
        }
        if let Some(cap) = &c.capacity
            && !self
                .st
                .group
                .iter()
                .any(|m| m.is_up() && m.capacities.contains(cap))
        {
            return false;
        }
        if let Some(cmp) = &c.party_size
            && !cmp.test(self.st.group.iter().filter(|m| m.is_up()).count() as i64)
        {
            return false;
        }
        if let Some(e) = &c.encounter_defeated
            && !self
                .st
                .encounters
                .get(e)
                .map(|e| e.defeated())
                .unwrap_or(false)
        {
            return false;
        }
        if let Some(p) = c.chance
            && !self.rng.chance(p)
        {
            return false;
        }
        if let Some(ch) = &c.check
            && !self.check(ch)
        {
            ctx.check_failed = true;
            return false;
        }
        if let Some(list) = &c.all {
            for sub in list {
                if !self.eval(sub, ctx) {
                    return false;
                }
            }
        }
        if let Some(list) = &c.any {
            let mut any = false;
            for sub in list {
                if self.eval(sub, ctx) {
                    any = true;
                    break;
                }
            }
            if !any {
                return false;
            }
        }
        if let Some(n) = &c.not {
            // A check inside `not` that fails makes the whole condition true:
            // it is not "a failed check" for the interaction.
            let mut inner = EvalCtx::default();
            if self.eval(n, &mut inner) {
                return false;
            }
        }
        true
    }

    /// Roll a d20 ability check or saving throw for one member and report
    /// it. The birth augur's lucky roll applies: Born under the loom to
    /// ability (skill) checks; Lucky sign, the Reflex/Fortitude/Will augurs
    /// and, inside a trap, Guardian angel to saves.
    pub(super) fn roll_check(&mut self, i: usize, ability: &str, dc: i32) -> bool {
        let m = &self.st.group[i];
        let name = m.name.clone();
        let (label, die, modifier, lucky) = match save_name(ability) {
            Some(save) => {
                let base = m.modifier(save_ability(save));
                let total = m.save(save, self.trap_context, false);
                (
                    format!("{save} save"),
                    self.check_die(i, save_ability(save)),
                    base,
                    total - base,
                )
            }
            None => {
                let ability = ability_name(ability).unwrap_or("Luck");
                (
                    format!("{ability} check"),
                    self.check_die(i, ability),
                    m.modifier(ability),
                    m.skill_bonus()
                        + if self.disarm_context {
                            m.lucky("find_traps")
                        } else {
                            0
                        },
                )
            }
        };
        let roll = self.rng.die(die);
        let total = roll + modifier + lucky;
        let ok = total >= dc;
        let luck = if lucky != 0 {
            format!("{lucky:+} augur")
        } else {
            String::new()
        };
        self.say(format!(
            "({name}, {label}: d{die} {roll}{modifier:+}{luck} = {total} vs DC {dc}, {})",
            if ok { "success" } else { "failure" }
        ));
        ok
    }

    pub(super) fn check(&mut self, ch: &Check) -> bool {
        let ability = ch.ability.as_str();
        let who = ch.who.clone().unwrap_or(Who::Word("best".into()));
        let members: Vec<usize> = match &who {
            Who::Word(w) if w == "best" => {
                let best = self
                    .active_up()
                    .into_iter()
                    .max_by_key(|i| (check_modifier(&self.st.group[*i], ability), -(*i as i32)));
                best.into_iter().collect()
            }
            Who::Word(w) if w == "each" => self.active_up(),
            _ => self.select(&who),
        };
        if members.is_empty() {
            return false;
        }
        let mut ok = true;
        for i in members {
            ok &= self.roll_check(i, ability, ch.dc);
        }
        ok
    }

    /// Group members picked by a `who` selector (spec 6.6), in marching order.
    pub(super) fn select(&mut self, who: &Who) -> Vec<usize> {
        match who {
            Who::Word(w) => match w.as_str() {
                "all" => (0..self.st.group.len())
                    .filter(|i| self.st.group[*i].is_up())
                    .collect(),
                "leader" | "best" => self.leader().into_iter().collect(),
                // Every living PC, standing or down.
                "pcs" => (0..self.st.group.len())
                    .filter(|i| {
                        let m = &self.st.group[*i];
                        m.role == crate::scenario::Role::Pc
                            && m.status != crate::party::Status::Dead
                    })
                    .collect(),
                "random" => {
                    let a = self.active_up();
                    if a.is_empty() {
                        vec![]
                    } else {
                        vec![*self.rng.pick(&a)]
                    }
                }
                _ => self.active_up(),
            },
            Who::Filter(f) => {
                let mut v = self.active_up();
                if let Some(n) = f.first {
                    v.truncate(n);
                }
                v.into_iter()
                    .filter(|i| matches_filter(&self.st.group[*i], f))
                    .collect()
            }
        }
    }

    /// `triggered_by`: does anyone standing in the group match?
    pub(super) fn anyone_matches(&self, who: &Who) -> bool {
        match who {
            Who::Word(_) => self.st.group.iter().any(|m| m.is_up()),
            Who::Filter(f) => self
                .st
                .group
                .iter()
                .filter(|m| m.is_up())
                .any(|m| matches_filter(m, f)),
        }
    }
}

pub(super) fn matches_filter(m: &Member, f: &WhoFilter) -> bool {
    f.traits.iter().all(|t| m.traits.contains(t))
        && !f.not_traits.iter().any(|t| m.traits.contains(t))
        && (f.races.is_empty() || f.races.contains(&m.race))
}

/// The ability a DCC saving throw uses at level 0.
pub(super) fn save_ability(save: &str) -> &'static str {
    match save {
        "Reflex" => "Agility",
        "Fortitude" => "Stamina",
        _ => "Personality",
    }
}

/// A member's modifier for a check or save, to pick the best roller.
fn check_modifier(m: &Member, ability: &str) -> i32 {
    match save_name(ability) {
        Some(save) => m.save(save, false, false),
        None => m.modifier(ability_name(ability).unwrap_or("Luck")) + m.skill_bonus(),
    }
}
