//! Mutable game state. The scenario itself never changes; everything that
//! does lives here.

use crate::party::Member;
use crate::scenario::{Condition, Effect, Text};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Exploration,
    Combat,
}

/// Where an object is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loc {
    Scene(String),
    /// Carried by a group member (spec 7.2), by member id. A member who
    /// leaves the group takes it along.
    Member(String),
    /// Inside a container object (spec 5.3).
    In(String),
    Nowhere,
}

/// Something a member carries: a scenario object, or a line of starting
/// gear (text, one slot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Obj(String),
    Gear(String),
}

/// A transfer waiting for the player's yes or no (giving to a hireling).
#[derive(Debug, Clone)]
pub struct Pending {
    pub item: Item,
    /// Member id of the holder; `None` for an item on the floor.
    pub from: Option<String>,
    pub to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoeStatus {
    Alive,
    Dead,
    Fled,
    Surrendered,
    Pacified,
}

#[derive(Debug, Clone)]
pub struct Foe {
    pub name: String,
    pub creature: String,
    pub hp: i32,
    pub status: FoeStatus,
}

#[derive(Debug, Clone)]
pub struct EncounterState {
    pub scene: Option<String>,
    pub attitude: String,
    pub members: Vec<Foe>,
    pub parley_rolls: u32,
    /// The group has met it (fought, talked or seen it arrive).
    pub met: bool,
}

impl EncounterState {
    /// Spec 6.3: every member dead, fled, surrendered or pacified, or the
    /// whole encounter made friendly or neutral.
    pub fn defeated(&self) -> bool {
        self.attitude == "friendly"
            || self.attitude == "neutral"
            || self.members.iter().all(|m| m.status != FoeStatus::Alive)
    }
}

#[derive(Debug, Clone)]
pub enum Unarmed {
    /// Re-arms at this game minute.
    At(u32),
    /// Re-arms when the group leaves `area`, or by chance each turn spent in it.
    Manual {
        area: Option<String>,
        per_turn: f64,
        turns: u32,
    },
}

#[derive(Debug, Clone)]
pub struct Scheduled {
    pub next: u32,
    pub every: Option<u32>,
    pub until: Option<Condition>,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone)]
pub struct Combat {
    pub encounters: Vec<String>,
    pub surprise: String,
}

#[derive(Debug, Clone)]
pub struct State {
    /// Game minutes since midnight of day 0.
    pub now: u32,
    pub start_minute: u32,
    pub scene: String,
    pub previous_scene: Option<String>,
    pub last_safe_scene: Option<String>,
    pub mode: Mode,
    pub combat: Option<Combat>,
    pub flags: BTreeMap<String, bool>,
    pub counters: BTreeMap<String, i64>,
    pub object_state: BTreeMap<String, BTreeMap<String, Value>>,
    pub object_loc: BTreeMap<String, Loc>,
    pub revealed: BTreeSet<String>,
    pub concealed: BTreeSet<String>,
    pub descriptions: BTreeMap<String, Text>,
    pub scene_states: BTreeMap<String, String>,
    pub visited: BTreeSet<String>,
    pub encounters: BTreeMap<String, EncounterState>,
    /// The group, in marching order.
    pub group: Vec<Member>,
    /// Where each NPC stands; `None` while in the group.
    pub npc_scene: BTreeMap<String, Option<String>>,
    pub fired: BTreeSet<String>,
    pub disabled: BTreeSet<String>,
    pub unarmed: BTreeMap<String, Unarmed>,
    pub random_counts: BTreeMap<String, u32>,
    pub schedules: Vec<Scheduled>,
    pub light_on: bool,
    pub loud: bool,
    pub ended: Option<String>,
    /// Follower morale triggers already used in this area visit (spec 7.1).
    pub morale_done: BTreeSet<String>,
    pub death_in_area: bool,
    /// A give or take waiting for confirmation (spec 7.2).
    pub pending: Option<Pending>,
    /// `camp` waiting for a yes or no (spec 7.3).
    pub pending_camp: bool,
    /// (sword, member id): members a magic sword has greeted (spec 7.5).
    pub sword_greeted: BTreeSet<(String, String)>,
    /// Names of every member of the groups that fell (legacy campaign).
    pub fallen: Vec<String>,
    /// How many groups have played this world, the current one included.
    pub groups: u32,
}

impl State {
    pub fn flag(&self, name: &str) -> bool {
        *self.flags.get(name).unwrap_or(&false)
    }

    /// Held by someone in the group.
    pub fn carried(&self, obj: &str) -> bool {
        self.holder(obj).is_some()
    }

    /// Index of the group member holding an object.
    pub fn holder(&self, obj: &str) -> Option<usize> {
        match self.object_loc.get(obj) {
            Some(Loc::Member(id)) => self.group.iter().position(|m| &m.id == id),
            _ => None,
        }
    }

    pub fn clock(&self) -> String {
        let day = self.now / 1440;
        let m = self.now % 1440;
        let start_day = self.start_minute / 1440;
        let suffix = if day > start_day {
            format!(" (day {})", day - start_day + 1)
        } else {
            String::new()
        };
        format!("{:02}:{:02}{suffix}", m / 60, m % 60)
    }
}
