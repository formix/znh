//! The group (spec 7): PCs, hirelings and followers.

use crate::dice::Rng;
use crate::scenario::{CharacterDef, Role};
use crate::tables::{
    ABILITIES, ability_modifier, ability_name, birth_augur, race_speed, race_traits,
    starting_equipment, tables,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// At 0 hp or below.
    Down,
    Dead,
}

/// Birth augur and lucky roll (DCC Table 1-2).
#[derive(Debug, Clone)]
pub struct Augur {
    /// The d30 roll.
    pub roll: i32,
    pub name: String,
    /// What it modifies, as in `birth_augurs.yaml` (`saves`, `ac`, `hp`...).
    pub applies_to: String,
    /// The Luck modifier at creation. DCC: permanent, it does not change
    /// when Luck is spent or lost later.
    pub modifier: i32,
}

impl Augur {
    pub fn roll(rng: &mut Rng, luck: i32) -> Augur {
        let roll = rng.die(30);
        let a = birth_augur(roll);
        Augur {
            roll,
            name: a.name.clone(),
            applies_to: a.applies_to.clone(),
            modifier: ability_modifier(luck),
        }
    }

    /// Human text for the sheet: "Lucky sign (saving throws) +1".
    pub fn describe(&self) -> String {
        format!(
            "{} ({}) {:+}",
            self.name,
            augur_target_text(&self.applies_to),
            self.modifier
        )
    }
}

fn augur_target_text(t: &str) -> &'static str {
    match t {
        "attack" => "all attack rolls",
        "melee_attack" => "melee attack rolls",
        "missile_attack" => "missile fire attack rolls",
        "unarmed_attack" => "unarmed attack rolls",
        "mounted_attack" => "mounted attack rolls",
        "damage" => "all damage rolls",
        "melee_damage" => "melee damage rolls",
        "missile_damage" => "missile fire damage rolls",
        "starting_weapon" => "attack and damage with the starting weapon",
        "skill_checks" => "skill checks",
        "find_traps" => "finding and disabling traps",
        "find_secret_doors" => "finding secret doors",
        "spell_checks" => "spell checks",
        "spell_damage" => "spell damage",
        "turn_unholy" => "turn unholy checks",
        "magical_healing" => "magical healing",
        "saves" => "saving throws",
        "trap_saves" => "saving throws to escape traps",
        "poison_saves" => "saving throws against poison",
        "reflex" => "Reflex saves",
        "fortitude" => "Fortitude saves",
        "will" => "Will saves",
        "ac" => "Armor Class",
        "initiative" => "initiative",
        "hp" => "hit points, each level",
        "crits" => "critical hit tables",
        "corruption" => "corruption rolls",
        "fumbles" => "fumbles",
        "languages" => "number of languages",
        "speed" => "speed, 5' per point",
        _ => "unknown",
    }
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
    /// Birth augur and lucky roll; `None` for scenario characters that
    /// were not rolled (followers).
    pub augur: Option<Augur>,
    /// The one weapon a 0-level character is trained in (its occupation's).
    pub trained_weapon: Option<String>,
    pub languages: Vec<String>,
    pub xp: u32,
}

impl Member {
    pub fn ability(&self, name: &str) -> i32 {
        let key = ability_name(name).unwrap_or("Luck");
        *self.abilities.get(key).unwrap_or(&10)
    }

    pub fn modifier(&self, name: &str) -> i32 {
        ability_modifier(self.ability(name))
    }

    /// The lucky roll modifier when the birth augur affects `target`
    /// (a `birth_augurs.yaml` `applies_to` value), else 0. DCC Table 1-2
    /// footnote: the Warrior's arm and Broken Star modifiers count double
    /// for crits and fumbles.
    pub fn lucky(&self, target: &str) -> i32 {
        match &self.augur {
            Some(a) if a.applies_to == target => match target {
                "crits" | "fumbles" => 2 * a.modifier,
                _ => a.modifier,
            },
            _ => 0,
        }
    }

    /// DCC saving throw modifier: Reflex (Agility), Fortitude (Stamina) or
    /// Will (Personality), plus the lucky roll when it applies. `trap` adds
    /// Guardian angel, `poison` Survived a spider bite.
    pub fn save(&self, save: &str, trap: bool, poison: bool) -> i32 {
        let (ability, own) = match save {
            "Reflex" => ("Agility", "reflex"),
            "Fortitude" => ("Stamina", "fortitude"),
            _ => ("Personality", "will"),
        };
        let mut m = self.modifier(ability) + self.lucky("saves") + self.lucky(own);
        if trap {
            m += self.lucky("trap_saves");
        }
        if poison {
            m += self.lucky("poison_saves");
        }
        m
    }

