//! Switching to combat, a placeholder resolution until round-based combat
//! (plan step 3), reactions, follower morale (spec 7.1) and recruiting.

use super::effects::Event;
use super::*;
use crate::scenario::{EventKind, Outcome};
use crate::tables::reaction_for;

impl Game {
    /// Spec 8: switch to combat against encounters standing in this scene.
    pub(super) fn start_combat(&mut self, encounters: &[String], surprise: &str) {
        let sc = self.sc.clone();
        if self.st.mode == Mode::Combat {
            if let Some(c) = self.st.combat.as_mut() {
                for e in encounters {
                    if !c.encounters.contains(e) {
                        c.encounters.push(e.clone());
                    }
                }
            }
            return;
        }
        let here: Vec<String> = encounters
            .iter()
            .filter(|e| {
                let es = &self.st.encounters[*e];
                es.scene.as_deref() == Some(&self.st.scene)
                    && es.members.iter().any(|m| m.status == FoeStatus::Alive)
            })
            .cloned()
            .collect();
        if here.is_empty() {
            return;
        }
        for e in &here {
            if let Some(es) = self.st.encounters.get_mut(e) {
                es.attitude = "hostile".into();
                es.met = true;
            }
        }
        self.st.mode = Mode::Combat;
        self.st.combat = Some(Combat {
            encounters: here.clone(),
            surprise: surprise.to_string(),
        });
        let names: Vec<String> = here.iter().map(|e| sc.encounters[e].name.clone()).collect();
        self.say(format!("-- Combat: {} --", names.join(" and ")));
        for e in &here {
            if let Some(t) = &sc.encounters[e].description {
                let s = self.render(t);
                self.say(s);
            }
        }
        match surprise {
            "party" => self.say("They are taken by surprise.".into()),
            "enemies" => self.say("You are taken by surprise!".into()),
            _ => {}
        }
        // Spec 7.1: the first encounter after entering a dungeon.
        if self.current_area().is_some() && !self.st.morale_done.contains("first_encounter") {
            self.st.morale_done.insert("first_encounter".into());
            self.morale_check("first_encounter");
        }
        self.swords_at_combat_start(&here);
        for e in &here {
            self.fire(Event::new(EventKind::CombatStart).encounter(e));
        }
        if self.st.mode == Mode::Combat {
            self.say("[Round-based combat comes in the next step. For now: `fight`, `flee <direction>`, `parley` or `surrender`.]".into());
        }
    }

    /// End the current fight with an outcome (placeholder resolution).
    pub(super) fn end_combat(&mut self, outcome: Outcome) {
        let sc = self.sc.clone();
        let Some(combat) = self.st.combat.take() else {
            return;
        };
        self.st.mode = Mode::Exploration;
        for e in &combat.encounters {
            let es = self.st.encounters.get_mut(e).unwrap();
            for f in es
                .members
                .iter_mut()
                .filter(|f| f.status == FoeStatus::Alive)
            {
                f.status = match outcome {
                    Outcome::Victory => FoeStatus::Dead,
                    Outcome::EncounterFled => FoeStatus::Fled,
                    Outcome::EncounterSurrendered => FoeStatus::Surrendered,
                    Outcome::Pacified => FoeStatus::Pacified,
                    _ => FoeStatus::Alive,
                };
            }
            if outcome == Outcome::Pacified {
                es.attitude = "neutral".into();
            }
            if matches!(outcome, Outcome::Victory) {
                // Loot drops where the creatures fell.
                let creatures: Vec<String> =
                    es.members.iter().map(|m| m.creature.clone()).collect();
                for c in creatures {
                    for o in &sc.creatures[&c].loot {
                        if self.st.object_loc.get(&o.id) == Some(&Loc::Nowhere) {
                            self.st
                                .object_loc
                                .insert(o.id.clone(), Loc::Scene(self.st.scene.clone()));
                            self.st.revealed.insert(o.id.clone());
                        }
                    }
                }
            }
        }
        for e in &combat.encounters {
            self.fire(
                Event::new(EventKind::CombatEnd)
                    .encounter(e)
                    .outcome(outcome),
            );
            if self.st.ended.is_some() {
                return;
            }
        }
        // No ending took it: the fallen group still stops the game.
        if outcome == Outcome::GroupDown {
            self.say("Every member of the group is down.".into());
            self.st.ended = Some("group_down".into());
            self.say("*** THE END (group_down) ***".into());
        }
    }

