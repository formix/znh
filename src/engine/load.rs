//! Carrying (spec 7.2): every member carries their own load in slots equal
//! to their Strength, and items pass between members with `give` and `take`.

use super::*;
use crate::parser::tokenize;
use crate::scenario::validate::base_holds;

/// What a player's noun phrase found among the items the group carries.
pub(super) enum Held {
    None,
    One(Item, usize),
    Many(Vec<String>),
}

impl Game {
    // -- slots -------------------------------------------------------------------

    pub(super) fn item_slots(&self, item: &Item) -> u32 {
        match item {
            Item::Obj(id) => self.sc.objects[id].slots.unwrap_or(1),
            Item::Gear(_) => 1,
        }
    }

    pub(super) fn item_name(&self, item: &Item) -> String {
        match item {
            Item::Obj(id) => self.sc.objects[id].name.clone(),
            Item::Gear(g) => gear_name(g),
        }
    }

    /// Kinds of item, matched against what a follower agrees to hold.
    fn item_tags(&self, item: &Item) -> Vec<String> {
        match item {
            Item::Obj(id) => {
                let o = &self.sc.objects[id];
                let mut tags = o.tags.clone();
                if o.rules
                    .get("light_source")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    tags.push("light".into());
                }
                tags
            }
            Item::Gear(g) => {
                let g = g.to_lowercase();
                let mut tags = Vec::new();
                if g.contains("torch") || g.contains("lantern") || g.contains("candle") {
                    tags.push("light".into());
                }
                if g.contains("rope") {
                    tags.push("rope".into());
                }
                tags
            }
        }
    }

    /// Objects a member holds.
    pub(super) fn objects_of(&self, i: usize) -> Vec<String> {
        let id = &self.st.group[i].id;
        self.st
            .object_loc
            .iter()
            .filter(|(_, loc)| matches!(loc, Loc::Member(m) if m == id))
            .map(|(o, _)| o.clone())
            .collect()
    }

    pub(super) fn used_slots(&self, i: usize) -> u32 {
        self.st.group[i].gear.len() as u32
            + self
                .objects_of(i)
                .iter()
                .map(|o| self.item_slots(&Item::Obj(o.clone())))
                .sum::<u32>()
    }

    /// Carry slots: the member's Strength score.
    pub(super) fn capacity(&self, i: usize) -> u32 {
        self.st.group[i].ability("Strength").max(1) as u32
    }

    pub(super) fn overloaded(&self, i: usize) -> bool {
        self.used_slots(i) > self.capacity(i)
    }

    /// Someone standing in the group carries more than their slots.
    pub(super) fn anyone_overloaded(&self) -> bool {
        (0..self.st.group.len()).any(|i| self.st.group[i].is_up() && self.overloaded(i))
    }

    /// Exploration minutes, doubled while anyone is overloaded.
    pub(super) fn action_minutes(&self, minutes: u32) -> u32 {
        if self.anyone_overloaded() {
            minutes * 2
        } else {
            minutes
        }
    }

    /// Die for a member's check: one step down the dice chain (d16) on
    /// Agility and attack checks while overloaded.
    pub(super) fn check_die(&self, i: usize, ability: &str) -> u32 {
        if (ability == "Agility" || ability == "attack") && self.overloaded(i) {
            16
        } else {
            20
        }
    }

    // -- who may hold what --------------------------------------------------

    /// Why a member refuses an item, if they do.
    fn refusal(&self, i: usize, item: &Item) -> Option<String> {
        let m = &self.st.group[i];
        if !m.is_up() {
            return Some(format!("{} is in no state to carry anything.", m.name));
        }
        if m.role != Role::Follower || m.capacities.iter().any(|c| c == "porter") {
            return None;
        }
        let tags = self.item_tags(item);
        let fits = m.capacities.iter().any(|c| {
            let holds: Vec<String> = base_holds(c)
                .iter()
                .map(|s| s.to_string())
                .chain(
                    self.sc
                        .party
                        .capacities
                        .get(c)
                        .map(|d| d.holds().to_vec())
                        .unwrap_or_default(),
                )
                .collect();
            holds.iter().any(|h| tags.contains(h))
        });
        if fits {
            None
        } else {
            let job = m
                .capacities
                .first()
                .map(|c| c.replace('_', " "))
                .unwrap_or_else(|| m.occupation.to_lowercase());
            Some(format!(
                "{} won't carry the {}: a {job} only holds what the job needs.",
                m.name,
                self.item_name(item)
            ))
        }
    }

    /// Room for the item within the hard limit of twice the member's slots.
    fn has_room(&self, i: usize, item: &Item) -> bool {
        self.used_slots(i) + self.item_slots(item) <= 2 * self.capacity(i)
    }

    /// Who picks up an item nobody named: the member with the most free
    /// slots who would hold it, never a hireling (it would become their pay).
    /// A magic sword goes to a member of its alignment first (spec 7.5).
    pub(super) fn pick_carrier(&self, item: &Item, except: Option<usize>) -> Option<usize> {
        let sword = match item {
            Item::Obj(id) if self.sword_def(id).is_some() => Some(id.as_str()),
            _ => None,
        };
        (0..self.st.group.len())
            .filter(|i| Some(*i) != except)
            .filter(|i| self.st.group[*i].role != Role::Hireling)
            .filter(|i| self.refusal(*i, item).is_none() && self.has_room(*i, item))
            .max_by_key(|i| {
                (
                    sword.is_some_and(|s| self.sword_aligned(s, *i)),
                    self.capacity(*i) as i64 - self.used_slots(*i) as i64,
                    -(*i as i64),
                )
            })
    }

    /// The member a `give_item: {to}` names: a member id or a capacity.
    fn named_carrier(&self, to: &str) -> Option<usize> {
        self.st
            .group
            .iter()
            .position(|m| m.id == to && m.is_up())
            .or_else(|| {
                self.st
                    .group
                    .iter()
                    .position(|m| m.is_up() && m.capacities.iter().any(|c| c == to))
            })
    }

    // -- moving items ----------------------------------------------------------

    fn place(&mut self, item: &Item, from: Option<usize>, to: usize) {
        let to_id = self.st.group[to].id.clone();
        match item {
            Item::Obj(id) => {
                self.st.object_loc.insert(id.clone(), Loc::Member(to_id));
                self.st.revealed.insert(id.clone());
                self.st.concealed.remove(id);
            }
            Item::Gear(g) => {
                if let Some(f) = from
                    && let Some(pos) = self.st.group[f].gear.iter().position(|x| x == g)
                {
                    self.st.group[f].gear.remove(pos);
                }
                self.st.group[to].gear.push(g.clone());
            }
        }
    }

    /// Hand an item from a member (or the floor) to another member. Giving
    /// to a hireling first asks for confirmation: it becomes their pay.
    /// Returns true when the item moved.
    pub(super) fn transfer(
        &mut self,
        item: Item,
        from: Option<usize>,
        to: usize,
        confirmed: bool,
    ) -> bool {
        let name = self.item_name(&item);
        let to_name = self.st.group[to].name.clone();
        if from == Some(to) {
            self.say(format!("{to_name} already has the {name}."));
            return false;
        }
        if let Some(f) = from {
            let g = &self.st.group[f];
            if g.role == Role::Hireling && g.status != Status::Dead {
                self.say(format!(
                    "{} won't part with the {name}: it's part of the pay.",
                    g.name
                ));
                return false;
            }
        }
        if let Some(why) = self.refusal(to, &item) {
            self.say(why);
            return false;
        }
        if !self.has_room(to, &item) {
            self.say(format!("{to_name} can't carry any more."));
            return false;
        }
        if self.st.group[to].role == Role::Hireling && !confirmed {
            self.st.pending = Some(Pending {
                item,
                from: from.map(|f| self.st.group[f].id.clone()),
                to: self.st.group[to].id.clone(),
            });
            self.say(format!(
                "Careful: a hireling keeps whatever the group hands over, as pay. \
                 {to_name} will keep the {name} for good. Give it? (yes/no)"
            ));
            return false;
        }
        let was_over = self.overloaded(to);
        self.place(&item, from, to);
        match from {
            Some(f) => {
                let from_name = self.st.group[f].name.clone();
                self.say(format!("{from_name} hands the {name} to {to_name}."));
            }
            None => self.say(format!("{to_name} takes the {name}.")),
        }
        if self.st.group[to].role == Role::Hireling {
            self.say(format!("(The {name} is {to_name}'s now.)"));
        }
        if let Item::Obj(id) = &item {
            self.sword_taken(id, to);
        }
        if !was_over && self.overloaded(to) {
            self.say(format!(
                "{to_name} is overloaded: travel and exploration take twice as long, \
                 and {to_name} rolls a d16 for Agility and attacks."
            ));
        }
        true
    }

    /// Answer to a pending confirmation. Returns true if the input was one.
    pub(super) fn answer_pending(&mut self, input: &str) -> bool {
        let Some(p) = self.st.pending.take() else {
            return false;
        };
        let word = input.trim().to_lowercase();
        let yes = matches!(word.as_str(), "yes" | "y" | "ok" | "sure" | "confirm");
        let no = matches!(word.as_str(), "no" | "n" | "cancel" | "never mind");
        if !yes {
            self.say("You keep it.".into());
            return no;
        }
        let from = p
            .from
            .as_ref()
            .and_then(|id| self.st.group.iter().position(|m| &m.id == id));
        let Some(to) = self.st.group.iter().position(|m| m.id == p.to) else {
            self.say("They are no longer with the group.".into());
            return true;
        };
        // The item must still be where it was when the question was asked.
        let still_there = match (&p.item, from) {
            (Item::Obj(id), Some(f)) => self.st.holder(id) == Some(f),
            (Item::Obj(id), None) => {
                self.st.object_loc.get(id) == Some(&Loc::Scene(self.st.scene.clone()))
            }
            (Item::Gear(g), Some(f)) => self.st.group[f].gear.contains(g),
            (Item::Gear(_), None) => false,
        };
        if !still_there {
            self.say("That is no longer at hand.".into());
            return true;
        }
        let item = p.item.clone();
        if self.transfer(item.clone(), from, to, true) {
            if from.is_none()
                && let Item::Obj(id) = &item
            {
                self.fire(super::effects::Event::new(crate::scenario::EventKind::Take).object(id));
            }
            self.advance(1);
        }
        true
    }

    /// `give_item` effect: the named carrier, else the best one, else the floor.
    pub(super) fn give_item(&mut self, obj: &str, to: Option<&str>) {
        let item = Item::Obj(obj.to_string());
        // The named member if it fits in their slots without overloading
        // them, else whoever would take it.
        let carrier = to
            .and_then(|t| self.named_carrier(t))
            .filter(|&i| self.used_slots(i) + self.item_slots(&item) <= self.capacity(i))
            .or_else(|| self.pick_carrier(&item, None));
        match carrier {
            Some(i) => {
                self.place(&item, None, i);
                let name = self.item_name(&item);
                let who = self.st.group[i].name.clone();
                self.say(format!("({who} now carries: {name}.)"));
                self.sword_taken(obj, i);
            }
            None => {
                self.st
                    .object_loc
                    .insert(obj.to_string(), Loc::Scene(self.st.scene.clone()));
                self.st.revealed.insert(obj.to_string());
                self.st.concealed.remove(obj);
                let name = self.item_name(&item);
                self.say(format!(
                    "(Nobody has room for the {name}; it lies at your feet.)"
                ));
            }
        }
    }

    /// A follower leaving on dismissal hands back the group's things; a
    /// hireling keeps everything (their pay).
    pub(super) fn hand_back(&mut self, i: usize) {
        if self.st.group[i].role != Role::Follower {
            return;
        }
        let name = self.st.group[i].name.clone();
        for o in self.objects_of(i) {
            let item = Item::Obj(o.clone());
            match self.pick_carrier(&item, Some(i)) {
                Some(to) => self.place(&item, Some(i), to),
                None => {
                    self.st
                        .object_loc
                        .insert(o.clone(), Loc::Scene(self.st.scene.clone()));
                }
            }
            let n = self.item_name(&item);
            self.say(format!("{name} hands back the {n}."));
            if let Some(to) = self.st.holder(&o) {
                self.sword_taken(&o, to);
            }
        }
    }

    // -- finding items -------------------------------------------------------

    /// Items carried by the group (or only by `among`) that the words name.
    pub(super) fn find_held(&self, words: &[String], among: Option<usize>) -> Held {
        if words.is_empty() {
            return Held::None;
        }
        let mut found: Vec<(usize, Item, usize)> = Vec::new();
        for i in 0..self.st.group.len() {
            if among.is_some_and(|a| a != i) {
                continue;
            }
            for o in self.objects_of(i) {
                if let Some(s) = self.score(words, &actions::Ref::Obj(o.clone())) {
                    found.push((s, Item::Obj(o), i));
                }
            }
            for g in &self.st.group[i].gear {
                let head: Vec<String> = tokenize(&gear_name(g))
                    .iter()
                    .map(|w| self.sc.canonical(w).to_string())
                    .collect();
                let all = words.iter().all(|w| {
                    let w = self.sc.canonical(w);
                    head.iter()
                        .any(|h| h == w || w.strip_suffix('s').is_some_and(|s| s == h))
                });
                if all {
                    found.push((words.len(), Item::Gear(g.clone()), i));
                }
            }
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        let Some(top) = found.first().map(|f| f.0) else {
            return Held::None;
        };
        let best: Vec<(Item, usize)> = found
            .into_iter()
            .filter(|f| f.0 == top)
            .map(|f| (f.1, f.2))
            .collect();
        if best.len() == 1 {
            let (item, i) = best.into_iter().next().unwrap();
            Held::One(item, i)
        } else {
            Held::Many(
                best.iter()
                    .map(|(it, i)| format!("{}'s {}", self.st.group[*i].name, self.item_name(it)))
                    .collect(),
            )
        }
    }

    // -- inventory -----------------------------------------------------------

    /// A member's load for the character sheet.
    pub(super) fn load_of(&self, i: usize) -> crate::party::Load {
        let m = &self.st.group[i];
        let mut items: Vec<String> = m.gear.iter().map(|g| gear_name(g)).collect();
        items.extend(
            self.objects_of(i)
                .iter()
                .map(|o| self.item_name(&Item::Obj(o.clone()))),
        );
        crate::party::Load {
            used: self.used_slots(i),
            capacity: self.capacity(i),
            items,
        }
    }

    pub(super) fn load_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for i in 0..self.st.group.len() {
            let m = &self.st.group[i];
            let mut items: Vec<String> = m.gear.iter().map(|g| gear_name(g)).collect();
            items.extend(
                self.objects_of(i)
                    .iter()
                    .map(|o| self.item_name(&Item::Obj(o.clone()))),
            );
            let used = self.used_slots(i);
            let cap = self.capacity(i);
            let mut head = format!("  {} ({}) {used}/{cap} slots", m.name, m.role_name());
            if used > cap {
                head.push_str(", overloaded");
            }
            if !m.is_up() {
                head.push_str(&format!(", {}", m.status_text()));
            }
            let list = if items.is_empty() {
                "nothing".to_string()
            } else {
                items.join(", ")
            };
            let money = crate::scenario::money_text(m.money);
            lines.push(format!("{head}: {list}; {money}"));
        }
        lines
    }
}

/// `leather_armour` -> `leather armour`.
pub(super) fn gear_name(g: &str) -> String {
    g.replace('_', " ")
}