    /// DCC Armor Class: 10 + Agility modifier (+ Charmed house). No worn
    /// armour yet: the engine has no `wear` action.
    pub fn ac(&self) -> i32 {
        10 + self.modifier("Agility") + self.lucky("ac")
    }

    /// Initiative modifier: Agility (+ Speed of the cobra).
    pub fn initiative(&self) -> i32 {
        self.modifier("Agility") + self.lucky("initiative")
    }

    /// Speed in feet: race base, Wild child adds 5' per point.
    pub fn speed(&self) -> i32 {
        (race_speed(&self.race) + 5 * self.lucky("speed")).max(5)
    }

    /// Melee attack modifier (level 0: no attack bonus), with the weapon used.
    pub fn melee_attack(&self, weapon: Option<&str>) -> i32 {
        self.modifier("Strength")
            + self.lucky("attack")
            + self.lucky("melee_attack")
            + self.weapon_luck(weapon)
    }

    /// Missile fire attack modifier.
    pub fn missile_attack(&self, weapon: Option<&str>) -> i32 {
        self.modifier("Agility")
            + self.lucky("attack")
            + self.lucky("missile_attack")
            + self.weapon_luck(weapon)
    }

    /// Melee damage modifier: Strength plus damage augurs.
    pub fn melee_damage(&self, weapon: Option<&str>) -> i32 {
        self.modifier("Strength")
            + self.lucky("damage")
            + self.lucky("melee_damage")
            + self.weapon_luck(weapon)
    }

    /// Missile fire damage modifier (no ability modifier in DCC).
    pub fn missile_damage(&self, weapon: Option<&str>) -> i32 {
        self.lucky("damage") + self.lucky("missile_damage") + self.weapon_luck(weapon)
    }

    /// Pack hunter: the lucky roll applies with the starting weapon only.
    fn weapon_luck(&self, weapon: Option<&str>) -> i32 {
        match (weapon, &self.trained_weapon) {
            (Some(w), Some(t)) if w.eq_ignore_ascii_case(t) => self.lucky("starting_weapon"),
            _ => 0,
        }
    }

