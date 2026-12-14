//! Shared DCC rule tables, copied as-is from formix/dcc_judge into
//! `data/tables/` and embedded in the binary.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const ABILITIES: [&str; 6] = [
    "Strength",
    "Agility",
    "Stamina",
    "Personality",
    "Intelligence",
    "Luck",
];

#[derive(Debug, Deserialize)]
struct CharacterTable {
    ability_modifiers: BTreeMap<i32, i32>,
    alignments: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct RaceInfo {
    pub weight: f64,
    pub speed: u32,
    pub infravision: bool,
}

#[derive(Debug, Deserialize)]
struct RacesTable {
    races: BTreeMap<String, RaceInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Occupation {
    pub occupation: String,
    pub weapon: String,
    pub trade_good: String,
}

#[derive(Debug, Deserialize)]
struct OccupationsTable {
    occupations: BTreeMap<String, Vec<Occupation>>,
}

#[derive(Debug, Deserialize)]
struct NamesTable {
    names: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReactionEntry {
    pub min: Option<i32>,
    pub max: Option<i32>,
    pub attitude: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct ReactionTable {
    pub die: String,
    pub ability: String,
    pub entries: Vec<ReactionEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BirthAugur {
    pub roll: i32,
    pub name: String,
    /// What the lucky roll modifies (`saves`, `ac`, `hp`...).
    pub applies_to: String,
}

#[derive(Debug, Deserialize)]
struct AugurTable {
    entries: Vec<BirthAugur>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EquipmentEntry {
    pub min: i32,
    pub max: i32,
    pub item: String,
}

#[derive(Debug, Deserialize)]
struct EquipmentTable {
    entries: Vec<EquipmentEntry>,
}

pub struct Tables {
    ability_modifiers: BTreeMap<i32, i32>,
    /// DCC Table 1-2, d30.
    pub birth_augurs: Vec<BirthAugur>,
    /// DCC Table 3-4 starting equipment, d24.
    pub starting_equipment: Vec<EquipmentEntry>,
    pub alignments: Vec<String>,
    pub races: BTreeMap<String, RaceInfo>,
    pub occupations: BTreeMap<String, Vec<Occupation>>,
    pub names: BTreeMap<String, Vec<String>>,
    pub reaction: ReactionTable,
}

pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let ch: CharacterTable =
            serde_yaml::from_str(include_str!("../data/tables/character.yaml"))
                .expect("character.yaml");
        let races: RacesTable =
            serde_yaml::from_str(include_str!("../data/tables/races.yaml")).expect("races.yaml");
        let occ: OccupationsTable =
            serde_yaml::from_str(include_str!("../data/tables/occupations.yaml"))
                .expect("occupations.yaml");
        let names: NamesTable =
            serde_yaml::from_str(include_str!("../data/tables/names.yaml")).expect("names.yaml");
        let reaction: ReactionTable =
            serde_yaml::from_str(include_str!("../data/tables/reaction.yaml"))
                .expect("reaction.yaml");
        let augurs: AugurTable =
            serde_yaml::from_str(include_str!("../data/tables/birth_augurs.yaml"))
                .expect("birth_augurs.yaml");
        let equipment: EquipmentTable =
            serde_yaml::from_str(include_str!("../data/tables/starting_equipment.yaml"))
                .expect("starting_equipment.yaml");
        Tables {
            ability_modifiers: ch.ability_modifiers,
            birth_augurs: augurs.entries,
            starting_equipment: equipment.entries,
            alignments: ch.alignments,
            races: races.races,
            occupations: occ.occupations,
            names: names.names,
            reaction,
        }
    })
}

/// DCC Table 1-1 ability modifier.
pub fn ability_modifier(score: i32) -> i32 {
    let t = &tables().ability_modifiers;
    let clamped = score.clamp(3, 18);
    *t.get(&clamped).unwrap_or(&0)
}

/// Canonical ability name from a full or short name (`str`, `agi`, `Luck`...).
pub fn ability_name(text: &str) -> Option<&'static str> {
    let t = text.to_lowercase();
    let short = match t.as_str() {
        "str" | "strength" => "Strength",
        "agi" | "agility" => "Agility",
        "sta" | "stamina" => "Stamina",
        "per" | "personality" => "Personality",
        "int" | "intelligence" => "Intelligence",
        "luck" | "lck" => "Luck",
        _ => return None,
    };
    Some(short)
}

/// Race traits (spec 6.6): halflings are small and light, dwarves small.
pub fn race_traits(race: &str) -> Vec<String> {
    match race {
        "Halfling" => vec!["small".into(), "light".into()],
        "Dwarf" => vec!["small".into()],
        _ => vec![],
    }
}

/// Base speed in feet for a race (Table 3-4 footnote); 30 when unknown.
pub fn race_speed(race: &str) -> i32 {
    tables()
        .races
        .get(race)
        .map(|r| r.speed as i32)
        .unwrap_or(30)
}

/// DCC Table 1-2 entry for a d30 roll.
pub fn birth_augur(roll: i32) -> &'static BirthAugur {
    let t = &tables().birth_augurs;
    t.iter()
        .find(|a| a.roll == roll)
        .unwrap_or(&t[(roll.clamp(1, 30) - 1) as usize])
}

/// DCC Table 3-4 starting equipment for a d24 roll.
pub fn starting_equipment(roll: i32) -> &'static str {
    let t = &tables().starting_equipment;
    t.iter()
        .find(|e| roll >= e.min && roll <= e.max)
        .map(|e| e.item.as_str())
        .unwrap_or("Torch")
}

/// A DCC saving throw from a name (`reflex`, `ref`, `fort`, `will`...).
pub fn save_name(text: &str) -> Option<&'static str> {
    match text.to_lowercase().as_str() {
        "reflex" | "ref" => Some("Reflex"),
        "fortitude" | "fort" | "fo" => Some("Fortitude"),
        "will" | "wil" => Some("Will"),
        _ => None,
    }
}

pub fn has_infravision(race: &str) -> bool {
    tables()
        .races
        .get(race)
        .map(|r| r.infravision)
        .unwrap_or(false)
}

/// The reaction table entry for a 2d6 total.
pub fn reaction_for(total: i32) -> &'static ReactionEntry {
    let entries = &tables().reaction.entries;
    entries
        .iter()
        .find(|e| e.min.is_none_or(|m| total >= m) && e.max.is_none_or(|m| total <= m))
        .unwrap_or(&entries[entries.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_1_1() {
        assert_eq!(ability_modifier(3), -3);
        assert_eq!(ability_modifier(9), 0);
        assert_eq!(ability_modifier(13), 1);
        assert_eq!(ability_modifier(18), 3);
        assert_eq!(ability_modifier(25), 3);
    }

    #[test]
    fn tables_load() {
        let t = tables();
        assert!(t.occupations["Human"].len() > 40);
        assert!(t.races["Dwarf"].infravision);
        assert_eq!(reaction_for(2).attitude, "hostile");
        assert_eq!(reaction_for(7).attitude, "uncertain");
        assert_eq!(reaction_for(12).attitude, "friendly");
        assert_eq!(t.birth_augurs.len(), 30);
        assert_eq!(birth_augur(17).applies_to, "saves");
        assert_eq!(starting_equipment(1), "Backpack");
        assert_eq!(starting_equipment(24), "Waterskin");
        assert_eq!(race_speed("Dwarf"), 20);
        assert_eq!(save_name("ref"), Some("Reflex"));
    }
}
