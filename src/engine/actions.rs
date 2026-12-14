//! Player commands: noun resolution, authored interactions (spec 5.3) and
//! the built-in verbs.

use super::cond::EvalCtx;
use super::effects::Event;
use super::load::Held;
use super::*;
use crate::parser::{Parsed, direction, tokenize};
use crate::scenario::{EventKind, Interaction, With, base_id};

/// Something a noun phrase can name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Ref {
    Obj(String),
    Npc(String),
    Member(usize),
    Enc(String),
}

enum Found {
    None,
    One(Ref),
    Many(Vec<Ref>),
}

const HELP: &str = "Commands: look, examine <thing>, take/drop <thing>, give <thing> to <member>, take <thing> from <member>, \
<member>, take <thing>, inventory, status [member or number] (a character sheet; also `sheet`), search [thing], \
go <direction or place> (or n, s, e, w, u, d), open/close <thing>, light/douse torch, talk to <someone>, \
ask <someone> about <topic>, recruit/dismiss <someone>, order <member> first|last, wait [minutes], camp (8 hours), time, \
attack <foes>; in combat: fight, flee [direction], parley, surrender. Scenario verbs (read, swear, sneak...) work \
on the things they fit. save [file], load <file> and exit (or quit: asks, then saves) are handled by the command line; Ctrl+C saves and exits.";

fn singular(w: &str) -> Option<&str> {
    w.strip_suffix("es")
        .filter(|s| s.len() > 2)
        .or_else(|| w.strip_suffix('s').filter(|s| s.len() > 2))
}

/// Spec 7.3: a camp lasts 8 hours.
const CAMP_MINUTES: u32 = 480;

impl Game {
    pub(super) fn run_command(&mut self, input: &str) {
        if self.st.pending.is_some() && self.answer_pending(input) {
            return;
        }
        if self.st.pending_camp {
            self.st.pending_camp = false;
            let word = input.trim().to_lowercase();
            if matches!(word.as_str(), "yes" | "y" | "ok" | "sure" | "confirm") {
                self.camp(true);
                return;
            }
            self.say("You decide not to camp.".into());
            if matches!(word.as_str(), "no" | "n" | "cancel" | "never mind") {
                return;
            }
        }
        // `hobb, take the rope`: an order to one member.
        if let Some((who, rest)) = input.split_once(',')
            && let Found::One(Ref::Member(actor)) = self.resolve(&tokenize(who), false)
        {
            self.member_order(actor, rest);
            return;
        }
        let parsed = match self.parser.parse(input) {
            Ok(p) => p,
            Err(e) => {
                self.say(e);
                return;
            }
        };
        if self.st.mode == Mode::Combat {
            self.combat_command(&parsed);
            return;
        }
        if self.load_command(&parsed) {
            return;
        }
        // Taking what you already hold never re-runs an interaction.
        if parsed.verb == "take"
            && let Found::One(Ref::Obj(id)) = self.resolve(&parsed.direct, true)
            && self.st.carried(&id)
        {
            self.say("You already have that.".into());
            return;
        }
        if self.try_interactions(&parsed) {
            return;
        }
        self.builtin(&parsed);
    }

    fn combat_command(&mut self, p: &Parsed) {
        match p.verb.as_str() {
            "attack" => self.combat_fight(),
            "flee" | "go" => self.combat_flee(&p.direct),
            "parley" | "talk" | "ask" => self.combat_parley(),
            "surrender" => self.combat_surrender(),
            "look" | "status" | "sheet" | "inventory" | "time" | "help" | "examine" => {
                self.builtin(p)
            }
            _ => self.say(
                "You are fighting! `fight`, `flee <direction>`, `parley` or `surrender`.".into(),
            ),
        }
    }

    // -- resolution ------------------------------------------------------------

    /// Words naming a referent: (head words, modifier words), canonical.
    fn words_of(&self, r: &Ref) -> (Vec<String>, Vec<String>) {
        let sc = &self.sc;
        let canon = |w: &str| sc.canonical(&w.to_lowercase()).to_string();
        let mut head = Vec::new();
        let mut modifiers = Vec::new();
        match r {
            Ref::Obj(id) => {
                let o = &sc.objects[id];
                head.extend(o.nouns.iter().map(|w| canon(w)));
                head.extend(tokenize(&o.name).iter().map(|w| canon(w)));
                modifiers.extend(o.adjectives.iter().map(|w| canon(w)));
            }
            Ref::Npc(id) => {
                head.extend(id.split('_').map(canon));
                head.push(canon(id));
                head.extend(tokenize(&self.npc_name(id)).iter().map(|w| canon(w)));
                if let Some(n) = sc.npc(id) {
                    if let Some(c) = &n.character {
                        head.push(canon(c));
                    }
                    if let Some(e) = &n.encounter {
                        for m in &sc.encounters[e].members {
                            if let Some(name) = &m.name {
                                head.push(canon(name));
                            }
                        }
                    }
                }
            }
            Ref::Member(i) => {
                let m = &self.st.group[*i];
                head.extend(tokenize(&m.name).iter().map(|w| canon(w)));
                head.push(canon(&m.id));
            }
            Ref::Enc(id) => {
                let e = &sc.encounters[id];
                head.extend(tokenize(&e.name).iter().map(|w| canon(w)));
                for m in &e.members {
                    let c = &sc.creatures[&m.creature];
                    head.extend(tokenize(&c.name).iter().map(|w| canon(w)));
                    head.extend(c.kinds.iter().map(|w| canon(w)));
                    if let Some(n) = &m.name {
                        head.push(canon(n));
                    }
                }
                head.push("creatures".into());
                head.push("enemies".into());
                head.push("them".into());
            }
        }
        (head, modifiers)
    }

    pub(super) fn score(&self, words: &[String], r: &Ref) -> Option<usize> {
        let (head, modifiers) = self.words_of(r);
        let mut has_head = false;
        for w in words {
            let cands = [Some(w.as_str()), singular(w)];
            let mut matched = false;
            for c in cands.into_iter().flatten() {
                let c = self.sc.canonical(c);
                if head.iter().any(|h| h == c) {
                    has_head = true;
                    matched = true;
                    break;
                }
                if modifiers.iter().any(|m| m == c) {
                    matched = true;
                    break;
                }
            }
            if !matched {
                return None;
            }
        }
        has_head.then_some(words.len())
    }

