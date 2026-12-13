//! Intelligent magic swords (spec 7.5): alignment, communication, banes and
//! special purpose. Every DCC magic sword is one.

use super::*;
use crate::scenario::{Communication, Creature, SwordDef, Text, base_id};

/// What a sword adds to its wielder's attack against one creature. Round
/// based combat (plan step 3) reads it; until then `fight` ignores it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeaponBonus {
    /// Added to attack and damage rolls (the sword's `+n`).
    pub bonus: i32,
    /// Extra damage dice against a bane, e.g. `1d6`.
    pub bane_dice: Vec<String>,
}

impl Game {
    pub(super) fn sword_def(&self, obj: &str) -> Option<&SwordDef> {
        self.sc
            .objects
            .get(base_id(obj))
            .and_then(|o| o.sword.as_ref())
    }

    /// The member's alignment matches the sword's.
    pub(super) fn sword_aligned(&self, obj: &str, i: usize) -> bool {
        self.sword_def(obj).is_some_and(|s| {
            s.alignment
                .eq_ignore_ascii_case(&self.st.group[i].alignment)
        })
    }

    /// The `+n` of a magic weapon (its `bonus` rule).
    fn weapon_plus(&self, obj: &str) -> i32 {
        self.sc
            .objects
            .get(base_id(obj))
            .and_then(|o| o.rules.get("bonus"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32
    }

    /// Spec 7.5: a sword gives its bonus and bane dice only to a wielder of
    /// its own alignment. [A]
    pub fn weapon_bonus(&self, obj: &str, wielder: usize, target: &Creature) -> WeaponBonus {
        let Some(s) = self.sword_def(obj) else {
            return WeaponBonus {
                bonus: self.weapon_plus(obj),
                bane_dice: vec![],
            };
        };
        if !self.sword_aligned(obj, wielder) {
            return WeaponBonus::default();
        }
        WeaponBonus {
            bonus: self.weapon_plus(obj),
            bane_dice: s
                .banes
                .iter()
                .filter(|b| b.matches(target))
                .filter_map(|b| b.damage.clone())
                .collect(),
        }
    }

    /// Print what a sword communicates to its bearer, in its own way.
    /// Nothing happens if nobody carries it or it cannot communicate.
    pub(super) fn sword_says(&mut self, obj: &str, text: &Text) {
        let Some(i) = self.st.holder(obj) else {
            return;
        };
        let Some(mode) = self.sword_def(obj).map(|s| s.communication) else {
            return;
        };
        let bearer = self.st.group[i].name.clone();
        let sword = self.sc.objects[base_id(obj)].name.clone();
        let t = self.render(text);
        let line = match mode {
            Communication::None => return,
            Communication::Urges => format!("{bearer} feels an urge from the {sword}: {t}"),
            Communication::Empathy => format!("{bearer} feels it through the {sword}: {t}"),
            Communication::Speech => format!("The {sword} speaks: \"{t}\""),
            Communication::Telepathy => {
                format!("A voice in {bearer}'s mind, from the {sword}: \"{t}\"")
            }
        };
        self.say(line);
    }

    /// A member has just taken up a sword: it greets one of its own
    /// alignment (once each), and hurts anyone else. [A]
    pub(super) fn sword_taken(&mut self, obj: &str, i: usize) {
        let Some(s) = self.sword_def(obj).cloned() else {
            return;
        };
        let member = self.st.group[i].id.clone();
        if self.sword_aligned(obj, i) {
            if self.st.sword_greeted.insert((obj.to_string(), member))
                && let Some(t) = &s.voice.taken
            {
                self.sword_says(obj, t);
            }
            return;
        }
        if let Some(t) = &s.voice.misaligned {
            self.sword_says(obj, t);
        }
        if let Some(dice) = s.misaligned.as_ref().and_then(|m| m.damage.clone()) {
            let amount = self.rng.roll_expr(&dice).total.max(0);
            let leader_before = self.leader();
            self.harm(i, amount);
            self.after_harm(leader_before, false);
        }
    }

    /// Spec 7.5: at the start of a fight, a carried sword reacts to its banes
    /// and to the foes of its purpose.
    pub(super) fn swords_at_combat_start(&mut self, encounters: &[String]) {
        let creatures: Vec<Creature> = encounters
            .iter()
            .flat_map(|e| self.st.encounters[e].members.iter())
            .filter(|f| f.status == FoeStatus::Alive)
            .filter_map(|f| self.sc.creatures.get(&f.creature).cloned())
            .collect();
        let swords: Vec<String> = self
            .st
            .object_loc
            .iter()
            .filter(|(o, l)| matches!(l, Loc::Member(_)) && self.sword_def(o).is_some())
            .map(|(o, _)| o.clone())
            .collect();
        for obj in swords {
            let s = self.sword_def(&obj).cloned().unwrap();
            let bane = s
                .banes
                .iter()
                .any(|b| creatures.iter().any(|c| b.matches(c)));
            let purpose = s
                .purpose
                .as_ref()
                .and_then(|p| p.against.as_ref())
                .is_some_and(|f| creatures.iter().any(|c| f.matches(c)));
            if bane && let Some(t) = &s.voice.bane {
                self.sword_says(&obj, t);
            } else if purpose && let Some(t) = &s.voice.purpose {
                self.sword_says(&obj, t);
            }
        }
    }
}
