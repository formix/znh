//! Events, triggers (spec 6.1, 6.2, 6.5) and effects (spec 6.4).

use super::cond::{EvalCtx, matches_filter};
use super::*;
use crate::scenario::Branch;
use crate::scenario::{Effect, EventKind, OneOrMany, Outcome, Rearm, Trigger, Who};

const MAX_DEPTH: u32 = 24;

#[derive(Debug, Clone)]
pub struct Event {
    pub kind: EventKind,
    pub scene: Option<String>,
    pub via: Option<String>,
    pub object: Option<String>,
    pub encounter: Option<String>,
    pub outcome: Option<Outcome>,
    pub topic: Option<String>,
    pub name: Option<String>,
    pub interaction: Option<String>,
}

impl Event {
    pub fn new(kind: EventKind) -> Event {
        Event {
            kind,
            scene: None,
            via: None,
            object: None,
            encounter: None,
            outcome: None,
            topic: None,
            name: None,
            interaction: None,
        }
    }
    pub fn scene(mut self, s: &str) -> Event {
        self.scene = Some(s.to_string());
        self
    }
    pub fn via(mut self, v: Option<&str>) -> Event {
        self.via = v.map(String::from);
        self
    }
    pub fn object(mut self, o: &str) -> Event {
        self.object = Some(o.to_string());
        self
    }
    pub fn encounter(mut self, e: &str) -> Event {
        self.encounter = Some(e.to_string());
        self
    }
    pub fn outcome(mut self, o: Outcome) -> Event {
        self.outcome = Some(o);
        self
    }
    pub fn topic(mut self, t: &str) -> Event {
        self.topic = Some(t.to_string());
        self
    }
    pub fn name(mut self, n: &str) -> Event {
        self.name = Some(n.to_string());
        self
    }
    pub fn interaction(mut self, i: &str) -> Event {
        self.interaction = Some(i.to_string());
        self
    }
}

fn filter_ok<T: PartialEq>(filter: &Option<OneOrMany<T>>, value: &Option<T>) -> bool {
    match (filter, value) {
        (None, _) => true,
        (Some(f), Some(v)) => f.contains(v),
        (Some(_), None) => false,
    }
}

impl Game {
    /// Triggers that can hear events now: the current scene's, the global
    /// ones, then the endings.
    pub(super) fn live_triggers(&self) -> Vec<Trigger> {
        let sc = &self.sc;
        let mut v: Vec<Trigger> = sc
            .scene(&self.st.scene)
            .map(|s| s.triggers.clone())
            .unwrap_or_default();
        v.extend(sc.triggers.iter().cloned());
        v.extend(sc.endings.iter().cloned());
        v
    }

    pub(super) fn armed(&self, t: &Trigger) -> bool {
        !(t.once && self.st.fired.contains(&t.id))
            && !self.st.disabled.contains(&t.id)
            && !self.st.unarmed.contains_key(&t.id)
    }

    /// Fire an event at every live trigger it matches.
    pub(super) fn fire(&mut self, ev: Event) {
        if self.depth > MAX_DEPTH {
            self.say("[engine: trigger chain too deep, stopped]".into());
            return;
        }
        let ev_scene = ev.scene.clone().or_else(|| Some(self.st.scene.clone()));
        for t in self.live_triggers() {
            if self.st.ended.is_some() {
                return;
            }
            if t.on != ev.kind || !self.armed(&t) {
                continue;
            }
            if !filter_ok(&t.scene, &ev_scene)
                || !filter_ok(&t.via, &ev.via)
                || !filter_ok(&t.object, &ev.object)
                || !filter_ok(&t.encounter, &ev.encounter)
                || !filter_ok(&t.outcome, &ev.outcome)
                || !filter_ok(&t.topic, &ev.topic)
                || !filter_ok(&t.name, &ev.name)
                || !filter_ok(&t.interaction, &ev.interaction)
            {
                continue;
            }
            if let Some(who) = &t.triggered_by
                && !self.anyone_matches(who)
            {
                continue;
            }
            self.run_trigger(&t);
        }
    }

