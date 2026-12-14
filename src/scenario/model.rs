//! Typed scenario model (specs/scenario-format.md v0.1). Every struct denies
//! unknown keys: a typo in a scenario is a load error, not a silent no-op.

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// A filter or list that accepts one value or several.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T: PartialEq> OneOrMany<T> {
    pub fn as_slice(&self) -> &[T] {
        match self {
            OneOrMany::One(v) => std::slice::from_ref(v),
            OneOrMany::Many(v) => v,
        }
    }
    pub fn contains(&self, x: &T) -> bool {
        self.as_slice().contains(x)
    }
}

/// A string, or the perception map `{light, infravision, touch}` (spec 4).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Text {
    Plain(String),
    Perception(Perception),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Perception {
    pub light: String,
    pub infravision: Option<String>,
    pub touch: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sense {
    Light,
    Infravision,
    Touch,
}

impl Text {
    pub fn get(&self, sense: Sense) -> &str {
        match self {
            Text::Plain(s) => s,
            Text::Perception(p) => match sense {
                Sense::Light => &p.light,
                Sense::Infravision => p.infravision.as_deref().unwrap_or(&p.light),
                Sense::Touch => p
                    .touch
                    .as_deref()
                    .or(p.infravision.as_deref())
                    .unwrap_or(&p.light),
            },
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub scene: String,
    pub time: Option<String>,
    pub light: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Party {
    pub pcs: Option<PcsDef>,
    pub hirelings: Option<SlotDef>,
    pub followers: Option<SlotDef>,
    #[serde(default)]
    pub capacities: BTreeMap<String, CapacityDef>,
}

/// A scenario capacity (spec 7): a description, or a description and the
/// item tags a follower with it agrees to hold (spec 7.2).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum CapacityDef {
    Text(String),
    Full {
        text: String,
        #[serde(default)]
        holds: Vec<String>,
    },
}

impl CapacityDef {
    pub fn holds(&self) -> &[String] {
        match self {
            CapacityDef::Text(_) => &[],
            CapacityDef::Full { holds, .. } => holds,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PcsDef {
    #[serde(default = "four")]
    pub count: u32,
    #[serde(default)]
    pub level: u32,
    pub generate: Option<String>,
    /// House rule (Purple Sorcerer's "minimum total ability bonus"): a
    /// generated PC whose six ability modifiers add up to less than this
    /// rolls its abilities again. Default `party::MIN_TOTAL_MODIFIER`;
    /// -18 turns it off.
    pub min_total_modifier: Option<i32>,
}

fn four() -> u32 {
    4
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotDef {
    pub max: Option<u32>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Pc,
    Hireling,
    Follower,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterDef {
    pub role: Role,
    pub name: Option<String>,
    pub level: Option<u32>,
    pub class: Option<String>,
    pub occupation: Option<String>,
    pub race: Option<String>,
    pub abilities: Option<BTreeMap<String, i32>>,
    pub hp: Option<i32>,
    #[serde(default)]
    pub equipment: Vec<String>,
    pub wage: Option<Value>,
    #[serde(default)]
    pub capacities: Vec<String>,
    /// Coins carried on joining (spec 7.4); none if left out.
    pub money: Option<Money>,
    /// Lawful, Neutral or Chaotic; rolled when left out.
    pub alignment: Option<String>,
}

/// An amount of money (spec 7.4): copper pieces as a number, or coins
/// `{gp: 1, sp: 2, cp: 5}`. 1 gp = 10 sp = 100 cp.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Money {
    Cp(i64),
    Coins(BTreeMap<String, i64>),
}

impl Money {
    /// Value in copper, or `None` for an unknown coin.
    pub fn cp(&self) -> Option<i64> {
        match self {
            Money::Cp(n) => Some(*n),
            Money::Coins(m) => m
                .iter()
                .try_fold(0, |acc, (k, v)| coin_value(k).map(|c| acc + c * v)),
        }
    }
}

/// Copper per coin: `cp`/`copper` 1, `sp`/`silver` 10, `gp`/`gold` 100.
pub fn coin_value(word: &str) -> Option<i64> {
    match word.trim_end_matches('s') {
        "cp" | "copper" | "c" => Some(1),
        "sp" | "silver" | "s" => Some(10),
        "gp" | "gold" | "g" => Some(100),
        _ => None,
    }
}

/// "3 gp 2 sp 4 cp"; "no money" for zero.
pub fn money_text(cp: i64) -> String {
    if cp <= 0 {
        return "no money".into();
    }
    let mut parts = Vec::new();
    for (n, unit) in [(cp / 100, "gp"), (cp % 100 / 10, "sp"), (cp % 10, "cp")] {
        if n > 0 {
            parts.push(format!("{n} {unit}"));
        }
    }
    parts.join(" ")
}

/// `2 silver`, `20 copper coins`, `one gold piece`, `5 sp` -> copper.
pub fn parse_money(words: &[String]) -> Option<i64> {
    const NUMS: &[&str] = &[
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    let w: Vec<&str> = words
        .iter()
        .map(|s| s.as_str())
        .filter(|s| !matches!(*s, "coin" | "coins" | "piece" | "pieces" | "of"))
        .collect();
    let [n, unit] = w.as_slice() else {
        return None;
    };
    let n: i64 = n
        .parse()
        .ok()
        .or_else(|| NUMS.iter().position(|x| x == n).map(|i| i as i64))?;
    if n <= 0 {
        return None;
    }
    Some(n * coin_value(unit)?)
}

/// `pay: $with` (the amount the player named) or a fixed amount.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum PayArg {
    With(String),
    Amount(Money),
}

/// `with: money` binds an amount of money named in the command.
pub const WITH_MONEY: &str = "money";

/// Compare an amount of money (`amount: {gte: {sp: 2}}`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoneyCmp {
    pub gte: Option<Money>,
    pub gt: Option<Money>,
    pub lte: Option<Money>,
    pub lt: Option<Money>,
}

impl MoneyCmp {
    pub fn test(&self, v: i64) -> bool {
        let c = |m: &Option<Money>| m.as_ref().and_then(|m| m.cp());
        c(&self.gte).is_none_or(|x| v >= x)
            && c(&self.gt).is_none_or(|x| v > x)
            && c(&self.lte).is_none_or(|x| v <= x)
            && c(&self.lt).is_none_or(|x| v < x)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CounterDef {
    #[serde(default)]
    pub value: i64,
    #[serde(default)]
    pub thresholds: Vec<i64>,
}

/// Spec 5.2/5.3: `hidden: {find, dc, passive}` is found by searching `find`;
/// `hidden: true` is never found by searching, only shown by a `reveal`.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "HiddenRaw")]
pub struct Hidden {
    pub find: Option<String>,
    pub dc: i32,
    pub passive: Option<Passive>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HiddenRaw {
    Flag(bool),
    Search(HiddenSearch),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HiddenSearch {
    find: String,
    dc: i32,
    passive: Option<Passive>,
}

impl TryFrom<HiddenRaw> for Hidden {
    type Error = String;
    fn try_from(r: HiddenRaw) -> Result<Self, String> {
        match r {
            HiddenRaw::Flag(true) => Ok(Hidden {
                find: None,
                dc: 0,
                passive: None,
            }),
            HiddenRaw::Flag(false) => {
                Err("`hidden: false` is not allowed; leave `hidden` out".into())
            }
            HiddenRaw::Search(h) => Ok(Hidden {
                find: Some(h.find),
                dc: h.dc,
                passive: h.passive,
            }),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passive {
    #[serde(default)]
    pub races: Vec<String>,
    pub dc: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    pub text: Option<Text>,
    #[serde(default, rename = "do")]
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interaction {
    pub id: Option<String>,
    pub verbs: Vec<String>,
    pub with: Option<With>,
    #[serde(rename = "if")]
    pub cond: Option<Condition>,
    pub minutes: Option<u32>,
    pub text: Option<Text>,
    #[serde(default, rename = "do")]
    pub effects: Vec<Effect>,
    #[serde(rename = "else")]
    pub otherwise: Option<Branch>,
}

/// An interaction's second noun (spec 5.3): one object, or any object the
/// group carries that has a tag (`with: {tag: combustible}`).
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum With {
    Object(String),
    Tag(WithTag),
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WithTag {
    pub tag: String,
}

/// `remove: $with` stands for the object an interaction's `with` matched.
pub const WITH_REF: &str = "$with";

/// `kindling#2` is a copy of `kindling` (spec 5.3 `copies`).
pub fn base_id(id: &str) -> &str {
    id.split('#').next().unwrap_or(id)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub nouns: Vec<String>,
    #[serde(default)]
    pub adjectives: Vec<String>,
    pub material: Option<String>,
    #[serde(default)]
    pub portable: bool,
    /// Carry slots the item takes (spec 7.2); 1 when left out, 0 for tiny things.
    pub slots: Option<u32>,
    /// Item kinds, matched against what a follower's capacities let it hold.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Any number of identical copies may exist (spec 5.3).
    #[serde(default)]
    pub copies: bool,
    pub hidden: Option<Hidden>,
    #[serde(default)]
    pub rules: BTreeMap<String, Value>,
    #[serde(default)]
    pub state: BTreeMap<String, Value>,
    pub description: Option<Text>,
    #[serde(default)]
    pub interactions: Vec<Interaction>,
    /// An intelligent DCC magic sword (spec 7.5).
    pub sword: Option<SwordDef>,
}

/// How a magic sword makes itself understood (spec 7.5).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Communication {
    None,
    Urges,
    Empathy,
    Speech,
    Telepathy,
}

/// Creatures a sword's bane or purpose is about: any listed kind, or the
/// alignment. Both given: either matches.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Foes {
    #[serde(default)]
    pub kinds: Vec<String>,
    pub alignment: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bane {
    #[serde(default)]
    pub kinds: Vec<String>,
    pub alignment: Option<String>,
    /// Extra damage dice against the bane.
    pub damage: Option<String>,
}

impl Foes {
    /// A creature of one of the kinds, or of the alignment.
    pub fn matches(&self, c: &Creature) -> bool {
        foes_match(&self.kinds, self.alignment.as_deref(), c)
    }
}

impl Bane {
    pub fn matches(&self, c: &Creature) -> bool {
        foes_match(&self.kinds, self.alignment.as_deref(), c)
    }
}

fn foes_match(kinds: &[String], alignment: Option<&str>, c: &Creature) -> bool {
    kinds.iter().any(|k| c.kinds.contains(k))
        || alignment.is_some_and(|a| {
            c.alignment
                .as_deref()
                .is_some_and(|ca| ca.eq_ignore_ascii_case(a))
        })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Purpose {
    pub text: String,
    pub against: Option<Foes>,
}

/// A sword misaligned with its wielder hurts them when they take it up.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Misaligned {
    pub damage: Option<String>,
}

/// What the sword says, in its communication mode, when things happen.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwordVoice {
    /// A member of its alignment takes it up for the first time.
    pub taken: Option<Text>,
    /// A member of another alignment takes it up.
    pub misaligned: Option<Text>,
    /// A fight starts against its purpose's foes.
    pub purpose: Option<Text>,
    /// A fight starts against one of its banes.
    pub bane: Option<Text>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwordDef {
    pub alignment: String,
    pub intelligence: i32,
    pub communication: Communication,
    #[serde(default)]
    pub banes: Vec<Bane>,
    pub purpose: Option<Purpose>,
    /// Powers as text until the engine runs them.
    #[serde(default)]
    pub powers: Vec<String>,
    pub misaligned: Option<Misaligned>,
    #[serde(default)]
    pub voice: SwordVoice,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneState {
    pub description: Option<Text>,
    /// Overrides the scene's `lit` while this state is current.
    pub lit: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub encounter: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub area: Option<String>,
    #[serde(default)]
    pub lit: bool,
    #[serde(default)]
    pub safe: bool,
    pub random: Option<String>,
    pub front_rank: Option<u32>,
    pub first_visit: Option<Text>,
    pub description: Option<Text>,
    #[serde(default)]
    pub states: BTreeMap<String, SceneState>,
    #[serde(default)]
    pub objects: Vec<ObjectDef>,
    #[serde(default)]
    pub encounters: Vec<Placement>,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    #[serde(default)]
    pub morale_modifiers: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    pub direction: Option<String>,
    #[serde(default)]
    pub words: Vec<String>,
    pub description: Option<Text>,
}

fn ten() -> u32 {
    10
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    pub id: String,
    pub from: String,
    pub to: String,
    #[serde(default = "ten")]
    pub minutes: u32,
    #[serde(default)]
    pub one_way: bool,
    pub barrier: Option<String>,
    pub hidden: Option<Hidden>,
    pub requires: Option<Condition>,
    #[serde(default)]
    pub ends: BTreeMap<String, End>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attack {
    pub name: String,
    #[serde(default)]
    pub bonus: i32,
    pub damage: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saves {
    #[serde(default)]
    pub fort: i32,
    #[serde(default, rename = "ref")]
    pub reflex: i32,
    #[serde(default)]
    pub will: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Creature {
    pub name: String,
    pub hd: Option<String>,
    pub hp: Option<i32>,
    pub init: Option<i32>,
    pub ac: i32,
    #[serde(default)]
    pub attacks: Vec<Attack>,
    pub attack: Option<i32>,
    pub damage: Option<String>,
    #[serde(default)]
    pub action_dice: Vec<String>,
    pub speed: Option<u32>,
    pub saves: Option<Saves>,
    pub morale: Option<i32>,
    pub morale_fail: Option<String>,
    pub alignment: Option<String>,
    #[serde(default)]
    pub sees_in_dark: bool,
    #[serde(default)]
    pub specials: Vec<String>,
    #[serde(default)]
    pub kinds: Vec<String>,
    #[serde(default)]
    pub loot: Vec<ObjectDef>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemberDef {
    pub creature: String,
    #[serde(default)]
    pub chief: bool,
    pub name: Option<String>,
    pub count: Option<u32>,
}

fn hostile() -> String {
    "hostile".into()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterDef {
    pub name: String,
    #[serde(default = "hostile")]
    pub attitude: String,
    #[serde(default)]
    pub targets_followers: bool,
    pub members: Vec<MemberDef>,
    pub description: Option<Text>,
    #[serde(default)]
    pub morale_modifiers: BTreeMap<String, i32>,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RandomEntry {
    pub id: String,
    #[serde(default = "one")]
    pub weight: u32,
    pub limit: Option<u32>,
    pub encounter: Option<String>,
    pub text: Option<Text>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RandomTable {
    pub level: Option<u32>,
    /// Chance per exploration turn. **[A]** default 1 in 6, as in old-school play.
    pub chance: Option<f64>,
    pub table: Vec<RandomEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topic {
    pub text: Option<Text>,
    #[serde(default, rename = "do")]
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recruit {
    #[serde(rename = "as")]
    pub role: Role,
    #[serde(rename = "if")]
    pub cond: Option<Condition>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Npc {
    pub id: String,
    pub character: Option<String>,
    pub encounter: Option<String>,
    pub scene: Option<String>,
    #[serde(default)]
    pub topics: BTreeMap<String, Topic>,
    pub recruit: Option<Recruit>,
}

// ---------------------------------------------------------------------------
// Triggers, conditions and effects (spec 6)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Enter,
    Leave,
    Turn,
    Round,
    Take,
    Drop,
    Use,
    Talk,
    Flag,
    Counter,
    Time,
    CombatStart,
    CombatEnd,
    HpZero,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Victory,
    EncounterFled,
    EncounterSurrendered,
    Pacified,
    GroupFled,
    GroupSurrendered,
    PartyDown,
    GroupDown,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Victory => "victory",
            Outcome::EncounterFled => "encounter_fled",
            Outcome::EncounterSurrendered => "encounter_surrendered",
            Outcome::Pacified => "pacified",
            Outcome::GroupFled => "group_fled",
            Outcome::GroupSurrendered => "group_surrendered",
            Outcome::PartyDown => "party_down",
            Outcome::GroupDown => "group_down",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Rearm {
    Word(String),
    Rounds { rounds: u32 },
    Minutes { minutes: u32 },
    Manual { manual: ManualStep },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualStep {
    pub per_turn: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    /// Given at load time when the author leaves it out.
    #[serde(default)]
    pub id: String,
    pub on: EventKind,
    pub scene: Option<OneOrMany<String>>,
    pub via: Option<OneOrMany<String>>,
    pub object: Option<OneOrMany<String>>,
    pub encounter: Option<OneOrMany<String>>,
    pub outcome: Option<OneOrMany<Outcome>>,
    pub topic: Option<OneOrMany<String>>,
    pub interaction: Option<OneOrMany<String>>,
    pub name: Option<OneOrMany<String>>,
    pub who: Option<Who>,
    pub at: Option<String>,
    pub after: Option<u32>,
    pub every: Option<u32>,
    pub until: Option<Condition>,
    pub triggered_by: Option<Who>,
    #[serde(rename = "if")]
    pub cond: Option<Condition>,
    #[serde(default)]
    pub once: bool,
    pub rearm: Option<Rearm>,
    /// Shown when the player is about to camp past this time trigger's
    /// `at` while its `if` holds (spec 7.3).
    pub warning: Option<String>,
    pub text: Option<Text>,
    #[serde(default, rename = "do")]
    pub effects: Vec<Effect>,
    #[serde(rename = "else")]
    pub otherwise: Option<Branch>,
    #[serde(default)]
    pub ending: bool,
}

/// Who selector (spec 6.6).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Who {
    Word(String),
    Filter(WhoFilter),
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhoFilter {
    pub first: Option<usize>,
    #[serde(default)]
    pub traits: Vec<String>,
    #[serde(default)]
    pub not_traits: Vec<String>,
    #[serde(default)]
    pub races: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cmp {
    pub eq: Option<i64>,
    pub gte: Option<i64>,
    pub gt: Option<i64>,
    pub lte: Option<i64>,
    pub lt: Option<i64>,
}

impl Cmp {
    pub fn test(&self, v: i64) -> bool {
        self.eq.is_none_or(|x| v == x)
            && self.gte.is_none_or(|x| v >= x)
            && self.gt.is_none_or(|x| v > x)
            && self.lte.is_none_or(|x| v <= x)
            && self.lt.is_none_or(|x| v < x)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub ability: String,
    pub dc: i32,
    pub who: Option<Who>,
}

/// Conditions (spec 6.3). Several keys in one map mean AND.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub flag: Option<String>,
    pub counter: Option<BTreeMap<String, Cmp>>,
    pub state: Option<BTreeMap<String, Value>>,
    pub has_item: Option<String>,
    /// A container holds something: `{in: brazier, tag: combustible}` or
    /// `{in: chest, object: key}` (spec 5.3).
    pub contains: Option<Contains>,
    /// The amount a `with: money` interaction was given (spec 7.4).
    pub amount: Option<MoneyCmp>,
    pub in_scene: Option<OneOrMany<String>>,
    pub in_area: Option<OneOrMany<String>>,
    pub visited: Option<String>,
    pub light: Option<String>,
    pub mode: Option<String>,
    pub capacity: Option<String>,
    pub party_size: Option<Cmp>,
    pub encounter_defeated: Option<String>,
    pub chance: Option<f64>,
    pub check: Option<Check>,
    pub all: Option<Vec<Condition>>,
    pub any: Option<Vec<Condition>>,
    pub not: Option<Box<Condition>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveCheck {
    pub ability: String,
    pub dc: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageSpec {
    pub who: Option<Who>,
    pub dice: String,
    pub check: Option<SaveCheck>,
    pub followers: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealSpec {
    pub who: Option<Who>,
    pub dice: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionSpec {
    pub who: Option<Who>,
    pub name: String,
    pub minutes: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contains {
    #[serde(rename = "in")]
    pub container: String,
    pub tag: Option<String>,
    pub object: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveItem {
    pub object: String,
    /// A scene id, `here`, `group` or a container object id.
    pub to: String,
}

/// `give_item: kindling` or `give_item: {object: kindling, to: porter}`.
/// `to` is a group member's id or a capacity; left out, the engine picks
/// the carrier (spec 7.2).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum GiveItem {
    Object(String),
    To { object: String, to: Option<String> },
}

impl GiveItem {
    pub fn object(&self) -> &str {
        match self {
            GiveItem::Object(o) => o,
            GiveItem::To { object, .. } => object,
        }
    }

    pub fn to(&self) -> Option<&str> {
        match self {
            GiveItem::Object(_) => None,
            GiveItem::To { to, .. } => to.as_deref(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartCombat {
    pub encounters: Vec<String>,
    pub surprise: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveEncounter {
    pub encounter: String,
    pub to: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetAttitude {
    pub encounter: String,
    pub attitude: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub after: Option<u32>,
    pub every: Option<u32>,
    pub until: Option<Condition>,
    #[serde(rename = "do")]
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilitySpec {
    pub who: Option<Who>,
    pub name: String,
    pub add: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoraleSpec {
    pub npc: String,
    pub add: i32,
}

/// Effects (spec 6.4), written as one-key maps: `- set_flag: raid_over`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Effect {
    Message(Text),
    SetFlag(String),
    ClearFlag(String),
    Add(BTreeMap<String, i64>),
    SetState(BTreeMap<String, Value>),
    SetDescription(BTreeMap<String, Text>),
    SetSceneState(BTreeMap<String, String>),
    Reveal(String),
    Hide(String),
    Spawn(String),
    Remove(String),
    MoveItem(MoveItem),
    GiveItem(GiveItem),
    Damage(DamageSpec),
    Heal(HealSpec),
    Condition(ConditionSpec),
    Douse(bool),
    Soak(bool),
    Loud(bool),
    MoveParty(String),
    Advance(u32),
    StartCombat(StartCombat),
    MoveEncounter(MoveEncounter),
    SetAttitude(SetAttitude),
    Recruit(String),
    Dismiss(String),
    Schedule(Schedule),
    Rearm(String),
    Disable(String),
    Morale(MoraleSpec),
    /// Raise or lower an ability score: `{who: pcs, name: Luck, add: 1}`.
    Ability(AbilitySpec),
    /// Pay money from the group (spec 7.4): `pay: $with` or `pay: {sp: 2}`.
    Pay(PayArg),
    End(String),
    /// Destroy what a container holds (all, or only things with `tag`).
    Empty(Contains),
    /// A magic sword communicates with whoever carries it (spec 7.5).
    SwordSays(SwordSays),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwordSays {
    pub object: String,
    pub text: Text,
}

/// One YAML file of a scenario; the loader merges them (spec 2).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioFile {
    pub id: Option<String>,
    pub title: Option<String>,
    pub version: Option<Value>,
    pub start: Option<Start>,
    pub party: Option<Party>,
    #[serde(default)]
    pub characters: BTreeMap<String, CharacterDef>,
    #[serde(default)]
    pub flags: BTreeMap<String, bool>,
    #[serde(default)]
    pub counters: BTreeMap<String, CounterDef>,
    #[serde(default)]
    pub vocabulary: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
    #[serde(default)]
    pub transitions: Vec<Transition>,
    #[serde(default)]
    pub objects: Vec<ObjectDef>,
    #[serde(default)]
    pub creatures: BTreeMap<String, Creature>,
    #[serde(default)]
    pub encounters: BTreeMap<String, EncounterDef>,
    #[serde(default)]
    pub npcs: Vec<Npc>,
    #[serde(default)]
    pub random_tables: BTreeMap<String, RandomTable>,
    #[serde(default)]
    pub triggers: Vec<Trigger>,
    #[serde(default)]
    pub endings: Vec<Trigger>,
}
