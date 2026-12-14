//! Legacy campaign: a fallen group leaves the world as it is and a new
//! group comes back to it (`new group`).

use std::io::Write;
use std::process::{Command, Stdio};
use znh::engine::state::Loc;
use znh::{Game, Scenario};

pub const DOOM: &str = r#"
id: doom
title: Doom
version: 0
start: {scene: gate, light: lit}
scenes:
  - id: gate
    name: Gate
    lit: true
    safe: true
    random: none
    description: The village gate.
  - id: hall
    name: Hall
    lit: true
    random: none
    description: A hall with a lever.
    objects:
      - {id: coin, name: gold coin, nouns: [coin], portable: true}
      - id: lever
        name: lever
        nouns: [lever]
        interactions:
          - verbs: [pull]
            text: The ceiling comes down.
            do: [{damage: {who: all, dice: "100"}}]
transitions:
  - id: gate_hall
    from: gate
    to: hall
    minutes: 1
    ends: {gate: {direction: north}, hall: {direction: south}}
"#;

fn doom() -> Game {
    let mut g = Game::new(Scenario::from_yaml(DOOM).unwrap(), 4);
    g.start();
    g
}

fn cmd(g: &mut Game, c: &str) -> String {
    g.command(c).join("\n")
}

#[test]
fn a_new_group_comes_back_to_the_same_world() {
    let mut g = doom();
    cmd(&mut g, "n");
    cmd(&mut g, "take coin");
    let holder = g.st.group[g.st.holder("coin").unwrap()].id.clone();
    assert!(holder.starts_with("pc"));
    let out = cmd(&mut g, "pull lever");
    assert!(g.group_fallen(), "{out}");
    let first: Vec<String> = g.st.group.iter().map(|m| m.name.clone()).collect();

    let out = cmd(&mut g, "look");
    assert!(
        out.contains("The game is over.") && out.contains("new group"),
        "{out}"
    );
    let out = cmd(&mut g, "new group");
    assert!(out.contains("A new group gathers (group 2)"), "{out}");
    assert!(!g.group_fallen() && g.ended().is_none());
    assert_eq!(g.st.scene, "gate");
    assert_eq!(g.st.group.len(), 4);
    assert!(g.st.group.iter().all(|m| m.is_up() && m.level == 0));
    for m in &g.st.group {
        assert!(
            !first.contains(&m.name),
            "{} was in the fallen group",
            m.name
        );
    }
    assert_eq!(g.st.fallen, first);
    // The world is as the first group left it: the coin lies in the hall.
    assert_eq!(
        g.st.object_loc.get("coin"),
        Some(&Loc::Scene("hall".into()))
    );
    assert!(g.st.visited.contains("hall"));
    cmd(&mut g, "n");
    assert!(cmd(&mut g, "take coin").to_lowercase().contains("coin"));
    assert!(g.st.carried("coin"));
}

#[test]
fn a_new_group_replays_from_the_journal() {
    let mut g = doom();
    for c in ["n", "pull lever", "new group", "status"] {
        cmd(&mut g, c);
    }
    let again = Game::replay(Scenario::from_yaml(DOOM).unwrap(), 4, g.journal());
    let names = |g: &Game| {
        g.st.group
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&again), names(&g));
    assert_eq!(again.st.groups, 2);
}

#[test]
fn new_group_does_nothing_while_the_group_stands() {
    let mut g = doom();
    let before: Vec<String> = g.st.group.iter().map(|m| m.name.clone()).collect();
    cmd(&mut g, "new group");
    let after: Vec<String> = g.st.group.iter().map(|m| m.name.clone()).collect();
    assert_eq!(before, after);
}

fn znh(dir: &std::path::Path, scen: &std::path::Path, input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_znh"))
        .arg("play")
        .arg(scen)
        .current_dir(dir)
        .env("ZNH_SETTINGS", dir.join("settings.yaml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_cli_asks_after_a_wipe_and_the_next_launch_asks_again() {
    let dir = std::env::temp_dir().join(format!("znh-legacy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let scen = dir.join("doom");
    std::fs::create_dir_all(&scen).unwrap();
    std::fs::write(scen.join("scenario.yaml"), DOOM).unwrap();
    // No: save and quit.
    let out = znh(&dir, &scen, "n\npull lever\nn\n");
    assert!(out.contains("Roll a new group now?"), "{out}");
    assert!(out.contains("Saved to"), "{out}");
    // Next launch: the saved world, the same question; yes brings a group.
    let out = znh(&dir, &scen, "y\nlook\nexit\ny\n");
    assert!(out.contains("Continuing the campaign"), "{out}");
    assert!(out.contains("Roll a new group now?"), "{out}");
    assert!(out.contains("A new group gathers (group 2)"), "{out}");
    assert!(out.contains("== Gate =="), "{out}");
}
