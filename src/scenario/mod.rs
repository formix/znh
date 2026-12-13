//! Loading a scenario directory: parse every YAML file, merge them, give ids
//! to anonymous triggers, build indexes and validate cross references.

pub mod model;
pub mod validate;

pub use model::*;

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};

/// Every problem found while loading, so an author can fix them in one pass.
#[derive(Debug)]
pub struct LoadError(pub Vec<String>);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} problem(s) in the scenario:", self.0.len())?;
        for e in &self.0 {
            writeln!(f, "  - {e}")?;
        }
        Ok(())
    }
}

impl std::error::Error for LoadError {}

/// Where an object starts the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Home {
    Scene(String),
    /// Not placed: spawned or given by an effect.
    Nowhere,
    /// Dropped by a creature when it dies.
    Loot(String),
}

/// An immutable, merged and validated scenario.
#[derive(Debug, Clone)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    pub start: Start,
    pub party: Party,
    pub characters: BTreeMap<String, CharacterDef>,
    pub flags: BTreeMap<String, bool>,
    pub counters: BTreeMap<String, CounterDef>,
    pub vocabulary: BTreeMap<String, Vec<String>>,
    pub scenes: Vec<Scene>,
    pub transitions: Vec<Transition>,
    /// Every object: placed in scenes, top-level, and creature loot.
    pub objects: BTreeMap<String, ObjectDef>,
    pub object_home: BTreeMap<String, Home>,
    pub creatures: BTreeMap<String, Creature>,
    pub encounters: BTreeMap<String, EncounterDef>,
    pub npcs: Vec<Npc>,
    pub random_tables: BTreeMap<String, RandomTable>,
    pub triggers: Vec<Trigger>,
    pub endings: Vec<Trigger>,
    scene_index: HashMap<String, usize>,
    transition_index: HashMap<String, usize>,
    /// word -> canonical word, from `vocabulary`.
    synonyms: HashMap<String, String>,
}

impl Scenario {
    /// Load every `*.yaml` / `*.yml` file under `dir` (recursively).
    pub fn load_dir(dir: impl AsRef<Path>) -> Result<Scenario, LoadError> {
        let dir = dir.as_ref();
        let mut files = Vec::new();
        collect_yaml(dir, &mut files)
            .map_err(|e| LoadError(vec![format!("{}: {e}", dir.display())]))?;
        if files.is_empty() {
            return Err(LoadError(vec![format!("{}: no YAML files", dir.display())]));
        }
        files.sort();
        // scenario.yaml first, so the header comes first in error messages.
        files.sort_by_key(|p| p.file_name().map(|n| n != "scenario.yaml").unwrap_or(true));
        let mut sources = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f)
                .map_err(|e| LoadError(vec![format!("{}: {e}", f.display())]))?;
            let name = f.strip_prefix(dir).unwrap_or(&f).display().to_string();
            sources.push((name, text));
        }
        Scenario::from_sources(&sources)
    }

    /// Load a scenario held in one YAML string.
    pub fn from_yaml(text: &str) -> Result<Scenario, LoadError> {
        Scenario::from_sources(&[("scenario.yaml".to_string(), text.to_string())])
    }

    pub fn from_sources(sources: &[(String, String)]) -> Result<Scenario, LoadError> {
        let mut errors = Vec::new();
        let mut parts = Vec::new();
        for (name, text) in sources {
            match parse_file(text) {
                Ok(f) => parts.push((name.clone(), f)),
                Err(e) => errors.push(format!("{name}: {e}")),
            }
        }
        if !errors.is_empty() {
            return Err(LoadError(errors));
        }
        let sc = merge(parts, &mut errors);
        let Some(sc) = sc else {
            return Err(LoadError(errors));
        };
        errors.extend(validate::validate(&sc));
        if errors.is_empty() {
            Ok(sc)
        } else {
            Err(LoadError(errors))
        }
    }

    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scene_index.get(id).map(|i| &self.scenes[*i])
    }

    pub fn transition(&self, id: &str) -> Option<&Transition> {
        self.transition_index.get(id).map(|i| &self.transitions[*i])
    }

    pub fn object(&self, id: &str) -> Option<&ObjectDef> {
        self.objects.get(id)
    }

    pub fn npc(&self, id: &str) -> Option<&Npc> {
        self.npcs.iter().find(|n| n.id == id)
    }

    /// Canonical form of a word through the scenario vocabulary.
    pub fn canonical<'a>(&'a self, word: &'a str) -> &'a str {
        self.synonyms.get(word).map(|s| s.as_str()).unwrap_or(word)
    }

    /// Every trigger with an id, in scope order: global, endings, scenes.
    pub fn trigger_by_id(&self, id: &str) -> Option<&Trigger> {
        self.triggers
            .iter()
            .chain(self.endings.iter())
            .chain(self.scenes.iter().flat_map(|s| s.triggers.iter()))
            .find(|t| t.id == id)
    }
}

fn collect_yaml(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_yaml(&path, out)?;
        } else if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("yaml" | "yml")
        ) {
            out.push(path);
        }
    }
    Ok(())
}

/// YAML 1.2 text -> typed file. serde_yaml keeps `on:` a string key; going
/// through a JSON value lets effects be written as one-key maps, and
/// serde_path_to_error says where a problem is.
fn parse_file(text: &str) -> Result<ScenarioFile, String> {
    let yaml: serde_yaml::Value = serde_yaml::from_str(text).map_err(|e| e.to_string())?;
    if yaml.is_null() {
        return Ok(ScenarioFile::default());
    }
    let json = serde_json::to_value(&yaml).map_err(|e| e.to_string())?;
    serde_path_to_error::deserialize(json).map_err(|e| {
        let path = e.path().to_string();
        format!("{path}: {}", e.into_inner())
    })
}