    /// Conditions, then effects or the `else` branch; then once/rearm.
    pub(super) fn run_trigger(&mut self, t: &Trigger) {
        let mut ctx = EvalCtx::default();
        let ok = match &t.cond {
            Some(c) => self.eval(c, &mut ctx),
            None => true,
        };
        let branch = if ok {
            Some(Branch {
                text: t.text.clone(),
                effects: t.effects.clone(),
            })
        } else {
            t.otherwise.clone()
        };
        let Some(branch) = branch else { return };
        if t.once {
            self.st.fired.insert(t.id.clone());
        }
        if let Some(r) = &t.rearm {
            let un = match r {
                Rearm::Rounds { rounds: 0 } => None,
                // No combat rounds yet: [A] a round-based re-arm waits one turn.
                Rearm::Rounds { .. } => Some(Unarmed::At(self.st.now + 10)),
                Rearm::Minutes { minutes } => Some(Unarmed::At(self.st.now + minutes)),
                Rearm::Word(_) => Some(Unarmed::Manual {
                    area: self.current_area(),
                    per_turn: 0.10,
                    turns: 0,
                }),
                Rearm::Manual { manual } => Some(Unarmed::Manual {
                    area: self.current_area(),
                    per_turn: manual.per_turn,
                    turns: 0,
                }),
            };
            if let Some(u) = un {
                self.st.unarmed.insert(t.id.clone(), u);
            }
        }
        let was_trap = self.trap_context;
        self.trap_context = t.rearm.is_some();
        self.depth += 1;
        self.run_branch(&branch);
        self.depth -= 1;
        self.trap_context = was_trap;
    }

    pub(super) fn run_branch(&mut self, b: &Branch) {
        if let Some(t) = &b.text {
            let s = self.render(t);
            self.say(s);
        }
        self.run_effects(&b.effects);
    }

    pub(super) fn current_area(&self) -> Option<String> {
        self.sc.scene(&self.st.scene).and_then(|s| s.area.clone())
    }

    pub(super) fn run_effects(&mut self, effects: &[Effect]) {
        for e in effects {
            if self.st.ended.is_some() {
                return;
            }
            self.run_effect(e);
        }
    }

    fn set_flag(&mut self, name: &str, value: bool) {
        let old = self.st.flag(name);
        self.st.flags.insert(name.to_string(), value);
        if old != value {
            self.fire(Event::new(EventKind::Flag).name(name));
        }
    }

