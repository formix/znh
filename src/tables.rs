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

pub struct Tables {
    ability_modifiers: BTreeMap<i32, i32>,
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
        Tables {
            ability_modifiers: ch.ability_modifiers,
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
    }
}