    /// `fight`: placeholder until step 3, the group wins.
    pub(super) fn combat_fight(&mut self) {
        self.say("[Placeholder] The fight is short and brutal. Your group wins.".into());
        self.end_combat(Outcome::Victory);
        self.after_fight();
    }

    pub(super) fn combat_flee(&mut self, dir: &[String]) {
        let exits = self.exits();
        let pick = if dir.is_empty() {
            let prev = self.st.previous_scene.clone();
            exits
                .iter()
                .find(|(_, to)| Some(to) == prev.as_ref())
                .or(exits.first())
                .cloned()
        } else {
            self.match_exit(dir)
        };
        let Some((tid, to)) = pick else {
            self.say("There is nowhere to run!".into());
            return;
        };
        self.say("You break and run.".into());
        self.end_combat(Outcome::GroupFled);
        if self.st.ended.is_some() {
            return;
        }
        self.enter_scene(&to, Some(&tid));
        self.after_fight();
    }

    pub(super) fn combat_parley(&mut self) {
        let sc = self.sc.clone();
        let Some(combat) = self.st.combat.clone() else {
            return;
        };
        let e = combat.encounters[0].clone();
        if self.st.encounters[&e].parley_rolls >= 2 {
            self.say("They are done talking.".into());
            return;
        }
        self.st.encounters.get_mut(&e).unwrap().parley_rolls += 1;
        let (total, entry) = self.reaction_roll();
        if matches!(entry.attitude.as_str(), "indifferent" | "friendly") {
            self.say(format!(
                "{} (reaction {total}) The {} lower their weapons.",
                entry.text, sc.encounters[&e].name
            ));
            self.end_combat(Outcome::Pacified);
            self.after_fight();
        } else {
            self.say(format!("(reaction {total}) They will not talk."));
        }
    }

    pub(super) fn combat_surrender(&mut self) {
        self.say("You throw down your weapons.".into());
        self.end_combat(Outcome::GroupSurrendered);
        self.after_fight();
    }

    /// Spec 8: every fight costs a flat 10 minutes.
    fn after_fight(&mut self) {
        if self.st.ended.is_none() {
            self.advance(10);
        }
    }

    /// 2d6 + the leader's Personality modifier on the reaction table.
    fn reaction_roll(&mut self) -> (i32, crate::tables::ReactionEntry) {
        let m = self
            .leader()
            .map(|i| self.st.group[i].modifier("Personality"))
            .unwrap_or(0);
        let total = self.rng.roll_expr("2d6").total + m;
        (total, reaction_for(total).clone())
    }

    /// Meeting an encounter outside combat: hostile ones attack, others roll
    /// a reaction (spec 8, items 2 and 3).
    pub(super) fn meet(&mut self, enc: &str) {
        self.st.encounters.get_mut(enc).unwrap().met = true;
        let attitude = self.st.encounters[enc].attitude.clone();
        if attitude == "hostile" {
            self.start_combat(&[enc.to_string()], "none");
            return;
        }
        let (total, entry) = self.reaction_roll();
        self.say(format!("(reaction {total}) {}", entry.text));
        self.st.encounters.get_mut(enc).unwrap().attitude = entry.attitude.clone();
        if entry.attitude == "hostile" {
            self.start_combat(&[enc.to_string()], "none");
        }
    }