    /// Skill checks (ability checks) get Born under the loom.
    pub fn skill_bonus(&self) -> i32 {
        self.lucky("skill_checks")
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

/// [A] Languages at level 0: everyone speaks Common; demihumans also speak
/// their race's tongue. DCC gives extra languages (Intelligence, Birdsong)
/// from Appendix L, which dcc_judge has no table for, so they are not rolled.
fn base_languages(race: &str) -> Vec<String> {
    let mut v = vec!["Common".to_string()];
    match race {
        "Dwarf" => v.push("Dwarven".into()),
        "Elf" => v.push("Elven".into()),
        "Halfling" => v.push("Halfling".into()),
        _ => {}
    }
    v
}

/// The rest of the DCC 0-level sheet, rolled on its own generator so the
/// game's dice stream (and old saves) stay the same: the birth augur, the
/// Bountiful harvest hit points and one d24 starting equipment item.
fn finish_sheet(m: &mut Member, sheet: &mut Rng, equipment: bool) {
    let augur = Augur::roll(sheet, m.ability("Luck"));
    m.augur = Some(augur);
    let harvest = m.lucky("hp");
    if harvest != 0 && m.level == 0 {
        m.max_hp = (m.max_hp + harvest).max(1);
        m.hp = m.max_hp;
    }
    if equipment {
        let item = starting_equipment(sheet.die(24));
        m.gear.push(item.to_string());
    }
}

/// House rule, not DCC (user decision): a generated PC whose six ability
/// modifiers total less than this rerolls all six (3d6 in order again).
/// Purple Sorcerer's generator has the same option ("Minimum Total Ability
/// Bonus Allowed Per Sheet"). It is a campaign rule (a campaign chains
/// scenarios), not a scenario setting; until campaigns exist it is fixed here.
pub const MIN_TOTAL_MODIFIER: i32 = 0;

/// Sum of the six Table 1-1 modifiers.
pub fn total_modifier(abilities: &BTreeMap<String, i32>) -> i32 {
    abilities.values().map(|v| ability_modifier(*v)).sum()
}

/// A random 0-level PC (DCC character creation, as in dcc_judge). `sheet`
/// rolls the augur and equipment (see `finish_sheet`) and any ability
/// rerolls under the `min_total` house rule.
pub fn generate_pc(
    rng: &mut Rng,
    sheet: &mut Rng,
    index: usize,
    taken: &[String],
    min_total: i32,
) -> Member {
    let t = tables();
    let race = pick_race(rng);
    let occ = rng.pick(&t.occupations[&race]).clone();
    let mut abilities = roll_abilities(rng);
    // Rerolls come from the sheet dice so the game's dice stream only
    // changes for the PCs that were rerolled.
    for _ in 0..10_000 {
        if total_modifier(&abilities) >= min_total {
            break;
        }
        abilities = roll_abilities(sheet);
    }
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
    let mut m = Member {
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
        trained_weapon: Some(occ.weapon.clone()),
        gear: match coins_cp(&occ.trade_good) {
            Some(_) => vec![occ.weapon],
            None => vec![occ.weapon, occ.trade_good.clone()],
        },
        conditions: vec![],
        morale_bonus: 0,
        // DCC: a level-0 character starts with 5d12 copper.
        // DCC: a level-0 character starts with 5d12 copper, plus the coins
        // that some occupations (tax collector, merchant...) have as trade good.
        money: (0..5).map(|_| rng.die(12) as i64).sum::<i64>()
            + coins_cp(&occ.trade_good).unwrap_or(0),
        alignment,
        augur: None,
        languages: vec![],
        xp: 0,
    };
    m.languages = base_languages(&m.race);
    finish_sheet(&mut m, sheet, true);
    m
}

/// A hireling or follower from its scenario sheet; missing values are rolled.
/// Hirelings are full characters and get a birth augur from `sheet`;
/// followers do not.
pub fn from_character(
    rng: &mut Rng,
    sheet: &mut Rng,
    id: &str,
    def: &CharacterDef,
    role: Role,
) -> Member {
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
    let mut m = Member {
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
        augur: None,
        trained_weapon: None,
        languages: vec![],
        xp: 0,
    };
    m.languages = base_languages(&m.race);
    if role != Role::Follower {
        // Scenario-given hp stay as written; only rolled hp get Bountiful harvest.
        let given_hp = def.hp.is_some();
        let hp = (m.hp, m.max_hp);
        finish_sheet(&mut m, sheet, false);
        if given_hp {
            (m.hp, m.max_hp) = hp;
        }
    }
    m
}

fn signed(n: i32) -> String {
    format!("{n:+}")
}

/// What a member carries, for the sheet (spec 7.2): slots used, carry
/// slots (Strength) and the items, gear and picked-up objects alike.
#[derive(Debug, Clone)]
pub struct Load {
    pub used: u32,
    pub capacity: u32,
    pub items: Vec<String>,
}

/// Inside width of the boxed character sheet, in characters.
const SHEET_WIDTH: usize = 58;

/// A boxed sheet drawn with box-drawing characters, one line per row.
struct Boxed {
    lines: Vec<String>,
}

impl Boxed {
    fn new() -> Boxed {
        Boxed {
            lines: vec![format!("┌{}┐", "─".repeat(SHEET_WIDTH + 2))],
        }
    }

    /// A row; text too wide is wrapped at spaces.
    fn row(&mut self, text: &str) {
        for l in wrap(text, SHEET_WIDTH) {
            let pad = SHEET_WIDTH - l.chars().count();
            self.lines.push(format!("│ {l}{} │", " ".repeat(pad)));
        }
    }

    /// Left text and right text on one row.
    fn split_row(&mut self, left: &str, right: &str) {
        let used = left.chars().count() + right.chars().count();
        if used + 1 > SHEET_WIDTH {
            self.row(left);
            self.row(right);
        } else {
            self.row(&format!("{left}{}{right}", " ".repeat(SHEET_WIDTH - used)));
        }
    }

    /// Cells in fixed-width columns.
    fn columns(&mut self, cells: &[String], width: usize) {
        let line: String = cells
            .iter()
            .map(|c| format!("{c:<width$}"))
            .collect::<String>()
            .trim_end()
            .to_string();
        self.row(&line);
    }

    fn section(&mut self, title: &str) {
        let used = title.chars().count() + 3;
        self.lines.push(format!(
            "├─ {title} {}┤",
            "─".repeat(SHEET_WIDTH + 2 - used)
        ));
    }

    fn finish(mut self) -> Vec<String> {
        self.lines
            .push(format!("└{}┘", "─".repeat(SHEET_WIDTH + 2)));
        self.lines
    }
}

/// Greedy word wrap; a word longer than the width is cut.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let mut word = word.to_string();
        while word.chars().count() > width {
            let head: String = word.chars().take(width).collect();
            word = word.chars().skip(width).collect();
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            out.push(head);
        }
        let len = line.chars().count();
        if len > 0 && len + 1 + word.chars().count() > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word);
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}

