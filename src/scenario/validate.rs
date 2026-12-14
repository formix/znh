//! Cross-reference checks run after merging. Each message names where the
//! problem is.

use super::*;
use crate::dice::Dice;
use crate::tables::ability_name;

/// Named creature specials the engine knows (spec 5.4).
pub const KNOWN_SPECIALS: &[&str] = &[
    "undead",
    "half_damage",
    "surprise_1_in_3",
    "sees_invisible",
    "flies",
    "regenerates",
];
/// Named object rules the engine knows (spec 5.3).
pub const KNOWN_RULES: &[&str] = &[
    "unbreakable",
    "container",
    "key",
    "light_source",
    "weapon",
    "armour",
    "armor",
    "bonus",
    "fuel",
    "flammable",
];
pub const ATTITUDES: &[&str] = &[
    "hostile",
    "unfriendly",
    "uncertain",
    "unaware",
    "indifferent",
    "neutral",
    "friendly",
];
/// DCC alignments (spec 7.5), matched without case.
pub const ALIGNMENTS: &[&str] = &["lawful", "neutral", "chaotic"];
const WHO_WORDS: &[&str] = &["each", "all", "leader", "best", "random", "pcs"];

struct V<'a> {
    sc: &'a Scenario,
    errors: Vec<String>,
}

pub fn validate(sc: &Scenario) -> Vec<String> {
    let mut v = V {
        sc,
        errors: Vec::new(),
    };
    v.run();
    v.errors
}