    /// Talking to an encounter that is not an NPC.
    pub(super) fn parley_encounter(&mut self, enc: &str) {
        let sc = self.sc.clone();
        let es = &self.st.encounters[enc];
        if es.defeated() {
            self.say(format!(
                "The {} have nothing more to say.",
                sc.encounters[enc].name
            ));
            return;
        }
        if es.parley_rolls >= 2 {
            self.say("They are done talking.".into());
            return;
        }
        let es = self.st.encounters.get_mut(enc).unwrap();
        es.parley_rolls += 1;
        es.met = true;
        let (total, entry) = self.reaction_roll();
        self.say(format!("(reaction {total}) {}", entry.text));
        match entry.attitude.as_str() {
            "hostile" => self.start_combat(&[enc.to_string()], "none"),
            "indifferent" | "friendly" => {
                let es = self.st.encounters.get_mut(enc).unwrap();
                es.attitude = if entry.attitude == "friendly" {
                    "friendly".into()
                } else {
                    "neutral".into()
                };
                for f in es
                    .members
                    .iter_mut()
                    .filter(|f| f.status == FoeStatus::Alive)
                {
                    f.status = FoeStatus::Pacified;
                }
            }
            a => self.st.encounters.get_mut(enc).unwrap().attitude = a.to_string(),
        }
    }

    /// Spec 7.1: one 2d6 roll per follower against its morale score.
    pub(super) fn morale_check(&mut self, reason: &str) {
        let sc = self.sc.clone();
        let followers = self.followers();
        if followers.is_empty() {
            return;
        }
        let all_well = self
            .st
            .group
            .iter()
            .filter(|m| m.is_active_role())
            .all(|m| m.is_up() && m.hp * 2 >= m.max_hp);
        let leader_mod = self
            .leader()
            .map(|i| self.st.group[i].modifier("Personality"))
            .unwrap_or(0);
        let scene_mod: i32 = sc
            .scene(&self.st.scene)
            .map(|s| s.morale_modifiers.values().sum())
            .unwrap_or(0);
        let base =
            7 + i32::from(all_well) + leader_mod - i32::from(self.st.death_in_area) + scene_mod;
        let mut bolted = Vec::new();
        for i in followers {
            let score = (base + self.st.group[i].morale_bonus).clamp(2, 12);
            let roll = self.rng.roll_expr("2d6").total;
            let name = self.st.group[i].name.clone();
            if roll <= score {
                self.say(format!(
                    "({name} holds: morale 2d6 {roll} vs {score}, {})",
                    reason.replace('_', " ")
                ));
            } else {
                self.say(format!(
                    "{name} panics and bolts! (morale 2d6 {roll} vs {score})"
                ));
                bolted.push(self.st.group[i].id.clone());
            }
        }
        let refuge = self
            .st
            .last_safe_scene
            .clone()
            .unwrap_or_else(|| sc.start.scene.clone());
        for id in bolted {
            if let Some(i) = self.st.group.iter().position(|m| m.id == id) {
                let things: Vec<String> = self
                    .objects_of(i)
                    .iter()
                    .map(|o| self.sc.objects[o].name.clone())
                    .collect();
                if !things.is_empty() {
                    let name = self.st.group[i].name.clone();
                    self.say(format!("{name} runs off with: {}.", things.join(", ")));
                }
            }
            self.st.group.retain(|m| m.id != id);
            if self.st.npc_scene.contains_key(&id) {
                self.st.npc_scene.insert(id, Some(refuge.clone()));
            }
        }
    }

    /// Add an NPC's character to the group.
    pub(super) fn join(&mut self, npc_id: &str, role: Role) {
        let sc = self.sc.clone();
        if self.st.group.iter().any(|m| m.id == npc_id) {
            return;
        }
        let Some(char_id) = sc.npc(npc_id).and_then(|n| n.character.clone()) else {
            return;
        };
        let def = &sc.characters[&char_id];
        let mut sheet = super::sheet_rng(self.seed, npc_id);
        let member = crate::party::from_character(&mut self.rng, &mut sheet, npc_id, def, role);
        self.say(format!(
            "{} joins the group as a {}.",
            member.name,
            member.role_name()
        ));
        self.st.group.push(member);
        self.st.npc_scene.insert(npc_id.to_string(), None);
    }

    pub(super) fn dismiss(&mut self, npc_id: &str) {
        if let Some(pos) = self
            .st
            .group
            .iter()
            .position(|m| m.id == npc_id && m.role != Role::Pc)
        {
            self.hand_back(pos);
            let m = self.st.group.remove(pos);
            self.say(format!("{} leaves the group.", m.name));
            self.st
                .npc_scene
                .insert(npc_id.to_string(), Some(self.st.scene.clone()));
        }
    }
}