impl Member {
    /// The full DCC character sheet, boxed for a terminal. With `load`, the
    /// gear section shows carry slots and everything the member holds.
    pub fn sheet(&self, load: Option<&Load>) -> Vec<String> {
        let mut b = Boxed::new();
        b.split_row(
            &self.name,
            &format!(
                "{} {} ({})",
                self.race,
                self.occupation.to_lowercase(),
                self.role_name()
            ),
        );
        let class = match &self.class {
            Some(c) => format!("Level {} {c}", self.level),
            None => format!("Level {}", self.level),
        };
        b.split_row(
            &format!("{class} · {} · XP {}", self.alignment, self.xp),
            &format!("HP {}/{} · {}", self.hp, self.max_hp, self.status_word()),
        );

        b.section("Abilities");
        let cell = |a: &str| {
            let v = self.ability(a);
            let short = if a == "Luck" { "Luck" } else { &a[..3] };
            format!("{short:<4} {v:>2} ({})", signed(ability_modifier(v)))
        };
        b.columns(&["Strength", "Agility", "Stamina"].map(cell), 19);
        b.columns(&["Personality", "Intelligence", "Luck"].map(cell), 19);

        b.section("Birth augur");
        match &self.augur {
            Some(a) => {
                b.row(&format!("{} (d30: {})", a.name, a.roll));
                b.row(&format!(
                    "Lucky roll {} to {}",
                    signed(a.modifier),
                    augur_target_text(&a.applies_to)
                ));
            }
            None => b.row("None rolled."),
        }

        b.section("Combat");
        b.columns(
            &[
                format!("AC {}", self.ac()),
                format!("Init {}", signed(self.initiative())),
                format!("Speed {}'", self.speed()),
            ],
            19,
        );
        b.columns(
            &[
                format!(
                    "Melee {} (dmg {})",
                    signed(self.melee_attack(None)),
                    signed(self.melee_damage(None))
                ),
                format!(
                    "Missile {} (dmg {})",
                    signed(self.missile_attack(None)),
                    signed(self.missile_damage(None))
                ),
            ],
            29,
        );
        if let Some(w) = &self.trained_weapon {
            let pack = self.lucky("starting_weapon");
            if pack != 0 {
                b.row(&format!(
                    "Trained weapon: {w} ({} to hit and damage)",
                    signed(pack)
                ));
            } else {
                b.row(&format!("Trained weapon: {w}"));
            }
        }

        b.section("Saves");
        b.columns(
            &[
                format!("Reflex {}", signed(self.save("Reflex", false, false))),
                format!("Fortitude {}", signed(self.save("Fortitude", false, false))),
                format!("Will {}", signed(self.save("Will", false, false))),
            ],
            19,
        );

        b.section("Gear and money");
        let carried: Vec<String> = match load {
            Some(l) => l.items.clone(),
            None => self.gear.iter().map(|g| g.replace('_', " ")).collect(),
        };
        if let Some(l) = load {
            let mut slots = format!(
                "Slots: {}/{} used, {} free",
                l.used,
                l.capacity,
                l.capacity.saturating_sub(l.used)
            );
            if l.used > l.capacity {
                slots = format!("Slots: {}/{} used, overloaded", l.used, l.capacity);
            }
            b.row(&format!("{slots} (Strength {})", self.ability("Strength")));
        }
        if carried.is_empty() {
            b.row("Gear: nothing.");
        } else {
            b.row(&format!("Gear: {}", carried.join(", ")));
        }
        b.row(&format!(
            "Money: {}",
            crate::scenario::money_text(self.money)
        ));

        b.section("Other");
        b.row(&format!("Languages: {}", self.languages.join(", ")));
        let t: Vec<String> = self
            .traits
            .iter()
            .chain(self.capacities.iter())
            .cloned()
            .collect();
        if !t.is_empty() {
            b.row(&format!("Traits: {}", t.join(", ")));
        }
        if !self.conditions.is_empty() {
            b.row(&format!("Conditions: {}", self.conditions.join(", ")));
        }
        b.finish()
    }

    fn status_word(&self) -> &'static str {
        match self.status {
            Status::Ok => "up",
            Status::Down => "down",
            Status::Dead => "dead",
        }
    }
}

/// A trade good that is only coins (`100 cp`, `4 gp, 14 sp, 27 cp`), in copper.
fn coins_cp(text: &str) -> Option<i64> {
    text.split(',').try_fold(0i64, |acc, part| {
        let mut w = part.split_whitespace();
        let n: i64 = w.next()?.parse().ok()?;
        let unit = crate::scenario::coin_value(w.next()?)?;
        w.next().is_none().then_some(acc + n * unit)
    })
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
