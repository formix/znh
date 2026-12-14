//! The interpreter: game state, exploration loop, triggers and effects.
//!
//! `Game::command` takes one line of player input and returns the text to
//! show. Every accepted line goes into a journal; a save is the scenario id,
//! the seed and that journal, so loading replays the game exactly.

mod actions;
mod combat;
mod cond;
mod effects;
mod legacy;
mod load;
pub mod state;
mod sword;
mod time;

pub use state::*;
pub use sword::WeaponBonus;

use crate::dice::Rng;
use crate::parser::Parser;
use crate::party::{Member, Status, generate_pc};
use crate::scenario::validate::parse_clock;
use crate::scenario::{Home, Role, Scenario, Sense, Text, base_id};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub struct Game {
    sc: Rc<Scenario>,
    pub st: State,
    rng: Rng,
    parser: Rc<Parser>,
    out: Vec<String>,
    seed: u64,
    settings: crate::Settings,
    journal: Vec<String>,
    depth: u32,
    /// True while a trap trigger (one with `rearm`) runs its effects.
    trap_context: bool,
    /// Rolling to disarm a trap (an interaction with a `disable` effect):
    /// Fox's cunning applies.
    disarm_context: bool,
    /// The object an interaction's `with` matched, for `remove: $with`.
    with_obj: Option<String>,
    /// The amount a `with: money` interaction was given, in copper.
    with_money: Option<i64>,
    /// An amount of money the current command names (`offer 2 silver`).
    cmd_money: Option<i64>,
}

impl Game {
    /// Set up a new game with the default settings. Call `start` to get
    /// the opening text.
    pub fn new(sc: Scenario, seed: u64) -> Game {
        Game::with_settings(sc, seed, crate::Settings::default())
    }

    /// Set up a new game under the given game (campaign) settings.
    pub fn with_settings(sc: Scenario, seed: u64, settings: crate::Settings) -> Game {
        let sc = Rc::new(sc);
        let mut verbs: Vec<&str> = Vec::new();
        for o in sc.objects.values() {
            for i in &o.interactions {
                verbs.extend(i.verbs.iter().map(|v| v.as_str()));
            }
        }
        let parser = Rc::new(Parser::new(verbs));
        let mut rng = Rng::new(seed);
        let start_minute = sc
            .start
            .time
            .as_deref()
            .and_then(parse_clock)
            .unwrap_or(8 * 60);

        let mut object_loc = BTreeMap::new();
        let mut object_state = BTreeMap::new();
        for (id, o) in &sc.objects {
            let loc = match &sc.object_home[id] {
                Home::Scene(s) => Loc::Scene(s.clone()),
                _ => Loc::Nowhere,
            };
            object_loc.insert(id.clone(), loc);
            object_state.insert(id.clone(), o.state.clone().into_iter().collect());
        }

        let mut placed: BTreeMap<String, String> = BTreeMap::new();
        for s in &sc.scenes {
            for p in &s.encounters {
                placed.insert(p.encounter.clone(), s.id.clone());
            }
        }
        let mut encounters = BTreeMap::new();
        for (id, e) in &sc.encounters {
            let mut members = Vec::new();
            for m in &e.members {
                let c = &sc.creatures[&m.creature];
                for i in 0..m.count.unwrap_or(1) {
                    let hp = match (c.hp, &c.hd) {
                        (Some(hp), _) => hp,
                        (None, Some(hd)) => rng.roll_expr(hd).total.max(1),
                        _ => 1,
                    };
                    let name = match (&m.name, m.count.unwrap_or(1)) {
                        (Some(n), _) => n.clone(),
                        (None, 1) => c.name.clone(),
                        (None, _) => format!("{} {}", c.name, i + 1),
                    };
                    members.push(Foe {
                        name,
                        creature: m.creature.clone(),
                        hp,
                        status: FoeStatus::Alive,
                    });
                }
            }
            encounters.insert(
                id.clone(),
                EncounterState {
                    scene: placed.get(id).cloned(),
                    attitude: e.attitude.clone(),
                    members,
                    parley_rolls: 0,
                    met: false,
                },
            );
        }

        let npc_scene = sc
            .npcs
            .iter()
            .map(|n| (n.id.clone(), n.scene.clone()))
            .collect();
        let mut sheet = sheet_rng(seed, "pcs");
        let group = roll_pcs(&sc, &mut rng, &mut sheet, &settings, &[]);

        let st = State {
            now: start_minute,
            start_minute,
            scene: sc.start.scene.clone(),
            previous_scene: None,
            last_safe_scene: None,
            mode: Mode::Exploration,
            combat: None,
            flags: sc.flags.clone(),
            counters: sc
                .counters
                .iter()
                .map(|(k, c)| (k.clone(), c.value))
                .collect(),
            object_state,
            object_loc,
            revealed: BTreeSet::new(),
            concealed: BTreeSet::new(),
            descriptions: BTreeMap::new(),
            scene_states: BTreeMap::new(),
            visited: BTreeSet::new(),
            encounters,
            group,
            npc_scene,
            fired: BTreeSet::new(),
            disabled: BTreeSet::new(),
            unarmed: BTreeMap::new(),
            random_counts: BTreeMap::new(),
            schedules: Vec::new(),
            light_on: sc.start.light.as_deref() == Some("lit"),
            loud: false,
            ended: None,
            morale_done: BTreeSet::new(),
            death_in_area: false,
            pending: None,
            pending_camp: false,
            sword_greeted: BTreeSet::new(),
            fallen: Vec::new(),
            groups: 1,
        };
        Game {
            sc,
            st,
            rng,
            parser,
            out: Vec::new(),
            seed,
            settings,
            journal: Vec::new(),
            depth: 0,
            trap_context: false,
            disarm_context: false,
            with_obj: None,
            with_money: None,
            cmd_money: None,
        }
    }