    fn run_effect(&mut self, e: &Effect) {
        let sc = self.sc.clone();
        match e {
            Effect::Message(t) => {
                let s = self.render(t);
                self.say(s);
            }
            Effect::SetFlag(f) => self.set_flag(f, true),
            Effect::ClearFlag(f) => self.set_flag(f, false),
            Effect::Add(m) => {
                for (name, n) in m {
                    let old = self.st.counters.get(name).copied().unwrap_or(0);
                    let new = old + n;
                    self.st.counters.insert(name.clone(), new);
                    let thresholds = sc
                        .counters
                        .get(name)
                        .map(|c| c.thresholds.clone())
                        .unwrap_or_default();
                    if thresholds
                        .iter()
                        .any(|t| (old < *t && new >= *t) || (old >= *t && new < *t))
                    {
                        self.fire(Event::new(EventKind::Counter).name(name));
                    }
                }
            }
            Effect::SetState(m) => {
                for (key, v) in m {
                    if let Some((obj, k)) = key.split_once('.') {
                        // `"$with"` stores the name of the object `with` matched.
                        let v = match (v.as_str(), &self.with_obj) {
                            (Some(crate::scenario::WITH_REF), Some(w)) => {
                                serde_json::Value::String(self.sc.objects[w].name.clone())
                            }
                            _ => v.clone(),
                        };
                        self.st
                            .object_state
                            .entry(obj.to_string())
                            .or_default()
                            .insert(k.to_string(), v);
                    }
                }
            }
            Effect::SetDescription(m) => {
                for (obj, t) in m {
                    self.st.descriptions.insert(obj.clone(), t.clone());
                }
            }
            Effect::SetSceneState(m) => {
                for (s, state) in m {
                    self.st.scene_states.insert(s.clone(), state.clone());
                }
            }
            Effect::Reveal(id) => {
                self.st.revealed.insert(id.clone());
                self.st.concealed.remove(id);
            }
            Effect::Hide(id) => {
                self.st.revealed.remove(id);
                self.st.concealed.insert(id.clone());
            }
            Effect::Spawn(id) => {
                let id = &self.instance_for_new(id);
                self.st
                    .object_loc
                    .insert(id.clone(), Loc::Scene(self.st.scene.clone()));
                self.st.revealed.insert(id.clone());
                self.st.concealed.remove(id);
            }
            Effect::Remove(id) => {
                let id = if id == crate::scenario::WITH_REF {
                    match self.with_obj.clone() {
                        Some(w) => w,
                        None => return,
                    }
                } else {
                    self.instance_held(id)
                };
                self.st.object_loc.insert(id, Loc::Nowhere);
            }
            Effect::MoveItem(m) => {
                let object = if m.object == crate::scenario::WITH_REF {
                    match self.with_obj.clone() {
                        Some(w) => w,
                        None => return,
                    }
                } else {
                    self.instance_held(&m.object)
                };
                let loc = match m.to.as_str() {
                    "group" => {
                        self.give_item(&object, None);
                        return;
                    }
                    "here" => Loc::Scene(self.st.scene.clone()),
                    s if self.is_container(s) => Loc::In(s.to_string()),
                    s => Loc::Scene(s.to_string()),
                };
                self.st.object_loc.insert(object, loc);
            }
            Effect::Ability(a) => {
                let who = a.who.clone().unwrap_or(Who::Word("each".into()));
                let Some(key) = crate::tables::ability_name(&a.name) else {
                    return;
                };
                for i in self.select(&who) {
                    let m = &mut self.st.group[i];
                    let v = m.abilities.entry(key.to_string()).or_insert(10);
                    *v = (*v + a.add).clamp(3, 18);
                    let line = format!(
                        "{} {} {} ({}).",
                        m.name,
                        if a.add >= 0 { "gains" } else { "loses" },
                        if a.add.abs() == 1 {
                            format!("1 {key}")
                        } else {
                            format!("{} {key}", a.add.abs())
                        },
                        *v
                    );
                    self.say(line);
                }
            }
            Effect::Pay(p) => {
                let cp = match p {
                    crate::scenario::PayArg::With(_) => self.with_money.unwrap_or(0),
                    crate::scenario::PayArg::Amount(m) => m.cp().unwrap_or(0),
                };
                if !self.pay(cp) {
                    let have = crate::scenario::money_text(self.spendable_money());
                    self.say(format!("The group can't pay that (it has {have})."));
                }
            }
            Effect::Empty(c) => {
                for id in self.contents(&c.container) {
                    let tagged = c
                        .tag
                        .as_ref()
                        .is_none_or(|t| self.sc.objects[&id].tags.contains(t));
                    if tagged {
                        self.st.object_loc.insert(id, Loc::Nowhere);
                    }
                }
            }
            Effect::GiveItem(g) => {
                let id = self.instance_for_new(g.object());
                self.give_item(&id, g.to())
            }
            Effect::Damage(d) => self.damage(d),
            Effect::Heal(h) => {
                let who = h.who.clone().unwrap_or(Who::Word("each".into()));
                let targets = match &who {
                    // Healing also reaches members who are down.
                    Who::Word(w) if w == "each" || w == "all" => (0..self.st.group.len())
                        .filter(|i| {
                            self.st.group[*i].status != crate::party::Status::Dead
                                && (w == "all" || self.st.group[*i].is_active_role())
                        })
                        .collect(),
                    _ => self.select(&who),
                };
                for i in targets {
                    let amount = self.rng.roll_expr(&h.dice).total.max(0);
                    let m = &mut self.st.group[i];
                    m.hp = (m.hp + amount).min(m.max_hp);
                    if m.hp > 0 && m.status == crate::party::Status::Down {
                        m.status = crate::party::Status::Ok;
                    }
                    let line = format!("{} recovers {amount} hp ({}/{}).", m.name, m.hp, m.max_hp);
                    self.say(line);
                }
            }
            Effect::Condition(c) => {
                let who = c.who.clone().unwrap_or(Who::Word("each".into()));
                for i in self.select(&who) {
                    self.st.group[i].conditions.push(c.name.clone());
                }
            }
            Effect::Douse(true) | Effect::Soak(true) => {
                if self.st.light_on {
                    self.st.light_on = false;
                    self.say("Your light goes out.".into());
                }
            }
            Effect::Loud(true) => self.st.loud = true,
            Effect::Douse(false) | Effect::Soak(false) | Effect::Loud(false) => {}
            Effect::MoveParty(s) => self.enter_scene(s, None),
            Effect::Advance(m) => self.advance(*m),
            Effect::StartCombat(s) => {
                self.start_combat(&s.encounters, s.surprise.as_deref().unwrap_or("none"))
            }
            Effect::MoveEncounter(m) => {
                let to = if m.to == "here" {
                    self.st.scene.clone()
                } else {
                    m.to.clone()
                };
                if let Some(es) = self.st.encounters.get_mut(&m.encounter) {
                    es.scene = Some(to);
                    for f in es.members.iter_mut() {
                        if f.status == FoeStatus::Fled {
                            f.status = FoeStatus::Alive;
                        }
                    }
                }
            }
            Effect::SetAttitude(s) => {
                if let Some(es) = self.st.encounters.get_mut(&s.encounter) {
                    es.attitude = s.attitude.clone();
                }
            }
            Effect::Recruit(n) => {
                let role = sc
                    .npc(n)
                    .and_then(|npc| {
                        npc.recruit
                            .as_ref()
                            .map(|r| r.role)
                            .or_else(|| npc.character.as_ref().map(|c| sc.characters[c].role))
                    })
                    .unwrap_or(Role::Follower);
                self.join(n, role);
            }
            Effect::Dismiss(n) => self.dismiss(n),
            Effect::Schedule(s) => {
                let first = s.after.or(s.every).unwrap_or(10);
                self.st.schedules.push(Scheduled {
                    next: self.st.now + first,
                    every: s.every,
                    until: s.until.clone(),
                    effects: s.effects.clone(),
                });
            }
            Effect::Rearm(t) => {
                self.st.disabled.remove(t);
                self.st.unarmed.remove(t);
            }
            Effect::Disable(t) => {
                self.st.disabled.insert(t.clone());
            }
            Effect::SwordSays(w) => self.sword_says(&w.object, &w.text),
            Effect::Morale(m) => {
                if let Some(member) = self.st.group.iter_mut().find(|g| g.id == m.npc) {
                    member.morale_bonus += m.add;
                }
            }
            Effect::End(id) => {
                self.st.ended = Some(id.clone());
                self.say(format!("*** THE END ({id}) ***"));
            }
        }
    }

