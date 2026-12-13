//! The group (spec 7): PCs, hirelings and followers.

use crate::dice::Rng;
use crate::scenario::{CharacterDef, Role};
use crate::tables::{ABILITIES, ability_modifier, ability_name, race_traits, tables};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// At 0 hp or below.
    Down,
    Dead,
}

#[derive(Debug, Clone)]
pub struct Member {
    /// PC ids are `pc1`..; recruits use their NPC id.
    pub id: String,
    pub name: String,
    pub role: Role,
    pub race: String,
    pub occupation: String,
    pub class: Option<String>,
    pub level: u32,
    pub abilities: BTreeMap<String, i32>,
    pub hp: i32,
    pub max_hp: i32,
    pub status: Status,
    pub traits: Vec<String>,
    pub capacities: Vec<String>,
    /// Starting gear as text (trained weapon, trade good, equipment).
    pub gear: Vec<String>,
    pub conditions: Vec<String>,
    /// Follower morale score adjustment from `morale` effects.
    pub morale_bonus: i32,
    /// Coins carried, in copper (spec 7.4).
    pub money: i64,
    /// Lawful, Neutral or Chaotic (DCC).
    pub alignment: String,
}

impl Member {
    pub fn ability(&self, name: &str) -> i32 {
        let key = ability_name(name).unwrap_or("Luck");
        *self.abilities.get(key).unwrap_or(&10)
    }

    pub fn modifier(&self, name: &str) -> i32 {
        ability_modifier(self.ability(name))
    }

    pub fn is_active_role(&self) -> bool {
        self.role != Role::Follower
    }

    pub fn is_up(&self) -> bool {
        self.status == Status::Ok
    }

    pub fn infravision(&self) -> bool {
        crate::tables::has_infravision(&self.race)
    }

    pub fn role_name(&self) -> &'static str {
        match self.role {
            Role::Pc => "PC",
            Role::Hireling => "hireling",
            Role::Follower => "follower",
        }
    }
}

fn roll_abilities(rng: &mut Rng) -> BTreeMap<String, i32> {
    ABILITIES
        .iter()
        .map(|a| (a.to_string(), rng.roll_expr("3d6").total))
        .collect()
}

fn pick_race(rng: &mut Rng) -> String {
    let t = tables();
    let names: Vec<&String> = t.races.keys().collect();
    let weights: Vec<u32> = t
        .races
        .values()
        .map(|r| (r.weight * 100.0).round() as u32)
        .collect();
    let i = rng.weighted(&weights).unwrap_or(0);
    names[i].clone()
}

/// A random 0-level PC (DCC character creation, as in dcc_judge).
pub fn generate_pc(rng: &mut Rng, index: usize, taken: &[String]) -> Member {
    let t = tables();
    let race = pick_race(rng);
    let occ = rng.pick(&t.occupations[&race]).clone();
    let abilities = roll_abilities(rng);
    let sta = ability_modifier(abilities["Stamina"]);
    let hp = (rng.die(4) + sta).max(1);
    let pool: Vec<&String> = t
        .names
        .get(&race)
        .unwrap_or(&t.names["Human"])
        .iter()
        .filter(|n| !taken.contains(n))
        .collect();
    let name = if pool.is_empty() {
        format!("Peasant {}", index + 1)
    } else {
        (*rng.pick(&pool)).clone()
    };
    let alignment = rng.pick(&t.alignments).clone();
    Member {
        id: format!("pc{}", index + 1),
        name,
        role: Role::Pc,
        traits: race_traits(&race),
        race,
        occupation: occ.occupation,
        class: None,
        level: 0,
        abilities,
        hp,
        max_hp: hp,
        status: Status::Ok,
        capacities: vec![],
        gear: vec![occ.weapon, occ.trade_good],
        conditions: vec![],
        morale_bonus: 0,
        // DCC: a level-0 character starts with 5d12 copper.
        money: (0..5).map(|_| rng.die(12) as i64).sum(),
        alignment,
    }
}

/// A hireling or follower from its scenario sheet; missing values are rolled.
pub fn from_character(rng: &mut Rng, id: &str, def: &CharacterDef, role: Role) -> Member {
    let race = def.race.clone().unwrap_or_else(|| "Human".into());
    let mut abilities = roll_abilities(rng);
    if let Some(given) = &def.abilities {
        for (k, v) in given {
            if let Some(name) = ability_name(k) {
                abilities.insert(name.to_string(), *v);
            }
        }
    }
    let level = if role == Role::Follower {
        0
    } else {
        def.level.unwrap_or(0)
    };
    let sta = ability_modifier(abilities["Stamina"]);
    let hp = match def.hp {
        Some(hp) => hp,
        None if level == 0 => (rng.die(4) + sta).max(1),
        // [A] hirelings above level 0 roll a d8 per level until classes exist.
        None => ((0..level).map(|_| rng.die(8)).sum::<i32>() + sta).max(1),
    };
    let name = def.name.clone().unwrap_or_else(|| capitalize(id));
    let alignment = match &def.alignment {
        Some(a) => capitalize(&a.to_lowercase()),
        None => rng.pick(&tables().alignments).clone(),
    };
    Member {
        id: id.to_string(),
        name,
        role,
        traits: race_traits(&race),
        race,
        occupation: def.occupation.clone().unwrap_or_else(|| "villager".into()),
        class: def.class.clone(),
        level,
        abilities,
        hp,
        max_hp: hp,
        status: Status::Ok,
        capacities: def.capacities.clone(),
        gear: def.equipment.clone(),
        conditions: vec![],
        morale_bonus: 0,
        money: def.money.as_ref().and_then(|m| m.cp()).unwrap_or(0),
        alignment,
    }
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