    /// Opening text: title, the group, and the first scene.
    pub fn start(&mut self) -> Vec<String> {
        let sc = self.sc.clone();
        self.say(format!("*** {} ***", sc.title));
        self.say("Your group:".to_string());
        let roster: Vec<String> = self.st.group.iter().map(roster_line).collect();
        for line in roster {
            self.say(line);
        }
        self.say("Type `help` for commands.".to_string());
        let start = sc.start.scene.clone();
        self.enter_scene(&start, None);
        std::mem::take(&mut self.out)
    }

    /// Run one line of player input.
    pub fn command(&mut self, input: &str) -> Vec<String> {
        let input = input.trim();
        if input.is_empty() {
            return vec![];
        }
        self.journal.push(input.to_string());
        if self.group_fallen() && legacy::is_new_group(input) {
            self.new_group();
        } else if self.st.ended.is_some() {
            self.say("The game is over.".to_string());
            if self.group_fallen() {
                self.say("(`new group` brings fresh adventurers into this world.)".into());
            }
        } else {
            self.run_command(input);
        }
        std::mem::take(&mut self.out)
    }

    /// Rebuild a game from its seed and journal (loading a save).
    pub fn replay(sc: Scenario, seed: u64, journal: &[String]) -> Game {
        Game::replay_with(sc, seed, crate::Settings::default(), journal)
    }

    /// Rebuild a game played under the given settings.
    pub fn replay_with(
        sc: Scenario,
        seed: u64,
        settings: crate::Settings,
        journal: &[String],
    ) -> Game {
        let mut g = Game::with_settings(sc, seed, settings);
        g.start();
        for line in journal {
            g.command(line);
        }
        g
    }

    /// Describe the current scene without recording a command.
    pub fn look(&mut self) -> Vec<String> {
        self.describe_scene(false);
        std::mem::take(&mut self.out)
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The game settings this game was started with.
    pub fn settings(&self) -> &crate::Settings {
        &self.settings
    }

    pub fn journal(&self) -> &[String] {
        &self.journal
    }

    pub fn scenario(&self) -> &Scenario {
        &self.sc
    }

    pub fn ended(&self) -> Option<&str> {
        self.st.ended.as_deref()
    }

    pub fn in_combat(&self) -> bool {
        self.st.mode == Mode::Combat
    }

    // -- output -------------------------------------------------------------

    fn say(&mut self, text: String) {
        self.out.push(text);
    }

    /// Render a text with the group's current senses and substitutions.
    fn render(&self, text: &Text) -> String {
        let raw = text.get(self.sense()).to_string();
        self.substitute(&raw)
    }

    fn substitute(&self, raw: &str) -> String {
        if !raw.contains('{') {
            return raw.to_string();
        }
        let mut out = String::new();
        let mut rest = raw;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let Some(close) = rest[open..].find('}') else {
                out.push_str(&rest[open..]);
                return out;
            };
            let key = &rest[open + 1..open + close];
            let value = if let Some(f) = key.strip_prefix("flag.") {
                Some(self.st.flag(f).to_string())
            } else if let Some(c) = key.strip_prefix("counter.") {
                Some(self.st.counters.get(c).copied().unwrap_or(0).to_string())
            } else if let Some(sk) = key.strip_prefix("state.") {
                // `{state.brazier.fuel}`: an object's state value.
                sk.split_once('.').and_then(|(o, k)| {
                    self.st
                        .object_state
                        .get(o)
                        .and_then(|m| m.get(k))
                        .map(|v| match v {
                            serde_json::Value::String(s) => s.clone(),
                            other => other.to_string(),
                        })
                })
            } else if key == "pc.leader" {
                self.leader().map(|i| self.st.group[i].name.clone())
            } else {
                None
            };
            match value {
                Some(v) => out.push_str(&v),
                None => out.push_str(&rest[open..=open + close]),
            }
            rest = &rest[open + close + 1..];
        }
        out.push_str(rest);
        out
    }