fn set_once<T>(
    slot: &mut Option<T>,
    value: Option<T>,
    key: &str,
    file: &str,
    errors: &mut Vec<String>,
) {
    if let Some(v) = value {
        if slot.is_some() {
            errors.push(format!("{file}: `{key}` is defined in more than one file"));
        } else {
            *slot = Some(v);
        }
    }
}

fn merge_map<T>(
    into: &mut BTreeMap<String, T>,
    from: BTreeMap<String, T>,
    what: &str,
    file: &str,
    errors: &mut Vec<String>,
) {
    for (k, v) in from {
        match into.entry(k) {
            std::collections::btree_map::Entry::Occupied(e) => {
                errors.push(format!("{file}: duplicate {what} `{}`", e.key()))
            }
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(v);
            }
        }
    }
}

fn merge(parts: Vec<(String, ScenarioFile)>, errors: &mut Vec<String>) -> Option<Scenario> {
    let mut id = None;
    let mut title = None;
    let mut start = None;
    let mut party = None;
    let mut characters = BTreeMap::new();
    let mut flags = BTreeMap::new();
    let mut counters = BTreeMap::new();
    let mut vocabulary = BTreeMap::new();
    let mut scenes = Vec::new();
    let mut transitions = Vec::new();
    let mut top_objects = Vec::new();
    let mut creatures = BTreeMap::new();
    let mut encounters = BTreeMap::new();
    let mut npcs = Vec::new();
    let mut random_tables = BTreeMap::new();
    let mut triggers = Vec::new();
    let mut endings = Vec::new();
    let mut version = None;

    for (file, f) in parts {
        set_once(&mut id, f.id, "id", &file, errors);
        set_once(&mut title, f.title, "title", &file, errors);
        set_once(&mut version, f.version, "version", &file, errors);
        set_once(&mut start, f.start, "start", &file, errors);
        set_once(&mut party, f.party, "party", &file, errors);
        merge_map(&mut characters, f.characters, "character", &file, errors);
        merge_map(&mut flags, f.flags, "flag", &file, errors);
        merge_map(&mut counters, f.counters, "counter", &file, errors);
        merge_map(
            &mut vocabulary,
            f.vocabulary,
            "vocabulary word",
            &file,
            errors,
        );
        merge_map(&mut creatures, f.creatures, "creature", &file, errors);
        merge_map(&mut encounters, f.encounters, "encounter", &file, errors);
        merge_map(
            &mut random_tables,
            f.random_tables,
            "random table",
            &file,
            errors,
        );
        scenes.extend(f.scenes);
        transitions.extend(f.transitions);
        top_objects.extend(f.objects);
        npcs.extend(f.npcs);
        triggers.extend(f.triggers);
        endings.extend(f.endings);
    }

    for (key, v) in [
        ("id", id.is_none()),
        ("title", title.is_none()),
        ("version", version.is_none()),
        ("start", start.is_none()),
    ] {
        if v {
            errors.push(format!("missing required top-level key `{key}`"));
        }
    }
    if scenes.is_empty() {
        errors.push("a scenario needs at least one scene".into());
    }
    if !errors.is_empty() {
        return None;
    }

    // Anonymous triggers get a stable id from their position.
    for (i, t) in triggers.iter_mut().enumerate() {
        if t.id.is_empty() {
            t.id = format!("trigger#{i}");
        }
    }
    for (i, t) in endings.iter_mut().enumerate() {
        if t.id.is_empty() {
            t.id = format!("ending#{i}");
        }
        t.ending = true;
    }
    for s in scenes.iter_mut() {
        for (i, t) in s.triggers.iter_mut().enumerate() {
            if t.id.is_empty() {
                t.id = format!("{}#{i}", s.id);
            }
        }
    }

    let mut objects = BTreeMap::new();
    let mut object_home = BTreeMap::new();
    let mut add_obj = |o: &ObjectDef, home: Home, errors: &mut Vec<String>| {
        if objects.contains_key(&o.id) {
            errors.push(format!("duplicate object `{}`", o.id));
        } else {
            objects.insert(o.id.clone(), o.clone());
            object_home.insert(o.id.clone(), home);
        }
    };
    for s in &scenes {
        for o in &s.objects {
            add_obj(o, Home::Scene(s.id.clone()), errors);
        }
    }
    for o in &top_objects {
        add_obj(o, Home::Nowhere, errors);
    }
    for (cid, c) in &creatures {
        for o in &c.loot {
            add_obj(o, Home::Loot(cid.clone()), errors);
        }
    }

    let mut scene_index = HashMap::new();
    for (i, s) in scenes.iter().enumerate() {
        if scene_index.insert(s.id.clone(), i).is_some() {
            errors.push(format!("duplicate scene `{}`", s.id));
        }
    }
    let mut transition_index = HashMap::new();
    for (i, t) in transitions.iter().enumerate() {
        if transition_index.insert(t.id.clone(), i).is_some() {
            errors.push(format!("duplicate transition `{}`", t.id));
        }
    }
    let mut synonyms = HashMap::new();
    for (word, syns) in &vocabulary {
        for s in syns {
            synonyms.insert(s.to_lowercase(), word.to_lowercase());
        }
    }

    Some(Scenario {
        id: id.unwrap(),
        title: title.unwrap(),
        start: start.unwrap(),
        party: party.unwrap_or_default(),
        characters,
        flags,
        counters,
        vocabulary,
        scenes,
        transitions,
        objects,
        object_home,
        creatures,
        encounters,
        npcs,
        random_tables,
        triggers,
        endings,
        scene_index,
        transition_index,
        synonyms,
    })
}