    fn pick(&self, words: &[String], cands: Vec<Ref>) -> Found {
        if words.is_empty() {
            return Found::None;
        }
        let mut scored: Vec<(usize, Ref)> = cands
            .into_iter()
            .filter_map(|r| self.score(words, &r).map(|s| (s, r)))
            .collect();
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));
        match scored.len() {
            0 => Found::None,
            1 => Found::One(scored.remove(0).1),
            _ => {
                let top = scored[0].0;
                let best: Vec<Ref> = scored
                    .into_iter()
                    .filter(|(s, _)| *s == top)
                    .map(|(_, r)| r)
                    .collect();
                let copies_of_one = best.iter().all(|r| {
                    matches!((r, &best[0]), (Ref::Obj(a), Ref::Obj(b)) if base_id(a) == base_id(b))
                });
                if best.len() == 1 || copies_of_one {
                    // Copies are interchangeable: any one will do.
                    Found::One(best.into_iter().next().unwrap())
                } else {
                    Found::Many(best)
                }
            }
        }
    }

    /// Resolve a noun phrase among things in reach.
    fn resolve(&self, words: &[String], objects_only: bool) -> Found {
        let mut cands: Vec<Ref> = self
            .scene_objects()
            .into_iter()
            .chain(self.carried_objects())
            .map(Ref::Obj)
            .collect();
        if !objects_only {
            cands.extend(self.npcs_here().into_iter().map(Ref::Npc));
            cands.extend((0..self.st.group.len()).map(Ref::Member));
            cands.extend(
                self.encounters_here()
                    .into_iter()
                    .filter(|e| self.npc_for_encounter(e).is_none())
                    .map(Ref::Enc),
            );
        }
        self.pick(words, cands)
    }

    fn ref_name(&self, r: &Ref) -> String {
        match r {
            Ref::Obj(id) => self.sc.objects[id].name.clone(),
            Ref::Npc(id) => self.npc_name(id),
            Ref::Member(i) => self.st.group[*i].name.clone(),
            Ref::Enc(id) => self.sc.encounters[id].name.clone(),
        }
    }

    fn ambiguous(&mut self, refs: &[Ref]) {
        let names: Vec<String> = refs.iter().map(|r| self.ref_name(r)).collect();
        self.say(format!("Which do you mean: {}?", names.join(" or ")));
    }

    // -- authored interactions -------------------------------------------------

    /// The object among `ids` that an interaction's `with` stands for. A tag
    /// matches only things the group carries; if several different kinds of
    /// thing would fit, nothing is picked (the player must name one).
    fn bind_with(&self, w: &With, ids: &[String]) -> Option<String> {
        if *w == With::Object(crate::scenario::model::WITH_MONEY.into()) {
            return self
                .cmd_money
                .map(|_| crate::scenario::model::WITH_MONEY.into());
        }
        let fits: Vec<&String> = ids
            .iter()
            .filter(|id| match w {
                With::Object(o) => base_id(id) == o && o != crate::scenario::model::WITH_MONEY,
                With::Tag(t) => {
                    self.st.carried(id)
                        && self
                            .sc
                            .objects
                            .get(*id)
                            .is_some_and(|o| o.tags.contains(&t.tag))
                }
            })
            .collect();
        let first = fits.first()?;
        fits.iter()
            .all(|id| base_id(id) == base_id(first))
            .then(|| (*first).clone())
    }

    fn verb_matches(&self, inter: &Interaction, p: &Parsed) -> bool {
        inter.verbs.iter().any(|v| {
            let v = tokenize(v).join(" ");
            v == p.phrase || (p.builtin && v == p.verb)
        })
    }

    /// Text of an object the player could be alluding to.
    fn host_text(&self, id: &str) -> String {
        let o = &self.sc.objects[id];
        let mut t = o.name.clone();
        if let Some(d) = &o.description {
            t.push(' ');
            t.push_str(d.get(crate::scenario::Sense::Light));
        }
        for i in &o.interactions {
            if let Some(x) = &i.text {
                t.push(' ');
                t.push_str(x.get(crate::scenario::Sense::Light));
            }
        }
        t.to_lowercase()
    }

    /// Spec 5.3: find the interaction the command means and run it.
    fn try_interactions(&mut self, p: &Parsed) -> bool {
        let sc = self.sc.clone();
        self.cmd_money = crate::scenario::parse_money(&p.direct)
            .or_else(|| crate::scenario::parse_money(&p.indirect));
        let hosts: Vec<String> = self
            .scene_objects()
            .into_iter()
            .chain(self.carried_objects())
            .collect();
        // Nouns may also name an interaction's `with` object that is not in
        // reach yet (`take sword` from the sarcophagus).
        let mut cands: Vec<Ref> = hosts.iter().cloned().map(Ref::Obj).collect();
        for h in &hosts {
            for i in &sc.objects[h].interactions {
                if let Some(crate::scenario::With::Object(w)) = &i.with
                    && sc.objects.contains_key(w)
                    && !cands.contains(&Ref::Obj(w.clone()))
                {
                    cands.push(Ref::Obj(w.clone()));
                }
            }
        }
        let mut mentioned = Vec::new();
        let mut unresolved = p.direct.is_empty();
        for words in [&p.direct, &p.indirect] {
            match self.pick(words, cands.clone()) {
                Found::One(Ref::Obj(id)) => mentioned.push(id),
                Found::Many(refs) => {
                    // Prefer an ambiguity among hosts that have this verb.
                    let with_verb: Vec<Ref> = refs
                        .iter()
                        .filter(|r| matches!(r, Ref::Obj(id) if sc.objects[id].interactions.iter().any(|i| self.verb_matches(i, p))))
                        .cloned()
                        .collect();
                    // Or among things some host's `with` would take
                    // (`put bundle in brazier`: the kindling, not the torches).
                    let fits_with: Vec<String> = refs
                        .iter()
                        .filter_map(|r| match r {
                            Ref::Obj(id) => Some(id.clone()),
                            _ => None,
                        })
                        .filter(|id| {
                            hosts.iter().any(|h| {
                                sc.objects[h].interactions.iter().any(|i| {
                                    self.verb_matches(i, p)
                                        && i.with.as_ref().is_some_and(|w| {
                                            self.bind_with(w, std::slice::from_ref(id)).is_some()
                                        })
                                })
                            })
                        })
                        .collect();
                    if with_verb.len() == 1 {
                        if let Ref::Obj(id) = &with_verb[0] {
                            mentioned.push(id.clone());
                        }
                    } else if !fits_with.is_empty()
                        && fits_with
                            .iter()
                            .all(|id| base_id(id) == base_id(&fits_with[0]))
                    {
                        mentioned.push(fits_with[0].clone());
                    } else if !words.is_empty() && words == &p.direct {
                        unresolved = true;
                    }
                }
                _ => {
                    if !words.is_empty() && words == &p.direct {
                        unresolved = true;
                    }
                }
            }
        }
        let two_nouns = !p.direct.is_empty() && !p.indirect.is_empty();
        let named = |id: &str| mentioned.iter().any(|m| base_id(m) == base_id(id));
        // (host, interaction index, object bound to `with`)
        let mut found: Vec<(String, usize, Option<String>)> = Vec::new();
        for h in &hosts {
            for (idx, inter) in sc.objects[h].interactions.iter().enumerate() {
                if !self.verb_matches(inter, p) {
                    continue;
                }
                let bound = match &inter.with {
                    None => named(h).then_some(None),
                    // Two nouns named (`put rags in brazier`): both must be
                    // this host and its `with`, so `put coin in brazier` does
                    // not run the rags interaction.
                    Some(w) if two_nouns => {
                        if named(h) {
                            self.bind_with(w, &mentioned).map(Some)
                        } else {
                            None
                        }
                    }
                    Some(w) => self
                        .bind_with(w, &mentioned)
                        .or_else(|| {
                            if named(h) {
                                self.bind_with(w, &hosts)
                            } else {
                                None
                            }
                        })
                        .map(Some),
                };
                if let Some(b) = bound {
                    found.push((h.clone(), idx, b));
                }
            }
        }
        if found.is_empty() && unresolved {
            // `swear oath`, `sneak past goblins`: one thing here answers to
            // this verb. Built-in verbs need the noun to fit the thing.
            let mut by_host: Vec<String> = Vec::new();
            for h in &hosts {
                if sc.objects[h]
                    .interactions
                    .iter()
                    .any(|i| self.verb_matches(i, p))
                {
                    // A bare built-in verb (`light`) keeps its built-in
                    // meaning rather than picking a random authored host.
                    let fits = !p.builtin
                        || !p.direct.is_empty()
                            && p.direct.iter().all(|w| {
                                let text = self.host_text(h);
                                text.contains(w.as_str())
                                    || singular(w).is_some_and(|s| text.contains(s))
                            });
                    if fits {
                        by_host.push(h.clone());
                    }
                }
            }
            if by_host.len() == 1 {
                let h = &by_host[0];
                for (idx, inter) in sc.objects[h].interactions.iter().enumerate() {
                    if !self.verb_matches(inter, p) {
                        continue;
                    }
                    // An unknown noun never stands for a `with` object:
                    // `put coin` must not feed the kindling to the brazier.
                    match &inter.with {
                        None => found.push((h.clone(), idx, None)),
                        Some(w) => {
                            if let Some(b) = self.bind_with(w, &mentioned) {
                                found.push((h.clone(), idx, Some(b)));
                            }
                        }
                    }
                }
            }
        }
        for (h, idx, bound) in found {
            let inter = sc.objects[&h].interactions[idx].clone();
            if bound.as_deref() == Some(crate::scenario::model::WITH_MONEY) {
                let cp = self.cmd_money.unwrap_or(0);
                if cp > self.spendable_money() {
                    let have = crate::scenario::money_text(self.spendable_money());
                    self.say(format!(
                        "You don't have that much. The group has {have} (hirelings' purses are their own)."
                    ));
                    return true;
                }
                self.with_money = Some(cp);
                self.with_obj = None;
            } else {
                self.with_money = None;
                self.with_obj = bound;
            }
            let mut ctx = EvalCtx::default();
            self.disarm_context = inter
                .effects
                .iter()
                .any(|e| matches!(e, crate::scenario::Effect::Disable(_)));
            let ok = match &inter.cond {
                Some(c) => self.eval(c, &mut ctx),
                None => true,
            };
            self.disarm_context = false;
            let minutes = inter.minutes.unwrap_or(1);
            if ok {
                if let Some(t) = &inter.text {
                    let s = self.render(t);
                    self.say(s);
                }
                self.run_effects(&inter.effects);
                if let Some(id) = &inter.id {
                    self.fire(Event::new(EventKind::Use).interaction(id).object(&h));
                }
                self.advance(self.action_minutes(minutes));
                return true;
            }
            if let Some(b) = &inter.otherwise {
                self.run_branch(b);
                self.advance(self.action_minutes(minutes));
                return true;
            }
            if ctx.check_failed {
                self.say("You fail.".into());
                self.advance(self.action_minutes(minutes));
                return true;
            }
            // Any other false condition: the interaction is invisible.
        }
        false
    }

    // -- built-in verbs --------------------------------------------------------

    fn builtin(&mut self, p: &Parsed) {
        let sc = self.sc.clone();
        match p.verb.as_str() {
            "look"
                if p.direct.is_empty()
                    && matches!(p.prep.as_deref(), Some("in" | "into" | "inside"))
                    && !p.indirect.is_empty() =>
            {
                self.look_in(&p.indirect)
            }
            "look" if p.direct.is_empty() => self.describe_scene(false),
            "put" => self.put_in(p),
            "look" | "examine" => self.examine(&p.direct),
            "help" => self.say(HELP.into()),
            "time" => {
                let c = self.st.clock();
                self.say(format!("It is {c}."));
            }
            "inventory" => self.inventory(),
            "status" if p.direct.is_empty() => self.status(),
            "status" | "sheet" => self.sheet(&p.direct),
            "wait" => {
                let n = p
                    .direct
                    .first()
                    .and_then(|w| w.parse::<u32>().ok())
                    .unwrap_or(10)
                    .min(600);
                self.say(format!("You wait {n} minutes."));
                self.advance(n);
            }
            "camp" => self.camp(false),
            "go" => self.go(&p.direct),
            "take" => self.take(&p.direct, None),
            "drop" => self.drop_item(&p.direct),
            // `look in <container>` lists what it holds; elsewhere it searches.
            "search"
                if p.phrase == "look in"
                    && matches!(self.resolve(&p.direct, true), Found::One(Ref::Obj(ref id)) if self.is_container(id)) =>
            {
                self.look_in(&p.direct)
            }
            "search" => self.search(&p.direct),
            "open" | "close" => self.open_close(&p.direct, p.verb == "open"),
            "unlock" | "lock" => match self.resolve(&p.direct, true) {
                Found::One(_) => self.say("You don't have anything that fits the lock.".into()),
                _ => self.say("You don't see that here.".into()),
            },
            "light" => {
                if self.has_light_source() {
                    self.st.light_on = true;
                    self.say("You light a torch.".into());
                } else {
                    self.say("You have nothing to light.".into());
                }
            }
            "douse" => {
                if self.st.light_on {
                    self.st.light_on = false;
                    self.say("You put out your light.".into());
                } else {
                    self.say("You have no light burning.".into());
                }
            }
            "talk" => self.talk(&p.direct, None),
            "ask" => {
                if p.indirect.is_empty() {
                    self.say("Ask whom about what? (ask <someone> about <topic>)".into());
                } else {
                    self.talk(&p.direct, Some(&p.indirect));
                }
            }
            "parley" => self.talk(&p.direct, None),
            "recruit" => self.recruit(&p.direct),
            "dismiss" => match self.resolve(&p.direct, false) {
                Found::One(Ref::Member(i)) if self.st.group[i].role != Role::Pc => {
                    let id = self.st.group[i].id.clone();
                    self.dismiss(&id);
                }
                _ => self.say("Dismiss whom?".into()),
            },
            "order" => self.order(&p.direct),
            "attack" => {
                let target = if p.direct.is_empty() {
                    self.encounters_here()
                        .into_iter()
                        .find(|e| {
                            !self.st.encounters[e].defeated() && self.npc_for_encounter(e).is_none()
                        })
                        .map(Ref::Enc)
                } else {
                    match self.resolve(&p.direct, false) {
                        Found::One(r) => Some(r),
                        _ => None,
                    }
                };
                match target {
                    Some(Ref::Enc(e)) => {
                        let surprise = if self.st.encounters[&e].attitude == "unaware" {
                            "party"
                        } else {
                            "none"
                        };
                        self.start_combat(&[e], surprise);
                    }
                    Some(Ref::Npc(n)) => match sc.npc(&n).and_then(|n| n.encounter.clone()) {
                        Some(e) => self.start_combat(&[e], "none"),
                        None => self.say("You can't bring yourself to do that.".into()),
                    },
                    Some(_) => self.say("Violence isn't the answer to this one.".into()),
                    None => self.say("There is nothing here to fight.".into()),
                }
            }
            "flee" => self.say("There is nothing to flee from.".into()),
            "surrender" => self.say("Nobody here wants your surrender.".into()),
            "break" => match self.resolve(&p.direct, true) {
                Found::One(Ref::Obj(id)) if sc.objects[&id].rules.contains_key("unbreakable") => {
                    self.say("It is far too solid to break.".into())
                }
                Found::One(_) => self.say("You can't break that.".into()),
                _ => self.say("You don't see that here.".into()),
            },
            _ => {
                if self.resolve(&p.direct, false).is_none() && !p.direct.is_empty() {
                    self.say("You don't see that here.".into());
                } else {
                    self.say("Nothing happens.".into());
                }
            }
        }
    }

    /// `look in <container>` (spec 5.3).
    fn look_in(&mut self, words: &[String]) {
        match self.resolve(words, true) {
            Found::One(Ref::Obj(id)) if self.is_container(&id) => {
                let line = self
                    .contents_line(&id)
                    .unwrap_or_else(|| format!("The {} is empty.", self.sc.objects[&id].name));
                self.say(line);
            }
            Found::One(Ref::Obj(id)) => {
                let n = self.sc.objects[&id].name.clone();
                self.say(format!("You can't look inside the {n}."));
            }
            Found::Many(refs) => self.ambiguous(&refs),
            _ => self.say("You don't see that here.".into()),
        }
    }

    /// Built-in `put <thing> in <container>` (spec 5.3), when no authored
    /// interaction took the command.
    fn put_in(&mut self, p: &Parsed) {
        if !matches!(
            p.prep.as_deref(),
            Some("in" | "into" | "inside" | "on" | "onto")
        ) {
            self.say("Put it where? (put <thing> in <container>)".into());
            return;
        }
        let container = match self.resolve(&p.indirect, true) {
            Found::One(Ref::Obj(id)) if self.is_container(&id) => id,
            Found::One(Ref::Obj(id)) => {
                let n = self.sc.objects[&id].name.clone();
                self.say(format!("You can't put things in the {n}."));
                return;
            }
            Found::Many(refs) => return self.ambiguous(&refs),
            _ => return self.say("You don't see that here.".into()),
        };
        let item = match self.resolve(&p.direct, true) {
            Found::One(Ref::Obj(id)) if self.st.carried(&id) => id,
            Found::One(Ref::Obj(_)) => return self.say("You aren't carrying that.".into()),
            Found::Many(refs) => return self.ambiguous(&refs),
            _ => return self.say("You don't have that.".into()),
        };
        if item == container {
            return self.say("That won't fit inside itself.".into());
        }
        self.st
            .object_loc
            .insert(item.clone(), Loc::In(container.clone()));
        let (i, c) = (
            &self.sc.objects[&item].name,
            &self.sc.objects[&container].name,
        );
        self.say(format!("You put the {i} in the {c}."));
        self.fire(Event::new(EventKind::Drop).object(&item));
        self.advance(1);
    }

    fn examine(&mut self, words: &[String]) {
        let sc = self.sc.clone();
        if words.is_empty() {
            self.describe_scene(false);
            return;
        }
        match self.resolve(words, false) {
            Found::One(Ref::Obj(id)) => {
                let o = &sc.objects[&id];
                let text = self
                    .st
                    .descriptions
                    .get(&id)
                    .cloned()
                    .or_else(|| o.description.clone());
                match text {
                    Some(t) => {
                        let s = self.render(&t);
                        self.say(s);
                    }
                    None => self.say(format!("You see nothing special about the {}.", o.name)),
                }
                let st = &self.st.object_state[&id];
                if let Some(open) = st.get("open").and_then(|v| v.as_bool()) {
                    self.say(format!("It is {}.", if open { "open" } else { "closed" }));
                }
                if let Some(line) = self.contents_line(&id) {
                    self.say(line);
                }
            }
            Found::One(Ref::Npc(id)) => {
                let name = self.npc_name(&id);
                let n = sc.npc(&id).unwrap();
                let what = match &n.character {
                    Some(c) => {
                        let d = &sc.characters[c];
                        format!(
                            "{name}, {} ({}).",
                            d.occupation.as_deref().unwrap_or("villager"),
                            if d.role == Role::Hireling {
                                "could be hired"
                            } else {
                                "could follow you"
                            }
                        )
                    }
                    None => format!("{name}."),
                };
                self.say(what);
                if !n.topics.is_empty() {
                    let topics: Vec<String> = n
                        .topics
                        .keys()
                        .filter(|k| *k != "_default")
                        .map(|k| k.replace('_', " "))
                        .collect();
                    if !topics.is_empty() {
                        self.say(format!("You could ask about: {}.", topics.join(", ")));
                    }
                }
            }
            Found::One(Ref::Member(i)) => {
                for l in self.st.group[i].sheet(Some(&self.load_of(i))) {
                    self.say(l);
                }
            }
            Found::One(Ref::Enc(e)) => {
                let def = &sc.encounters[&e];
                let es = &self.st.encounters[&e];
                let alive: Vec<String> = es
                    .members
                    .iter()
                    .filter(|m| m.status == FoeStatus::Alive)
                    .map(|m| m.name.clone())
                    .collect();
                if let Some(t) = &def.description {
                    let s = self.render(t);
                    self.say(s);
                }
                if alive.is_empty() {
                    self.say(format!("The {} are no longer a threat.", def.name));
                } else {
                    self.say(format!("{} ({}).", capital(&def.name), alive.join(", ")));
                }
            }
            Found::Many(refs) => self.ambiguous(&refs),
            Found::None => {
                // Exits can be looked at too.
                if let Some((tid, _)) = self.match_exit(words) {
                    let d = sc
                        .transition(&tid)
                        .and_then(|t| t.ends.get(&self.st.scene))
                        .and_then(|e| e.description.clone());
                    match d {
                        Some(t) => {
                            let s = self.render(&t);
                            self.say(s);
                        }
                        None => self.say("A way out.".into()),
                    }
                } else {
                    self.say("You don't see that here.".into());
                }
            }
        }
    }

    fn inventory(&mut self) {
        self.say("Each member's load (slots used / Strength):".into());
        for l in self.load_lines() {
            self.say(l);
        }
        if self.anyone_overloaded() {
            self.say("Someone is overloaded: travel and exploration take twice as long.".into());
        }
        if self.st.light_on && self.has_light_source() {
            self.say("A light is burning.".into());
        }
    }

    /// `sheet [member]`: the full DCC character sheet of one member, or of
    /// every PC and hireling.
    fn sheet(&mut self, words: &[String]) {
        let who: Vec<usize> = if words.is_empty() {
            (0..self.st.group.len())
                .filter(|i| self.st.group[*i].is_active_role())
                .collect()
        } else if let [n] = words
            && let Ok(n) = n.trim_start_matches('#').parse::<usize>()
        {
            // The number `status` shows in front of the member.
            if n == 0 || n > self.st.group.len() {
                self.say(format!(
                    "No one is number {n}: the group has {} (see `status`).",
                    self.st.group.len()
                ));
                return;
            }
            vec![n - 1]
        } else {
            match self.resolve(words, false) {
                Found::One(Ref::Member(i)) => vec![i],
                Found::Many(refs) => {
                    self.ambiguous(&refs);
                    return;
                }
                _ => {
                    self.say("No one in the group by that name.".into());
                    return;
                }
            }
        };
        for i in who {
            // A blank line first keeps the box clear of the prompt.
            self.say(String::new());
            for l in self.st.group[i].sheet(Some(&self.load_of(i))) {
                self.say(l);
            }
        }
    }

    fn status(&mut self) {
        let c = self.st.clock();
        self.say(format!("It is {c}. Marching order:"));
        let lines: Vec<String> = self
            .st
            .group
            .iter()
            .enumerate()
            .map(|(i, m)| format!("{}.{}", i + 1, roster_line(m)))
            .collect();
        for l in lines {
            self.say(l);
        }
        self.say("(`status <name>` shows a character sheet.)".into());
    }

    /// An exit from here matching a direction or the words of its end.
    pub(super) fn match_exit(&self, words: &[String]) -> Option<(String, String)> {
        let sc = &self.sc;
        let dir = (words.len() == 1).then(|| direction(&words[0])).flatten();
        for (tid, to) in self.exits() {
            let t = sc.transition(&tid)?;
            let end = t.ends.get(&self.st.scene);
            if let (Some(d), Some(end)) = (dir, end)
                && end.direction.as_deref() == Some(d)
            {
                return Some((tid, to));
            }
        }
        if dir.is_some() {
            return None;
        }
        for (tid, to) in self.exits() {
            let t = sc.transition(&tid)?;
            let mut names: Vec<String> = t
                .ends
                .get(&self.st.scene)
                .map(|e| e.words.clone())
                .unwrap_or_default();
            if let Some(s) = sc.scene(&to) {
                names.extend(tokenize(&s.name));
                names.push(to.clone());
            }
            let names: Vec<&str> = names.iter().map(|n| sc.canonical(n)).collect();
            if !words.is_empty()
                && words.iter().all(|w| {
                    names.contains(&sc.canonical(w))
                        || singular(w).is_some_and(|s| names.contains(&sc.canonical(s)))
                })
            {
                return Some((tid, to));
            }
        }
        None
    }

    fn go(&mut self, words: &[String]) {
        let sc = self.sc.clone();
        if words.is_empty() {
            self.say("Go where?".into());
            return;
        }
        let Some((tid, to)) = self.match_exit(words) else {
            self.say("You can't go that way.".into());
            return;
        };
        let t = sc.transition(&tid).unwrap();
        if let Some(req) = &t.requires
            && !self.eval(req, &mut EvalCtx::default())
        {
            self.say("You can't go that way right now.".into());
            return;
        }
        if let Some(b) = &t.barrier {
            let open = self
                .st
                .object_state
                .get(b)
                .and_then(|s| s.get("open"))
                .and_then(|v| v.as_bool());
            if open == Some(false) {
                self.say(format!("The {} is closed.", sc.objects[b].name));
                return;
            }
        }
        let from = self.st.scene.clone();
        self.fire(Event::new(EventKind::Leave).scene(&from).via(Some(&tid)));
        if self.st.ended.is_some() || self.st.mode == Mode::Combat {
            return;
        }
        self.enter_scene(&to, Some(&tid));
        self.advance(self.action_minutes(t.minutes));
    }

    /// Pick something up. `actor` is the member ordered to take it; by
    /// default the member with the most free slots does (spec 7.2).
    fn take(&mut self, words: &[String], actor: Option<usize>) {
        let sc = self.sc.clone();
        match self.resolve(words, false) {
            Found::One(Ref::Obj(id)) => {
                if self.st.carried(&id) {
                    match actor {
                        Some(a) => {
                            let from = self.st.holder(&id);
                            if self.transfer(Item::Obj(id), from, a, false) {
                                self.advance(1);
                            }
                        }
                        None => self.say("You already have that.".into()),
                    }
                } else if !sc.objects[&id].portable {
                    self.say("You can't take that.".into());
                } else {
                    let item = Item::Obj(id.clone());
                    let Some(to) = actor.or_else(|| self.pick_carrier(&item, None)) else {
                        self.say(format!("Nobody has room for the {}.", sc.objects[&id].name));
                        return;
                    };
                    if self.transfer(item, None, to, false) {
                        self.fire(Event::new(EventKind::Take).object(&id));
                        self.advance(1);
                    }
                }
            }
            Found::One(_) => self.say("You can't take that.".into()),
            Found::Many(refs) => self.ambiguous(&refs),
            Found::None if words.is_empty() => self.say("Take what?".into()),
            Found::None => self.say("You don't see that here.".into()),
        }
    }

    fn drop_item(&mut self, words: &[String]) {
        let sc = self.sc.clone();
        match self.resolve(words, true) {
            Found::One(Ref::Obj(id)) if self.st.carried(&id) => {
                if let Some(h) = self.st.holder(&id) {
                    let m = &self.st.group[h];
                    if m.role == Role::Hireling && m.status != Status::Dead {
                        let n = m.name.clone();
                        self.say(format!(
                            "{n} won't drop the {}: it's part of the pay.",
                            sc.objects[&id].name
                        ));
                        return;
                    }
                }
                self.st
                    .object_loc
                    .insert(id.clone(), Loc::Scene(self.st.scene.clone()));
                self.say(format!("Dropped: {}.", sc.objects[&id].name));
                self.fire(Event::new(EventKind::Drop).object(&id));
            }
            Found::Many(refs) => self.ambiguous(&refs),
            _ => self.say("You don't have that.".into()),
        }
    }

    /// Searching: one perception roll by the best searcher against every
    /// hidden thing found through the searched object (or the whole scene).
    fn search(&mut self, words: &[String]) {
        let sc = self.sc.clone();
        let targets: Vec<String> = if words.is_empty() {
            self.scene_objects()
        } else {
            match self.resolve(words, true) {
                Found::One(Ref::Obj(id)) => vec![id],
                Found::Many(refs) => {
                    self.ambiguous(&refs);
                    return;
                }
                _ => {
                    self.say("You don't see that here.".into());
                    return;
                }
            }
        };
        let here = Loc::Scene(self.st.scene.clone());
        // (id, label, dc, augur): Fox's cunning finds traps (a hidden thing
        // that can disarm a trap), Four-leafed clover finds secret doors.
        let mut hidden: Vec<(String, String, i32, &str)> = Vec::new();
        for (id, o) in &sc.objects {
            if let Some(h) = &o.hidden
                && h.find.as_ref().is_some_and(|f| targets.contains(f))
                && self.st.object_loc.get(id) == Some(&here)
                && !self.st.revealed.contains(id)
            {
                let trap = o.interactions.iter().any(|i| {
                    i.effects
                        .iter()
                        .any(|e| matches!(e, crate::scenario::Effect::Disable(_)))
                });
                let augur = if trap { "find_traps" } else { "" };
                hidden.push((id.clone(), o.name.clone(), h.dc, augur));
            }
        }
        for t in &sc.transitions {
            if let Some(h) = &t.hidden {
                let touches = t.from == self.st.scene || t.to == self.st.scene;
                if touches
                    && h.find.as_ref().is_some_and(|f| targets.contains(f))
                    && !self.st.revealed.contains(&t.id)
                {
                    hidden.push((
                        t.id.clone(),
                        "a hidden way".into(),
                        h.dc,
                        "find_secret_doors",
                    ));
                }
            }
        }
        // [A] perception die by sight: d20 in light, d16 by infravision, d10 by touch.
        let die = match self.sense() {
            crate::scenario::Sense::Light => 20,
            crate::scenario::Sense::Infravision => 16,
            crate::scenario::Sense::Touch => 10,
        };
        let Some(best) = self
            .active_up()
            .into_iter()
            .max_by_key(|i| (self.st.group[*i].modifier("Personality"), -(*i as i32)))
        else {
            return;
        };
        let searcher = self.st.group[best].clone();
        let (name, m) = (searcher.name.clone(), searcher.modifier("Personality"));
        let roll = self.rng.die(die);
        self.say(format!(
            "{name} searches carefully. (d{die} {roll}{m:+} = {})",
            roll + m
        ));
        let mut found = Vec::new();
        for (id, label, dc, augur) in hidden {
            let lucky = if augur.is_empty() {
                0
            } else {
                searcher.lucky(augur)
            };
            if roll + m + lucky >= dc {
                if lucky != 0 && roll + m < dc {
                    self.say(format!("({name}'s birth augur helps: {lucky:+}.)"));
                }
                self.st.revealed.insert(id);
                found.push(label);
            }
        }
        if found.is_empty() {
            self.say("You find nothing new.".into());
        } else {
            self.say(format!("You find: {}.", found.join(", ")));
        }
        self.advance(self.action_minutes(10));
    }

    fn open_close(&mut self, words: &[String], open: bool) {
        let sc = self.sc.clone();
        match self.resolve(words, true) {
            Found::One(Ref::Obj(id)) => {
                let st = self.st.object_state.get(&id).cloned().unwrap_or_default();
                let Some(is_open) = st.get("open").and_then(|v| v.as_bool()) else {
                    self.say(format!(
                        "You can't {} that.",
                        if open { "open" } else { "close" }
                    ));
                    return;
                };
                let locked = st.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
                if open && locked {
                    self.say("It's locked.".into());
                } else if is_open == open {
                    self.say(format!(
                        "It's already {}.",
                        if open { "open" } else { "closed" }
                    ));
                } else {
                    self.st
                        .object_state
                        .entry(id.clone())
                        .or_default()
                        .insert("open".into(), serde_json::Value::Bool(open));
                    self.say(format!(
                        "You {} the {}.",
                        if open { "open" } else { "close" },
                        sc.objects[&id].name
                    ));
                    self.advance(1);
                }
            }
            Found::Many(refs) => self.ambiguous(&refs),
            _ => self.say("You don't see that here.".into()),
        }
    }

    fn talk(&mut self, who: &[String], topic: Option<&[String]>) {
        let sc = self.sc.clone();
        let target = if who.is_empty() {
            let here = self.npcs_here();
            if here.len() == 1 {
                Found::One(Ref::Npc(here[0].clone()))
            } else {
                Found::None
            }
        } else {
            self.resolve(who, false)
        };
        let npc_id = match target {
            Found::One(Ref::Npc(n)) => n,
            Found::One(Ref::Member(i)) => {
                let id = self.st.group[i].id.clone();
                if sc.npc(&id).is_none() {
                    self.say(format!("{} has nothing to add.", self.st.group[i].name));
                    return;
                }
                id
            }
            Found::One(Ref::Enc(e)) => {
                self.parley_encounter(&e);
                return;
            }
            Found::Many(refs) => {
                self.ambiguous(&refs);
                return;
            }
            _ => {
                self.say("There's nobody here by that name.".into());
                return;
            }
        };
        let npc = sc.npc(&npc_id).unwrap();
        let name = self.npc_name(&npc_id);
        let key = match topic {
            None => {
                let topics: Vec<String> = npc
                    .topics
                    .keys()
                    .filter(|k| *k != "_default")
                    .map(|k| k.replace('_', " "))
                    .collect();
                if let Some(t) = npc.topics.get("_default").and_then(|t| t.text.clone()) {
                    let s = self.render(&t);
                    self.say(s);
                }
                if !topics.is_empty() {
                    self.say(format!(
                        "(You could ask {name} about: {}.)",
                        topics.join(", ")
                    ));
                }
                self.advance(1);
                return;
            }
            Some(words) => {
                let joined = words.join("_");
                let words_c: Vec<&str> = words.iter().map(|w| sc.canonical(w)).collect();
                npc.topics
                    .keys()
                    .find(|k| {
                        **k == joined
                            || k.split('_').all(|kw| {
                                words_c.contains(&sc.canonical(kw))
                                    || words.iter().any(|w| singular(w) == Some(kw))
                            })
                            || words_c.contains(&sc.canonical(k))
                    })
                    .cloned()
                    .or_else(|| {
                        npc.topics
                            .contains_key("_default")
                            .then(|| "_default".to_string())
                    })
            }
        };
        match key {
            Some(k) => {
                let t = npc.topics[&k].clone();
                if let Some(text) = &t.text {
                    let s = self.render(text);
                    self.say(s);
                }
                self.run_effects(&t.effects);
                self.fire(Event::new(EventKind::Talk).topic(&k));
            }
            None => self.say(format!("{name} has nothing to say about that.")),
        }
        self.advance(1);
    }

    fn recruit(&mut self, words: &[String]) {
        let sc = self.sc.clone();
        let npcs: Vec<Ref> = self.npcs_here().into_iter().map(Ref::Npc).collect();
        let target = match self.pick(words, npcs) {
            Found::None => self.resolve(words, false),
            found => found,
        };
        let npc_id = match target {
            Found::One(Ref::Npc(n)) => n,
            Found::One(Ref::Member(i)) => {
                let n = self.st.group[i].name.clone();
                self.say(format!("{n} is already with you."));
                return;
            }
            _ => {
                self.say("Recruit whom?".into());
                return;
            }
        };
        let name = self.npc_name(&npc_id);
        let Some(r) = sc.npc(&npc_id).and_then(|n| n.recruit.clone()) else {
            self.say(format!("{name} won't join you."));
            return;
        };
        if let Some(c) = &r.cond
            && !self.eval(c, &mut EvalCtx::default())
        {
            self.say(format!("{name} isn't ready to go with you yet."));
            return;
        }
        let count = self.st.group.iter().filter(|m| m.role == r.role).count() as u32;
        let max = match r.role {
            Role::Hireling => sc.party.hirelings.as_ref().and_then(|h| h.max).or(Some(2)),
            Role::Follower => sc.party.followers.as_ref().and_then(|f| f.max),
            Role::Pc => Some(0),
        };
        if max.is_some_and(|m| count >= m) {
            self.say(format!(
                "The group already has as many {}s as it can lead.",
                if r.role == Role::Hireling {
                    "hireling"
                } else {
                    "follower"
                }
            ));
            return;
        }
        self.join(&npc_id, r.role);
        self.advance(1);
    }

    // -- carrying (spec 7.2) ------------------------------------------------

    /// `give <item> to <member>` and `take <item> from <member>`. Returns
    /// false when the command is not about the group's load.
    fn load_command(&mut self, p: &Parsed) -> bool {
        match (p.verb.as_str(), p.prep.as_deref()) {
            ("give", Some("to")) => {
                let Found::One(Ref::Member(to)) = self.resolve(&p.indirect, false) else {
                    return false;
                };
                match self.find_held(&p.direct, None) {
                    Held::One(item, from) => {
                        if self.transfer(item, Some(from), to, false) {
                            self.advance(1);
                        }
                    }
                    Held::Many(names) => {
                        self.say(format!("Which do you mean: {}?", names.join(" or ")))
                    }
                    Held::None if p.direct.is_empty() => self.say("Give what?".into()),
                    Held::None => self.say("Nobody in the group has that.".into()),
                }
                true
            }
            ("take", Some("from")) => {
                let Found::One(Ref::Member(from)) = self.resolve(&p.indirect, false) else {
                    return false;
                };
                let from_name = self.st.group[from].name.clone();
                match self.find_held(&p.direct, Some(from)) {
                    Held::One(item, _) => match self.pick_carrier(&item, Some(from)) {
                        Some(to) => {
                            if self.transfer(item, Some(from), to, false) {
                                self.advance(1);
                            }
                        }
                        None => {
                            let n = self.item_name(&item);
                            self.say(format!("Nobody else has room for the {n}."));
                        }
                    },
                    Held::Many(names) => {
                        self.say(format!("Which do you mean: {}?", names.join(" or ")))
                    }
                    Held::None => self.say(format!("{from_name} doesn't have that.")),
                }
                true
            }
            _ => false,
        }
    }

    /// `<member>, take <item> [from <member>]`.
    /// Spec 7.3: an 8-hour rest. One combustible thing the group carries
    /// makes a campfire and burns away; everyone not dead regains 1 hp, 2 by
    /// a fire. Random encounters go on; a fight cuts the rest short.
    fn camp(&mut self, confirmed: bool) {
        if self.st.mode == Mode::Combat {
            self.say("Not in the middle of a fight!".into());
            return;
        }
        if !confirmed {
            self.camp_warning();
            self.st.pending_camp = true;
            return;
        }
        let fuel = self
            .carried_objects()
            .into_iter()
            .find(|id| self.sc.objects[id].tags.iter().any(|t| t == "combustible"));
        if let Some(f) = &fuel {
            let name = self.sc.objects[f].name.clone();
            self.st.object_loc.insert(f.clone(), Loc::Nowhere);
            self.say(format!(
                "You make camp and build a campfire with the {name}. The watch is set; the rest of you sleep."
            ));
        } else {
            self.say(
                "You make camp without a fire. The watch is set; the rest of you sleep, cold."
                    .into(),
            );
        }
        let start = self.st.now;
        self.advance(CAMP_MINUTES);
        if self.st.ended.is_some() {
            return;
        }
        if self.st.mode == Mode::Combat {
            let m = self.st.now - start;
            let spent = match m / 60 {
                0 => format!("{m} minutes"),
                1 => "an hour".into(),
                h => format!("{h} hours"),
            };
            self.say(format!("Your rest is cut short after {spent}."));
            return;
        }
        self.say("Eight hours later, you break camp.".into());
        let dice = if fuel.is_some() { "2" } else { "1" };
        self.run_effects(&[crate::scenario::Effect::Heal(crate::scenario::HealSpec {
            who: Some(crate::scenario::Who::Word("all".into())),
            dice: dice.into(),
        })]);
    }

    /// Spec 7.3: say how much time a camp costs, and what it would miss.
    fn camp_warning(&mut self) {
        let now = self.st.now;
        let until = now + CAMP_MINUTES;
        let wake = {
            let m = until % 1440;
            format!("{:02}:{:02}", m / 60, m % 60)
        };
        let mut lines = vec![format!(
            "Camping takes 8 hours. It is {}; you would break camp at {wake}.",
            self.st.clock()
        )];
        for t in self.live_triggers() {
            let (Some(w), Some(at)) = (&t.warning, t.at.as_deref()) else {
                continue;
            };
            let Some(at) = crate::scenario::validate::parse_clock(at) else {
                continue;
            };
            // The next time the clock reads `at`, from now.
            let next = now - now % 1440 + at + if at <= now % 1440 { 1440 } else { 0 };
            let holds = match &t.cond {
                Some(c) => self.eval(c, &mut EvalCtx::default()),
                None => true,
            };
            if t.on == EventKind::Time && next <= until && holds && self.armed(&t) {
                lines.push(w.clone());
            }
        }
        lines.push("Make camp? (yes/no)".into());
        self.say(lines.join(" "));
    }

    fn member_order(&mut self, actor: usize, rest: &str) {
        let p = match self.parser.parse(rest) {
            Ok(p) => p,
            Err(e) => {
                self.say(e);
                return;
            }
        };
        if self.st.mode == Mode::Combat {
            self.say("Not in the middle of a fight!".into());
            return;
        }
        if p.verb != "take" {
            self.say("Orders to one member work for `take` only: <member>, take <thing>.".into());
            return;
        }
        if p.prep.as_deref() == Some("from") {
            let Found::One(Ref::Member(from)) = self.resolve(&p.indirect, false) else {
                self.say("Take it from whom?".into());
                return;
            };
            match self.find_held(&p.direct, Some(from)) {
                Held::One(item, _) => {
                    if self.transfer(item, Some(from), actor, false) {
                        self.advance(1);
                    }
                }
                Held::Many(names) => {
                    self.say(format!("Which do you mean: {}?", names.join(" or ")))
                }
                Held::None => {
                    let n = self.st.group[from].name.clone();
                    self.say(format!("{n} doesn't have that."));
                }
            }
            return;
        }
        // Gear someone else carries, or a thing here.
        if let Held::One(item @ Item::Gear(_), from) = self.find_held(&p.direct, None) {
            if self.transfer(item, Some(from), actor, false) {
                self.advance(1);
            }
            return;
        }
        self.take(&p.direct, Some(actor));
    }

    fn order(&mut self, words: &[String]) {
        if words.is_empty() {
            self.status();
            return;
        }
        let (who, pos) = match words.last().map(|w| w.as_str()) {
            Some("first" | "front" | "lead" | "leader") => (&words[..words.len() - 1], 0usize),
            Some("last" | "rear" | "back") => (&words[..words.len() - 1], usize::MAX),
            _ => {
                self.say("Order whom where? (order <name> first|last)".into());
                return;
            }
        };
        match self.resolve(who, false) {
            Found::One(Ref::Member(i)) => {
                let m = self.st.group.remove(i);
                let name = m.name.clone();
                if pos == 0 {
                    self.st.group.insert(0, m);
                    self.say(format!("{name} takes the lead."));
                } else {
                    self.st.group.push(m);
                    self.say(format!("{name} moves to the rear."));
                }
            }
            _ => self.say("No one in the group by that name.".into()),
        }
    }
}

impl Found {
    fn is_none(&self) -> bool {
        matches!(self, Found::None)
    }
}