    // -- senses and light ------------------------------------------------------

    fn has_light_source(&self) -> bool {
        let sc = &self.sc;
        self.st.object_loc.keys().any(|id| {
            self.st.carried(id)
                && sc.objects[id]
                    .rules
                    .get("light_source")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
        }) || self.st.group.iter().any(|m| {
            m.is_up()
                && (m.capacities.iter().any(|c| c == "torchbearer")
                    || m.gear.iter().any(|g| {
                        g.to_lowercase().contains("torch") || g.to_lowercase().contains("lantern")
                    }))
        })
    }

    fn scene_lit(&self) -> bool {
        let scene_lit = self.sc.scene(&self.st.scene).map(|s| {
            self.st
                .scene_states
                .get(&s.id)
                .and_then(|state| s.states.get(state))
                .and_then(|st| st.lit)
                .unwrap_or(s.lit)
        });
        scene_lit.unwrap_or(true) || (self.st.light_on && self.has_light_source())
    }

    fn sense(&self) -> Sense {
        if self.scene_lit() {
            Sense::Light
        } else if self
            .st
            .group
            .iter()
            .any(|m| m.is_up() && m.is_active_role() && m.infravision())
        {
            Sense::Infravision
        } else {
            Sense::Touch
        }
    }

    // -- the group -------------------------------------------------------------

    /// Index of the leader: the first active member standing.
    fn leader(&self) -> Option<usize> {
        self.st
            .group
            .iter()
            .position(|m| m.is_active_role() && m.is_up())
    }

    fn active_up(&self) -> Vec<usize> {
        (0..self.st.group.len())
            .filter(|i| self.st.group[*i].is_active_role() && self.st.group[*i].is_up())
            .collect()
    }

    fn followers(&self) -> Vec<usize> {
        (0..self.st.group.len())
            .filter(|i| self.st.group[*i].role == Role::Follower && self.st.group[*i].is_up())
            .collect()
    }

    // -- visibility ------------------------------------------------------------

    fn visible(&self, id: &str) -> bool {
        let hidden = self
            .sc
            .objects
            .get(id)
            .map(|o| o.hidden.is_some())
            .or_else(|| self.sc.transition(id).map(|t| t.hidden.is_some()))
            .unwrap_or(false);
        if hidden {
            self.st.revealed.contains(id)
        } else {
            !self.st.concealed.contains(id)
        }
    }

    /// Objects the group can see in the current scene.
    /// Things in the scene, and what its containers hold.
    fn scene_objects(&self) -> Vec<String> {
        let here = Loc::Scene(self.st.scene.clone());
        let top: Vec<String> = self
            .st
            .object_loc
            .iter()
            .filter(|(id, loc)| **loc == here && self.visible(id))
            .map(|(id, _)| id.clone())
            .collect();
        let inside: Vec<String> = top.iter().flat_map(|c| self.contents(c)).collect();
        top.into_iter().chain(inside).collect()
    }

    pub(crate) fn is_container(&self, id: &str) -> bool {
        self.sc
            .objects
            .get(id)
            .is_some_and(|o| o.rules.get("container").and_then(|v| v.as_bool()) == Some(true))
    }

