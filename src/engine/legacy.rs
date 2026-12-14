//! Legacy campaign (user decision): when the whole group falls, the world
//! stays as it is and a new group of 0-level PCs can come back to it.

use super::*;
use crate::engine::state::Loc;

/// The command that brings in the next group.
pub(super) fn is_new_group(input: &str) -> bool {
    let words: Vec<String> = input.split_whitespace().map(|w| w.to_lowercase()).collect();
    matches!(
        words
            .iter()
            .map(|w| w.as_str())
            .collect::<Vec<_>>()
            .as_slice(),
        ["new", "group"] | ["new", "party"] | ["next", "group"]
    )
}

impl Game {
    /// The game stopped because no active member of the group stands.
    pub fn group_fallen(&self) -> bool {
        self.st.ended.is_some()
            && !self
                .st
                .group
                .iter()
                .any(|m| m.is_active_role() && m.is_up())
    }

    /// Bring a new group into the same world. What the fallen group
    /// carried stays where it fell; followers who fled go home; the new PCs
    /// gather at the scenario's start.
    pub(super) fn new_group(&mut self) {
        let sc = self.sc.clone();
        let fell_at = self.st.scene.clone();
        let old = std::mem::take(&mut self.st.group);
        for m in &old {
            // [A] Carried objects stay where the group fell. Starting gear is
            // text only (no objects), so it is lost with its owner.
            for loc in self.st.object_loc.values_mut() {
                if matches!(loc, Loc::Member(id) if *id == m.id) {
                    *loc = Loc::Scene(fell_at.clone());
                }
            }
            // [A] Followers who fled go back where they were found; fallen
            // hirelings and followers are gone.
            if m.role == Role::Follower && m.is_up() {
                let home = sc.npc(&m.id).and_then(|n| n.scene.clone());
                self.st.npc_scene.insert(m.id.clone(), home);
            }
            self.st.fallen.push(m.name.clone());
        }
        self.st.groups += 1;
        let mut sheet = sheet_rng(self.seed, &format!("pcs{}", self.st.groups));
        let fallen = self.st.fallen.clone();
        let settings = self.settings.clone();
        self.st.group = roll_pcs(&sc, &mut self.rng, &mut sheet, &settings, &fallen);
        self.st.ended = None;
        self.st.mode = Mode::Exploration;
        self.st.combat = None;
        self.st.pending = None;
        self.st.pending_camp = false;
        self.st.light_on = sc.start.light.as_deref() == Some("lit");
        self.st.previous_scene = None;
        self.st.death_in_area = false;
        self.st.morale_done.clear();
        // [A] The new group arrives at once: no time passes, so the
        // scenario's clock (deadlines, torches, encounters) carries on.
        self.say(format!(
            "Word of the lost group spreads. A new group gathers (group {}):",
            self.st.groups
        ));
        let roster: Vec<String> = self.st.group.iter().map(roster_line).collect();
        for line in roster {
            self.say(line);
        }
        let start = sc.start.scene.clone();
        self.enter_scene(&start, None);
    }
}