impl V<'_> {
    fn err(&mut self, msg: String) {
        self.errors.push(msg);
    }

    fn scene(&mut self, id: &str, at: &str) {
        if self.sc.scene(id).is_none() {
            self.err(format!("{at}: unknown scene `{id}`"));
        }
    }
    fn object(&mut self, id: &str, at: &str) {
        if !self.sc.objects.contains_key(id) {
            self.err(format!("{at}: unknown object `{id}`"));
        }
    }
    fn encounter(&mut self, id: &str, at: &str) {
        if !self.sc.encounters.contains_key(id) {
            self.err(format!("{at}: unknown encounter `{id}`"));
        }
    }
    fn npc(&mut self, id: &str, at: &str) {
        if self.sc.npc(id).is_none() {
            self.err(format!("{at}: unknown npc `{id}`"));
        }
    }
    fn trigger(&mut self, id: &str, at: &str) {
        if self.sc.trigger_by_id(id).is_none() {
            self.err(format!("{at}: unknown trigger `{id}`"));
        }
    }
    fn dice(&mut self, expr: &str, at: &str) {
        if let Err(e) = Dice::parse(expr) {
            self.err(format!("{at}: {e}"));
        }
    }
    fn alignment(&mut self, a: &str, at: &str) {
        if !ALIGNMENTS.contains(&a.to_lowercase().as_str()) {
            self.err(format!(
                "{at}: unknown alignment `{a}` (lawful, neutral or chaotic)"
            ));
        }
    }
    /// A check rolls an ability or a DCC saving throw (Reflex, Fortitude, Will).
    fn check_ability(&mut self, a: &str, at: &str) {
        if ability_name(a).is_none() && crate::tables::save_name(a).is_none() {
            self.err(format!("{at}: unknown ability or save `{a}`"));
        }
    }

    fn ability(&mut self, a: &str, at: &str) {
        if ability_name(a).is_none() {
            self.err(format!("{at}: unknown ability `{a}`"));
        }
    }
    fn attitude(&mut self, a: &str, at: &str) {
        if !ATTITUDES.contains(&a) {
            self.err(format!("{at}: unknown attitude `{a}`"));
        }
    }
    fn who(&mut self, w: &Option<Who>, at: &str) {
        if let Some(Who::Word(word)) = w
            && !WHO_WORDS.contains(&word.as_str())
        {
            self.err(format!("{at}: unknown `who` value `{word}`"));
        }
    }
    fn object_state_key(&mut self, key: &str, at: &str) {
        match key.split_once('.') {
            Some((obj, _)) => self.object(obj, at),
            None => self.err(format!("{at}: state key `{key}` must be `object.key`")),
        }
    }

    fn run(&mut self) {
        let sc = self.sc;
        self.scene(&sc.start.scene, "start");
        if let Some(t) = &sc.start.time
            && parse_clock(t).is_none()
        {
            self.err(format!("start.time: `{t}` is not HH:MM"));
        }
        for (id, c) in &sc.characters {
            if let Some(ab) = &c.abilities {
                for k in ab.keys() {
                    self.ability(k, &format!("characters.{id}.abilities"));
                }
            }
            for cap in &c.capacities {
                if !is_known_capacity(sc, cap) {
                    self.err(format!("characters.{id}: unknown capacity `{cap}`"));
                }
            }
            if let Some(a) = &c.alignment {
                self.alignment(a, &format!("characters.{id}"));
            }
        }
        for (cid, c) in &sc.creatures {
            let at = format!("creatures.{cid}");
            if c.hd.is_none() && c.hp.is_none() {
                self.err(format!("{at}: needs `hd` or `hp`"));
            }
            if let Some(hd) = &c.hd {
                self.dice(hd, &at);
            }
            if let Some(d) = &c.damage {
                self.dice(d, &at);
            }
            for a in &c.attacks {
                self.dice(&a.damage, &format!("{at}.attacks.{}", a.name));
            }
            for s in &c.specials {
                let name = s.split(':').next().unwrap_or("").trim();
                if !KNOWN_SPECIALS.contains(&name) {
                    self.err(format!("{at}: unknown special `{s}`"));
                }
            }
            for o in &c.loot {
                self.object_def(o, &format!("{at}.loot"));
            }
        }
        for (eid, e) in &sc.encounters {
            let at = format!("encounters.{eid}");
            self.attitude(&e.attitude, &at);
            for m in &e.members {
                if !sc.creatures.contains_key(&m.creature) {
                    self.err(format!("{at}: unknown creature `{}`", m.creature));
                }
            }
        }
        for (tid, t) in &sc.random_tables {
            for e in &t.table {
                if let Some(enc) = &e.encounter {
                    self.encounter(enc, &format!("random_tables.{tid}.{}", e.id));
                }
            }
        }
        for s in &sc.scenes {
            let at = format!("scene {}", s.id);
            if let Some(r) = &s.random
                && r != "none"
                && !sc.random_tables.contains_key(r)
            {
                self.err(format!("{at}: unknown random table `{r}`"));
            }
            for p in &s.encounters {
                self.encounter(&p.encounter, &at);
            }
            for o in &s.objects {
                self.object_def(o, &at.to_string());
            }
            for t in &s.triggers {
                self.trigger_def(t, &format!("{at}, trigger {}", t.id));
            }
        }
        for o in sc.objects.values() {
            if matches!(sc.object_home.get(&o.id), Some(Home::Nowhere)) {
                self.object_def(o, "objects");
            }
        }
        for t in &sc.transitions {
            let at = format!("transition {}", t.id);
            self.scene(&t.from, &at);
            self.scene(&t.to, &at);
            for k in t.ends.keys() {
                if k != &t.from && k != &t.to {
                    self.err(format!("{at}: end `{k}` is neither `from` nor `to`"));
                }
            }
            if let Some(b) = &t.barrier {
                self.object(b, &at);
            }
            if let Some(f) = t.hidden.as_ref().and_then(|h| h.find.as_ref()) {
                self.object(f, &at);
            }
            if let Some(c) = &t.requires {
                self.condition(c, &at);
            }
        }
        for n in &sc.npcs {
            let at = format!("npc {}", n.id);
            match (&n.character, &n.encounter) {
                (Some(c), None) => {
                    if !sc.characters.contains_key(c) {
                        self.err(format!("{at}: unknown character `{c}`"));
                    }
                }
                (None, Some(e)) => self.encounter(e, &at),
                _ => self.err(format!(
                    "{at}: needs exactly one of `character` or `encounter`"
                )),
            }
            if let Some(s) = &n.scene {
                self.scene(s, &at);
            }
            for (k, topic) in &n.topics {
                self.effects(&topic.effects, &format!("{at}, topic {k}"));
            }
            if let Some(r) = &n.recruit {
                if n.character.is_none() {
                    self.err(format!("{at}: only a character can be recruited"));
                }
                if let Some(c) = &r.cond {
                    self.condition(c, &at);
                }
            }
        }
        for t in &sc.triggers {
            self.trigger_def(t, &format!("trigger {}", t.id));
        }
        for t in &sc.endings {
            self.trigger_def(t, &format!("ending {}", t.id));
        }
    }

    fn object_def(&mut self, o: &ObjectDef, at: &str) {
        let at = format!("{at}, object {}", o.id);
        if let Some(f) = o.hidden.as_ref().and_then(|h| h.find.as_ref()) {
            self.object(f, &at);
        }
        for r in o.rules.keys() {
            if !KNOWN_RULES.contains(&r.as_str()) {
                self.err(format!("{at}: unknown rule `{r}`"));
            }
        }
        if let Some(sw) = &o.sword {
            self.sword(o, sw, &at);
        }
        for i in &o.interactions {
            let iat = format!(
                "{at}, interaction {}",
                i.verbs.first().map(|s| s.as_str()).unwrap_or("?")
            );
            if i.verbs.is_empty() {
                self.err(format!("{iat}: no verbs"));
            }
            if let Some(crate::scenario::With::Object(w)) = &i.with
                && w != crate::scenario::model::WITH_MONEY
            {
                self.object(w, &iat);
            }
            if let Some(c) = &i.cond {
                self.condition(c, &iat);
            }
            self.effects(&i.effects, &iat);
            if let Some(b) = &i.otherwise {
                self.effects(&b.effects, &iat);
            }
        }
    }

    /// Spec 7.5: an intelligent magic sword.
    fn sword(&mut self, o: &ObjectDef, s: &SwordDef, at: &str) {
        let at = format!("{at}, sword");
        if !o.rules.contains_key("weapon") {
            self.err(format!("{at}: a sword needs `rules: {{weapon: ...}}`"));
        }
        self.alignment(&s.alignment, &at);
        if !(1..=20).contains(&s.intelligence) {
            self.err(format!(
                "{at}: intelligence {} is not 1 to 20",
                s.intelligence
            ));
        }
        for b in &s.banes {
            if b.kinds.is_empty() && b.alignment.is_none() {
                self.err(format!("{at}: a bane needs `kinds` or `alignment`"));
            }
            if let Some(a) = &b.alignment {
                self.alignment(a, &at);
            }
            if let Some(d) = &b.damage {
                self.dice(d, &at);
            }
        }
        if let Some(a) = s
            .purpose
            .as_ref()
            .and_then(|p| p.against.as_ref())
            .and_then(|f| f.alignment.as_ref())
        {
            self.alignment(a, &at);
        }
        if let Some(d) = s.misaligned.as_ref().and_then(|m| m.damage.as_ref()) {
            self.dice(d, &at);
        }
    }

    fn trigger_def(&mut self, t: &Trigger, at: &str) {
        if let Some(s) = &t.scene {
            for id in s.as_slice() {
                self.scene(id, at);
            }
        }
        if let Some(v) = &t.via {
            for id in v.as_slice() {
                if self.sc.transition(id).is_none() {
                    self.err(format!("{at}: unknown transition `{id}`"));
                }
            }
        }
        if let Some(o) = &t.object {
            for id in o.as_slice() {
                self.object(id, at);
            }
        }
        if let Some(e) = &t.encounter {
            for id in e.as_slice() {
                self.encounter(id, at);
            }
        }
        if let Some(a) = &t.at
            && parse_clock(a).is_none()
        {
            self.err(format!("{at}: `at: {a}` is not HH:MM"));
        }
        if t.on == EventKind::Time && t.at.is_none() && t.after.is_none() && t.every.is_none() {
            self.err(format!(
                "{at}: a time trigger needs `at`, `after` or `every`"
            ));
        }
        if let Some(Rearm::Word(w)) = &t.rearm
            && w != "manual"
        {
            self.err(format!("{at}: unknown rearm `{w}`"));
        }
        if t.once && t.rearm.is_some() {
            self.err(format!("{at}: `once` and `rearm` cannot be combined"));
        }
        self.who(&t.triggered_by, at);
        self.who(&t.who, at);
        for c in [&t.until, &t.cond].into_iter().flatten() {
            self.condition(c, at);
        }
        self.effects(&t.effects, at);
        if let Some(b) = &t.otherwise {
            self.effects(&b.effects, at);
        }
    }

    fn is_container(&self, id: &str) -> bool {
        self.sc
            .objects
            .get(id)
            .is_some_and(|o| o.rules.get("container").and_then(|v| v.as_bool()) == Some(true))
    }

    fn container(&mut self, id: &str, at: &str) {
        if !self.is_container(id) {
            self.err(format!(
                "{at}: `{id}` is not an object with `rules: {{container: true}}`"
            ));
        }
    }

    fn condition(&mut self, c: &Condition, at: &str) {
        if let Some(s) = &c.state {
            for k in s.keys() {
                self.object_state_key(k, at);
            }
        }
        if let Some(o) = &c.has_item {
            self.object(o, at);
        }
        if let Some(k) = &c.contains {
            self.container(&k.container, at);
            if let Some(o) = &k.object {
                self.object(o, at);
            }
        }
        if let Some(s) = &c.in_scene {
            for id in s.as_slice() {
                self.scene(id, at);
            }
        }
        if let Some(s) = &c.visited {
            self.scene(s, at);
        }
        if let Some(e) = &c.encounter_defeated {
            self.encounter(e, at);
        }
        if let Some(l) = &c.light
            && l != "lit"
            && l != "dark"
        {
            self.err(format!("{at}: `light` must be lit or dark"));
        }
        if let Some(m) = &c.mode
            && m != "exploration"
            && m != "combat"
        {
            self.err(format!("{at}: `mode` must be exploration or combat"));
        }
        if let Some(cap) = &c.capacity
            && !is_known_capacity(self.sc, cap)
        {
            self.err(format!("{at}: unknown capacity `{cap}`"));
        }
        if let Some(ch) = &c.check {
            self.check_ability(&ch.ability, at);
            self.who(&ch.who, at);
        }
        if let Some(name) = c
            .counter
            .as_ref()
            .and_then(|m| m.keys().find(|k| !self.sc.counters.contains_key(*k)))
        {
            self.err(format!("{at}: unknown counter `{name}`"));
        }
        for list in [&c.all, &c.any].into_iter().flatten() {
            for sub in list {
                self.condition(sub, at);
            }
        }
        if let Some(n) = &c.not {
            self.condition(n, at);
        }
    }

    fn effects(&mut self, effects: &[Effect], at: &str) {
        for e in effects {
            self.effect(e, at);
        }
    }

    fn effect(&mut self, e: &Effect, at: &str) {
        let sc = self.sc;
        match e {
            Effect::Add(m) => {
                for k in m.keys() {
                    if !sc.counters.contains_key(k) {
                        self.err(format!("{at}: unknown counter `{k}`"));
                    }
                }
            }
            Effect::SetState(m) => {
                for k in m.keys() {
                    self.object_state_key(k, at);
                }
            }
            Effect::SetDescription(m) => {
                for k in m.keys() {
                    self.object(k, at);
                }
            }
            Effect::SetSceneState(m) => {
                for (s, state) in m {
                    match sc.scene(s) {
                        None => self.err(format!("{at}: unknown scene `{s}`")),
                        Some(scene) if !scene.states.contains_key(state) => {
                            self.err(format!("{at}: scene `{s}` has no state `{state}`"))
                        }
                        _ => {}
                    }
                }
            }
            Effect::Reveal(id) | Effect::Hide(id) => {
                if !sc.objects.contains_key(id) && sc.transition(id).is_none() {
                    self.err(format!(
                        "{at}: `{id}` is neither an object nor a transition"
                    ));
                }
            }
            Effect::Remove(id) if id == crate::scenario::model::WITH_REF => {}
            Effect::Spawn(id) | Effect::Remove(id) => self.object(id, at),
            Effect::GiveItem(g) => {
                self.object(g.object(), at);
                if let Some(to) = g.to()
                    && !is_known_capacity(self.sc, to)
                    && self.sc.npc(to).is_none()
                    && !(to.starts_with("pc") && to[2..].parse::<u32>().is_ok())
                {
                    self.err(format!(
                        "{at}: give_item `to: {to}` is neither a member id nor a capacity"
                    ));
                }
            }
            Effect::MoveItem(m) => {
                if m.object != crate::scenario::model::WITH_REF {
                    self.object(&m.object, at);
                }
                if m.to != "here" && m.to != "group" && !self.is_container(&m.to) {
                    self.scene(&m.to, at);
                }
            }
            Effect::Empty(c) => self.container(&c.container, at),
            Effect::Damage(d) => {
                self.dice(&d.dice, at);
                self.who(&d.who, at);
                if let Some(c) = &d.check {
                    self.check_ability(&c.ability, at);
                }
            }
            Effect::Heal(h) => {
                self.dice(&h.dice, at);
                self.who(&h.who, at);
            }
            Effect::Condition(c) => self.who(&c.who, at),
            Effect::MoveParty(s) => self.scene(s, at),
            Effect::StartCombat(s) => {
                if s.encounters.is_empty() {
                    self.err(format!("{at}: start_combat without encounters"));
                }
                for id in &s.encounters {
                    self.encounter(id, at);
                }
                if let Some(sp) = &s.surprise
                    && !["party", "enemies", "none"].contains(&sp.as_str())
                {
                    self.err(format!("{at}: surprise must be party, enemies or none"));
                }
            }
            Effect::MoveEncounter(m) => {
                self.encounter(&m.encounter, at);
                if m.to != "here" {
                    self.scene(&m.to, at);
                }
            }
            Effect::SetAttitude(s) => {
                self.encounter(&s.encounter, at);
                self.attitude(&s.attitude, at);
            }
            Effect::Recruit(n) | Effect::Dismiss(n) => self.npc(n, at),
            Effect::Morale(m) => self.npc(&m.npc, at),
            Effect::Pay(p) => match p {
                crate::scenario::PayArg::With(s) if s == crate::scenario::model::WITH_REF => {}
                crate::scenario::PayArg::With(s) => {
                    self.err(format!("{at}: pay `{s}`: write `$with` or an amount"))
                }
                crate::scenario::PayArg::Amount(m) => {
                    if m.cp().is_none() {
                        self.err(format!("{at}: pay: unknown coin (use cp, sp, gp)"));
                    }
                }
            },
            Effect::Ability(a) => {
                self.ability(&a.name, at);
                self.who(&a.who, at);
            }
            Effect::SwordSays(w) => {
                if self
                    .sc
                    .objects
                    .get(&w.object)
                    .is_none_or(|o| o.sword.is_none())
                {
                    self.err(format!(
                        "{at}: `{}` is not an object with `sword`",
                        w.object
                    ));
                }
            }
            Effect::Schedule(s) => {
                if s.after.is_none() && s.every.is_none() {
                    self.err(format!("{at}: schedule needs `after` or `every`"));
                }
                if let Some(c) = &s.until {
                    self.condition(c, at);
                }
                self.effects(&s.effects, at);
            }
            Effect::Rearm(t) | Effect::Disable(t) => self.trigger(t, at),
            Effect::End(id) => {
                if !sc.endings.iter().any(|t| &t.id == id) {
                    self.err(format!("{at}: unknown ending `{id}`"));
                }
            }
            Effect::Message(_)
            | Effect::SetFlag(_)
            | Effect::ClearFlag(_)
            | Effect::Douse(_)
            | Effect::Soak(_)
            | Effect::Loud(_)
            | Effect::Advance(_) => {}
        }
    }
}

/// Base capacities (spec 7) plus the scenario's own.
pub const BASE_CAPACITIES: &[&str] = &["torchbearer", "porter", "tracker", "climbing"];

/// Item tags a base capacity lets a follower hold (spec 7.2). A porter holds
/// anything.
pub fn base_holds(cap: &str) -> &'static [&'static str] {
    match cap {
        "torchbearer" => &["light"],
        _ => &[],
    }
}

fn is_known_capacity(sc: &Scenario, cap: &str) -> bool {
    BASE_CAPACITIES.contains(&cap) || sc.party.capacities.contains_key(cap)
}

/// "HH:MM" -> minutes after midnight.
pub fn parse_clock(text: &str) -> Option<u32> {
    let (h, m) = text.split_once(':')?;
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    (h < 24 && m < 60).then_some(h * 60 + m)
}