    /// What a container holds (spec 5.3).
    pub(crate) fn contents(&self, container: &str) -> Vec<String> {
        self.st
            .object_loc
            .iter()
            .filter(|(_, l)| matches!(l, Loc::In(c) if c == container))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// "In it: the bundle of kindling and the old coins." or `None`.
    pub(crate) fn contents_line(&self, container: &str) -> Option<String> {
        let names: Vec<String> = self
            .contents(container)
            .iter()
            .map(|id| format!("the {}", self.sc.objects[id].name))
            .collect();
        match names.len() {
            0 => None,
            1 => Some(format!("In it: {}.", names[0])),
            n => Some(format!(
                "In it: {} and {}.",
                names[..n - 1].join(", "),
                names[n - 1]
            )),
        }
    }

    fn carried_objects(&self) -> Vec<String> {
        self.st
            .object_loc
            .keys()
            .filter(|id| self.st.carried(id))
            .cloned()
            .collect()
    }

    /// Encounters standing in the current scene.
    fn encounters_here(&self) -> Vec<String> {
        self.st
            .encounters
            .iter()
            .filter(|(_, e)| e.scene.as_deref() == Some(&self.st.scene))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// NPCs standing in the current scene and not in the group.
    fn npcs_here(&self) -> Vec<String> {
        self.st
            .npc_scene
            .iter()
            .filter(|(_, s)| s.as_deref() == Some(&self.st.scene))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Exits from the current scene: (transition id, destination).
    fn exits(&self) -> Vec<(String, String)> {
        let here = &self.st.scene;
        let mut v = Vec::new();
        for t in &self.sc.transitions {
            if !self.visible(&t.id) {
                continue;
            }
            if &t.from == here {
                v.push((t.id.clone(), t.to.clone()));
            } else if &t.to == here && !t.one_way {
                v.push((t.id.clone(), t.from.clone()));
            }
        }
        v
    }

    // -- describing ----------------------------------------------------------

    fn describe_scene(&mut self, first_visit: bool) {
        let sc = self.sc.clone();
        let Some(scene) = sc.scene(&self.st.scene) else {
            return;
        };
        let sense = self.sense();
        let mut head = format!("== {} ==", scene.name);
        if sense != Sense::Light {
            head.push_str(if sense == Sense::Infravision {
                " (dark: infravision)"
            } else {
                " (dark: by touch)"
            });
        }
        self.say(head);
        if first_visit && let Some(t) = &scene.first_visit {
            let s = self.render(t);
            self.say(s);
        }
        let desc = self
            .st
            .scene_states
            .get(&scene.id)
            .and_then(|state| scene.states.get(state))
            .and_then(|s| s.description.as_ref())
            .or(scene.description.as_ref());
        if let Some(t) = desc {
            let s = self.render(t);
            self.say(s);
        }
        let mut exits = Vec::new();
        for (tid, _) in self.exits() {
            let t = sc.transition(&tid).unwrap();
            if let Some(end) = t.ends.get(&self.st.scene) {
                let name = end
                    .direction
                    .clone()
                    .or_else(|| end.words.first().cloned())
                    .unwrap_or(tid.clone());
                exits.push(name);
            }
        }
        if !exits.is_empty() {
            self.say(format!("Exits: {}.", exits.join(", ")));
        }
        let items: Vec<String> = self
            .scene_objects()
            .iter()
            // Only what lies about, not what containers hold.
            .filter(|id| {
                sc.objects[*id].portable
                    && self.st.object_loc.get(*id) == Some(&Loc::Scene(self.st.scene.clone()))
            })
            .map(|id| sc.objects[id].name.clone())
            .collect();
        if !items.is_empty() {
            self.say(format!("You see: {}.", items.join(", ")));
        }
        let npcs: Vec<String> = self.npcs_here().iter().map(|n| self.npc_name(n)).collect();
        if !npcs.is_empty() {
            self.say(format!("People here: {}.", npcs.join(", ")));
        }
        // Encounters are listed once met; until then the scene text tells.
        for e in self.encounters_here() {
            let es = &self.st.encounters[&e];
            if es.met && !es.defeated() && self.npc_for_encounter(&e).is_none() {
                let alive = es
                    .members
                    .iter()
                    .filter(|m| m.status == FoeStatus::Alive)
                    .count();
                self.say(format!(
                    "{}: {alive} here.",
                    capital(&sc.encounters[&e].name)
                ));
            }
        }
    }

    fn npc_for_encounter(&self, enc: &str) -> Option<String> {
        self.sc
            .npcs
            .iter()
            .find(|n| n.encounter.as_deref() == Some(enc))
            .map(|n| n.id.clone())
    }

    fn npc_name(&self, id: &str) -> String {
        let sc = &self.sc;
        let Some(n) = sc.npc(id) else {
            return id.to_string();
        };
        if let Some(c) = &n.character {
            return sc
                .characters
                .get(c)
                .and_then(|c| c.name.clone())
                .unwrap_or_else(|| crate::party::capitalize(c));
        }
        if let Some(e) = &n.encounter {
            return sc.encounters[e].name.clone();
        }
        id.to_string()
    }

    /// Move the group into a scene: area bookkeeping, description, passive
    /// perception and `enter` triggers.
    fn enter_scene(&mut self, id: &str, via: Option<&str>) {
        let sc = self.sc.clone();
        let old_area = sc.scene(&self.st.scene).and_then(|s| s.area.clone());
        let new_scene = sc.scene(id).expect("validated scene");
        if self.st.visited.contains(&self.st.scene) && self.st.scene != id {
            self.st.previous_scene = Some(self.st.scene.clone());
        }
        self.st.scene = id.to_string();
        if old_area != new_scene.area {
            self.leave_area(old_area.as_deref());
        }
        if new_scene.safe {
            self.st.last_safe_scene = Some(id.to_string());
        }
        let first = self.st.visited.insert(id.to_string());
        self.describe_scene(first);
        self.passive_perception();
        self.fire(
            effects::Event::new(crate::scenario::EventKind::Enter)
                .scene(id)
                .via(via),
        );
    }

    fn leave_area(&mut self, old_area: Option<&str>) {
        self.st.morale_done.clear();
        self.st.death_in_area = false;
        // Manual traps re-arm once the group leaves their area (spec 6.5).
        let rearmed: Vec<String> = self
            .st
            .unarmed
            .iter()
            .filter(
                |(_, u)| matches!(u, Unarmed::Manual { area, .. } if area.as_deref() == old_area),
            )
            .map(|(id, _)| id.clone())
            .collect();
        for id in rearmed {
            self.st.unarmed.remove(&id);
        }
    }

    /// Members whose race grants a passive chance notice hidden things.
    fn passive_perception(&mut self) {
        let sc = self.sc.clone();
        let mut hidden: Vec<(String, String, crate::scenario::Passive)> = Vec::new();
        let here = self.st.scene.clone();
        for id in self
            .st
            .object_loc
            .iter()
            .filter(|(_, l)| **l == Loc::Scene(here.clone()))
            .map(|(id, _)| id.clone())
        {
            let o = &sc.objects[&id];
            if let Some(p) = o.hidden.as_ref().and_then(|h| h.passive.clone())
                && !self.st.revealed.contains(&id)
            {
                hidden.push((id.clone(), o.name.clone(), p));
            }
        }
        for t in &sc.transitions {
            if (t.from == here || t.to == here)
                && !self.st.revealed.contains(&t.id)
                && let Some(p) = t.hidden.as_ref().and_then(|h| h.passive.clone())
            {
                hidden.push((t.id.clone(), "a hidden way".into(), p));
            }
        }
        for (id, name, passive) in hidden {
            let lookers: Vec<usize> = self
                .active_up()
                .into_iter()
                .filter(|i| passive.races.contains(&self.st.group[*i].race))
                .collect();
            for i in lookers {
                let m = &self.st.group[i];
                let (mname, mmod) = (m.name.clone(), m.modifier("Personality"));
                let roll = self.rng.die(20);
                if roll + mmod >= passive.dc {
                    self.say(format!(
                        "{mname} notices something: {name}. (passive d20 {roll}{mmod:+} vs {})",
                        passive.dc
                    ));
                    self.st.revealed.insert(id.clone());
                    break;
                }
            }
        }
    }

    fn member_down(&mut self, i: usize) {
        let m = &mut self.st.group[i];
        if m.status == Status::Ok && m.hp <= 0 {
            m.status = Status::Down;
            let name = m.name.clone();
            let active = m.is_active_role();
            self.say(format!("{name} falls!"));
            if active {
                self.st.death_in_area = true;
            }
        }
    }
}

fn capital(s: &str) -> String {
    crate::party::capitalize(s)
}

/// The scenario's random 0-level PCs. Names never repeat each other, the
/// scenario's people or `also_taken` (fallen groups).
pub(crate) fn roll_pcs(
    sc: &Scenario,
    rng: &mut Rng,
    sheet: &mut Rng,
    settings: &crate::Settings,
    also_taken: &[String],
) -> Vec<Member> {
    let pcs = sc.party.pcs.as_ref().map(|p| p.count).unwrap_or(4);
    let reserved: Vec<String> = sc
        .characters
        .iter()
        .map(|(id, c)| {
            c.name
                .clone()
                .unwrap_or_else(|| crate::party::capitalize(id))
        })
        .chain(sc.npcs.iter().map(|n| crate::party::capitalize(&n.id)))
        .chain(also_taken.iter().cloned())
        .collect();
    let mut group: Vec<Member> = Vec::new();
    for i in 0..pcs as usize {
        let taken: Vec<String> = group
            .iter()
            .map(|m| m.name.clone())
            .chain(reserved.iter().cloned())
            .collect();
        // The minimum total modifier is a campaign rule: game settings.
        group.push(generate_pc(
            rng,
            sheet,
            i,
            &taken,
            settings.min_total_modifier,
        ));
    }
    group
}

/// A generator for character sheet rolls (birth augur, starting equipment),
/// apart from the game's dice so that adding them did not change the rolls
/// that older saves replay.
pub(crate) fn sheet_rng(seed: u64, key: &str) -> Rng {
    // FNV-1a of the key, mixed into the seed.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    Rng::new(seed ^ h ^ 0x5348_4545_545f_5243)
}

pub fn roster_line(m: &Member) -> String {
    let mut s = format!(
        "  {} ({} {} {}, {}, {}) hp {}/{}",
        m.name,
        m.role_name(),
        m.race,
        m.occupation.to_lowercase(),
        m.alignment,
        m.status_text(),
        m.hp,
        m.max_hp
    );
    if !m.capacities.is_empty() {
        s.push_str(&format!(" [{}]", m.capacities.join(", ")));
    }
    s
}

impl Member {
    pub fn status_text(&self) -> &'static str {
        match self.status {
            Status::Ok => "up",
            Status::Down => "down",
            Status::Dead => "dead",
        }
    }
}

impl Game {
    /// For a `copies` object already somewhere, a fresh copy (`kindling#2`);
    /// otherwise the object itself.
    pub(crate) fn instance_for_new(&mut self, id: &str) -> String {
        let Some(def) = self.sc.objects.get(id) else {
            return id.to_string();
        };
        let placed = !matches!(self.st.object_loc.get(id), None | Some(Loc::Nowhere));
        if !def.copies || !placed {
            return id.to_string();
        }
        // Reuse a used-up copy before making a new one.
        let mut n = 2;
        loop {
            let cid = format!("{id}#{n}");
            match (
                self.sc.objects.contains_key(&cid),
                self.st.object_loc.get(&cid),
            ) {
                (true, None | Some(Loc::Nowhere)) => return cid,
                (true, _) => n += 1,
                (false, _) => {
                    let mut copy = def.clone();
                    copy.id = cid.clone();
                    let state: BTreeMap<_, _> = copy.state.clone().into_iter().collect();
                    Rc::make_mut(&mut self.sc).objects.insert(cid.clone(), copy);
                    self.st.object_state.insert(cid.clone(), state);
                    return cid;
                }
            }
        }
    }

    /// The object, or for a `copies` object, a copy the group carries.
    pub(crate) fn instance_held(&self, id: &str) -> String {
        if self.st.carried(id) {
            return id.to_string();
        }
        self.st
            .object_loc
            .keys()
            .find(|k| base_id(k) == id && self.st.carried(k))
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }
}

impl Game {
    /// Money the group can spend: everyone's but the hirelings' (spec 7.4).
    pub(crate) fn spendable_money(&self) -> i64 {
        self.st
            .group
            .iter()
            .filter(|m| m.role != Role::Hireling && m.status != Status::Dead)
            .map(|m| m.money)
            .sum()
    }

    /// Pay from the first member in marching order onward, never from a
    /// hireling. Returns false (and pays nothing) if the group is short.
    pub(crate) fn pay(&mut self, cp: i64) -> bool {
        if cp > self.spendable_money() {
            return false;
        }
        let mut left = cp;
        for m in self.st.group.iter_mut() {
            if left == 0 {
                break;
            }
            if m.role == Role::Hireling || m.status == Status::Dead {
                continue;
            }
            let take = m.money.min(left);
            m.money -= take;
            left -= take;
        }
        true
    }
}