    fn damage(&mut self, d: &crate::scenario::DamageSpec) {
        let who = d.who.clone().unwrap_or(Who::Word("each".into()));
        let mut targets = self.select(&who);
        // Followers in a trap roll percentile dice to be caught (spec 6.6).
        let follower_chance = if self.trap_context {
            Some(d.followers.unwrap_or(0.10))
        } else {
            d.followers
        };
        let mut caught_followers = Vec::new();
        if let Some(p) = follower_chance {
            for i in self.followers() {
                let fits = match &who {
                    Who::Filter(f) => matches_filter(&self.st.group[i], f),
                    _ => true,
                };
                if fits && self.rng.chance(p) {
                    caught_followers.push(i);
                }
            }
        }
        targets.extend(caught_followers.iter().copied());
        if targets.is_empty() {
            self.say("It misses everyone.".into());
        }
        let leader_before = self.leader();
        for i in targets {
            if let Some(c) = &d.check
                && self.roll_check(i, &c.ability, c.dc)
            {
                let name = self.st.group[i].name.clone();
                self.say(format!("{name} gets out of the way."));
                continue;
            }
            let amount = self.rng.roll_expr(&d.dice).total.max(0);
            self.harm(i, amount);
        }
        self.after_harm(leader_before, !caught_followers.is_empty());
    }

    /// Take hp from a member; at 0 they go down (`hp_zero` fires). The
    /// caller runs `after_harm`.
    pub(super) fn harm(&mut self, i: usize, amount: i32) {
        let m = &mut self.st.group[i];
        m.hp -= amount;
        let line = format!(
            "{} takes {amount} damage ({}/{} hp).",
            m.name,
            m.hp.max(0),
            m.max_hp
        );
        self.say(line);
        if self.st.group[i].hp <= 0 {
            self.member_down(i);
            let id = self.st.group[i].id.clone();
            self.fire(Event::new(EventKind::HpZero).name(&id));
        }
    }

    /// Follower morale triggers and the end of the group after harm.
    pub(super) fn after_harm(&mut self, leader_before: Option<usize>, follower_trapped: bool) {
        if self.active_up().is_empty() {
            let fled: Vec<String> = self
                .followers()
                .iter()
                .map(|i| self.st.group[*i].name.clone())
                .collect();
            if !fled.is_empty() {
                self.say(format!("{} flee into the dark.", fled.join(", ")));
            }
            if self.st.mode == Mode::Combat {
                return; // combat ends with `group_down`
            }
            self.say("Every member of the group is down.".into());
            self.st.ended = Some("group_down".into());
            self.say("*** THE END (group_down) ***".into());
            return;
        }
        let downed = self
            .st
            .group
            .iter()
            .filter(|m| m.is_active_role() && !m.is_up())
            .count();
        let active = self.st.group.iter().filter(|m| m.is_active_role()).count();
        let mut reasons = Vec::new();
        if downed > 0 {
            reasons.push("first_casualty");
        }
        if active > 0 && downed * 2 >= active {
            reasons.push("half_down");
        }
        if leader_before.is_some_and(|l| !self.st.group[l].is_up()) {
            reasons.push("leader_down");
        }
        if follower_trapped {
            reasons.push("trap");
        }
        let fresh: Vec<&str> = reasons
            .into_iter()
            .filter(|r| !self.st.morale_done.contains(*r))
            .collect();
        if !fresh.is_empty() {
            for r in &fresh {
                self.st.morale_done.insert(r.to_string());
            }
            self.morale_check(fresh[0]);
        }
    }
}
