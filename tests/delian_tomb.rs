//! The Delian Tomb test scenario, played through the public API.

use znh::engine::Mode;
use znh::{Game, Scenario};

fn scenario() -> Scenario {
    Scenario::load_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/scenarios/delian_tomb"
    ))
    .expect("Delian Tomb loads")
}

/// Run a command; any fight it starts is resolved with `fight`.
fn play(g: &mut Game, cmd: &str) -> String {
    let mut out = g.command(cmd).join("\n");
    let mut guard = 0;
    while g.in_combat() && guard < 5 {
        out.push('\n');
        out.push_str(&g.command("fight").join("\n"));
        guard += 1;
    }
    out
}

fn run(g: &mut Game, cmds: &[&str]) -> String {
    cmds.iter()
        .map(|c| play(g, c))
        .collect::<Vec<_>>()
        .join("\n")
}

const TO_THE_KNOLL: &[&str] = &[
    "fight",
    "go inn",
    "ask odda about pip",
    "ask odda about the tomb",
    "recruit brannoc",
    "recruit wenna",
    "recruit tam",
    "pc1, take torches",
    "e",
    "put out the burning barn",
    "w",
    "recruit hobb",
    "e",
    "n",
    "search tracks",
    "gather dead wood",
    "n",
];

#[test]
fn loads_and_validates() {
    let sc = scenario();
    assert_eq!(sc.id, "delian_tomb");
    assert_eq!(sc.scenes.len(), 9);
    assert_eq!(sc.endings.len(), 4);
    // `on:` stayed a string key (YAML 1.2) for every trigger.
    assert!(sc.triggers.iter().all(|t| !t.id.is_empty()));
}

#[test]
fn walkthrough_reaches_the_best_ending_for_many_seeds() {
    for seed in 1..=12 {
        let mut g = Game::new(scenario(), seed);
        let mut log = g.start().join("\n");
        log.push_str(&run(&mut g, TO_THE_KNOLL));
        log.push_str(&run(
            &mut g,
            &[
                "attack goblins",
                "d",
                "put kindling in brazier",
                "light brazier",
                "read the oath",
                "offer coin",
                "n",
                "w",
                "take key",
                "unlock cage",
                "search statue",
                "swear oath",
                "n",
                "take sword",
            ],
        ));
        // Walk home; a random fight on the way can interrupt a move.
        for (dir, to) in [
            ("s", "statue_chamber"),
            ("e", "blade_hall"),
            ("s", "antechamber"),
            ("u", "gallows_knoll"),
            ("s", "birch_wood"),
            ("s", "village_green"),
        ] {
            for _ in 0..5 {
                if g.st.scene == to || g.ended().is_some() {
                    break;
                }
                log.push_str(&play(&mut g, dir));
            }
        }
        assert_eq!(
            g.ended(),
            Some("pip_home_with_sword"),
            "seed {seed}:\n{log}"
        );
        assert!(g.st.flag("oath_sworn") && g.st.flag("pip_freed") && g.st.flag("barn_saved"));
        assert_eq!(
            g.st.counters["goblins_slain"], 4,
            "raiders, patrol, warband, boss"
        );
    }
}

#[test]
fn taking_the_sword_without_the_oath_wakes_the_dead() {
    let mut g = Game::new(scenario(), 3);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    run(
        &mut g,
        &["attack goblins", "d", "n", "w", "take key", "unlock cage"],
    );
    // Pick the lock until it opens (a check), then take the sword.
    for _ in 0..40 {
        if g.st.object_state["back_slab"]["open"] == serde_json::Value::Bool(true) {
            break;
        }
        play(&mut g, "search statue");
        play(&mut g, "pick lock");
    }
    play(&mut g, "n");
    assert_eq!(g.st.scene, "burial_chamber");
    let out = g.command("take sword").join("\n");
    assert!(out.contains("four things in rotted mail"), "{out}");
    assert!(g.in_combat());
    assert!(g.command("take sword").join("\n").contains("fighting"));
}

#[test]
fn interaction_verbs_resolve_without_a_matching_noun() {
    let mut g = Game::new(scenario(), 5);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    run(
        &mut g,
        &["attack goblins", "d", "fill brazier", "light the brazier"],
    );
    assert!(!g.st.flag("knows_oath"));
    // `examine` is not `read`: looking does not memorise the oath.
    let x = g.command("examine inscription").join("\n");
    assert!(x.contains("I, who stand here"), "{x}");
    assert!(!g.st.flag("knows_oath"));
    g.command("study the words");
    assert!(g.st.flag("knows_oath"));
    // `get coins` uses the brazier's authored `take`.
    let out = g.command("get coins").join("\n");
    assert!(out.contains("room feels colder"), "{out}");
    assert!(g.st.flag("robbed_offerings"));
    assert!(g.command("take coins").join("\n").contains("already have"));
}

#[test]
fn sneaking_past_brings_the_patrol_to_the_boss_fight() {
    for seed in 1..200 {
        let mut g = Game::new(scenario(), seed);
        g.start();
        run(&mut g, TO_THE_KNOLL);
        g.command("sneak past the goblins");
        if g.in_combat() {
            continue;
        }
        assert!(g.st.flag("slipped_past"));
        run(&mut g, &["d", "n"]);
        let out = g.command("w").join("\n");
        if g.st.scene != "statue_chamber" {
            continue; // the group fell to the blade trap first
        }
        assert!(out.contains("feet slap on stone"), "{out}");
        let combat = g.st.combat.clone().expect("boss fight");
        assert!(combat.encounters.contains(&"patrol".to_string()));
        assert!(combat.encounters.contains(&"boss".to_string()));
        assert_eq!(combat.surprise, "party");
        return;
    }
    panic!("no seed sneaked past the patrol");
}

#[test]
fn dawn_ends_the_game() {
    let mut g = Game::new(scenario(), 9);
    g.start();
    g.command("fight");
    assert_eq!(g.st.mode, Mode::Exploration);
    let mut log = String::new();
    while g.ended().is_none() {
        log.push_str(&g.command("wait 60").join("\n"));
    }
    assert!(log.contains("colour of dishwater"), "04:00 warning");
    assert_eq!(g.ended(), Some("too_late"));
    assert!(g.st.clock().starts_with("06:00"));
}

#[test]
fn followers_check_morale_on_the_first_dungeon_encounter() {
    let mut g = Game::new(scenario(), 11);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    play(&mut g, "attack goblins");
    let out = g.command("d").join("\n");
    let checks = out.matches("morale 2d6").count();
    assert_eq!(checks, 3, "Wenna, Tam and Hobb each roll once:\n{out}");
    g.command("fight");
    // Only once per dungeon visit.
    let out = g.command("n").join("\n") + &g.command("w").join("\n");
    assert!(
        !out.contains("vs 7, first encounter") && !out.contains("first encounter"),
        "{out}"
    );
}

#[test]
fn a_save_replays_to_the_same_state() {
    let mut g = Game::new(scenario(), 21);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    run(
        &mut g,
        &[
            "sneak past goblins",
            "fight",
            "d",
            "fight",
            "n",
            "search floor",
        ],
    );
    let copy = Game::replay(scenario(), g.seed(), g.journal());
    assert_eq!(copy.st.scene, g.st.scene);
    assert_eq!(copy.st.now, g.st.now);
    assert_eq!(copy.st.flags, g.st.flags);
    assert_eq!(copy.st.revealed, g.st.revealed);
    let a: Vec<(String, i32)> = g.st.group.iter().map(|m| (m.name.clone(), m.hp)).collect();
    let b: Vec<(String, i32)> = copy
        .st
        .group
        .iter()
        .map(|m| (m.name.clone(), m.hp))
        .collect();
    assert_eq!(a, b);
}

#[test]
fn the_party_is_four_level_zero_pcs() {
    let mut g = Game::new(scenario(), 1);
    g.start();
    assert_eq!(g.st.group.len(), 4);
    assert!(g.st.group.iter().all(|m| m.level == 0 && m.hp >= 1));
    let out = g.command("recruit brannoc").join("\n");
    assert!(out.contains("fighting"), "the raid is on: {out}");
}

#[test]
fn bringing_pip_home_without_the_sword() {
    let mut g = Game::new(scenario(), 2);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    run(
        &mut g,
        &["attack goblins", "d", "n", "w", "take key", "unlock cage"],
    );
    for (dir, to) in [
        ("e", "blade_hall"),
        ("s", "antechamber"),
        ("u", "gallows_knoll"),
        ("s", "birch_wood"),
        ("s", "village_green"),
    ] {
        for _ in 0..5 {
            if g.st.scene == to || g.ended().is_some() {
                break;
            }
            play(&mut g, dir);
        }
    }
    assert_eq!(g.ended(), Some("pip_home"));
}

#[test]
fn the_oath_carving_shows_only_once_the_brazier_burns() {
    let mut g = Game::new(scenario(), 7);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    assert!(g.command("inventory").join("\n").contains("kindling"));
    run(&mut g, &["attack goblins", "d"]);
    assert_eq!(g.st.scene, "antechamber");
    let look = g.command("look").join("\n");
    assert!(!look.contains("long inscription"), "{look}");
    // Hidden, and no search finds it.
    assert!(g.command("read the oath").join("\n").contains("don't see"));
    g.command("search");
    g.command("search brazier");
    assert!(
        g.command("examine inscription")
            .join("\n")
            .contains("don't see")
    );
    // An unknown noun is an offering, not fuel.
    let out = g.command("put coin in brazier").join("\n");
    assert!(out.contains("place your offering"), "{out}");
    assert!(g.st.flag("made_offering"));
    // No fuel yet.
    let out = g.command("light brazier").join("\n");
    assert!(out.contains("nothing in the bowl to burn"), "{out}");
    // Fuel it, but with no flame.
    g.command("douse torch");
    let out = g.command("put kindling in brazier").join("\n");
    assert!(out.contains("heap the dry branches"), "{out}");
    let out = g.command("light brazier").join("\n");
    assert!(out.contains("no flame"), "{out}");
    assert!(g.command("read oath").join("\n").contains("don't see"));
    // Light a torch, then the brazier: the hall is lit and the oath shows.
    g.command("light torch");
    let out = g.command("light brazier").join("\n");
    assert!(out.contains("leap out of the shadow"), "{out}");
    g.command("douse torch");
    let look = g.command("look").join("\n");
    assert!(look.contains("long inscription"), "{look}");
    assert!(
        look.contains("Firelight"),
        "lit by the brazier, not a torch: {look}"
    );
    g.command("read the oath");
    assert!(g.st.flag("knows_oath"));
    assert!(
        g.command("light brazier")
            .join("\n")
            .contains("already burning")
    );
}

#[test]
fn the_dead_wood_gives_one_bundle_at_a_time() {
    let mut g = Game::new(scenario(), 2);
    g.start();
    run(&mut g, &TO_THE_KNOLL[..TO_THE_KNOLL.len() - 2]);
    assert_eq!(g.st.scene, "birch_wood");
    let out = g.command("collect brambles").join("\n");
    assert!(out.contains("fat bundle"), "{out}");
    assert!(
        g.command("gather leaves")
            .join("\n")
            .contains("already carry")
    );
}

#[test]
fn the_barrow_slopes_open_after_the_first_tomb_room_and_give_kindling() {
    let mut g = Game::new(scenario(), 4);
    g.start();
    // Skip the wood's kindling this time.
    run(&mut g, &TO_THE_KNOLL[..TO_THE_KNOLL.len() - 2]);
    play(&mut g, "n");
    assert_eq!(g.st.scene, "gallows_knoll");
    play(&mut g, "attack goblins");
    // Not before the group has been inside.
    let look = g.command("look").join("\n");
    assert!(!look.contains("scrub and thorn"), "{look}");
    g.command("e");
    assert_eq!(g.st.scene, "gallows_knoll");
    play(&mut g, "d");
    assert_eq!(g.st.scene, "antechamber");
    assert!(
        g.command("light brazier")
            .join("\n")
            .contains("nothing in the bowl")
    );
    for (dir, to) in [("u", "gallows_knoll"), ("e", "barrow_slopes")] {
        for _ in 0..5 {
            if g.st.scene == to {
                break;
            }
            play(&mut g, dir);
        }
        assert_eq!(g.st.scene, to);
    }
    let out = g.command("gather brambles").join("\n");
    assert!(out.contains("fat bundle"), "{out}");
    for (dir, to) in [("w", "gallows_knoll"), ("d", "antechamber")] {
        for _ in 0..5 {
            if g.st.scene == to {
                break;
            }
            play(&mut g, dir);
        }
        assert_eq!(g.st.scene, to);
    }
    g.command("put kindling in brazier");
    assert!(
        g.command("light brazier")
            .join("\n")
            .contains("leap out of the shadow")
    );
}

#[test]
fn a_porter_carries_the_kindling() {
    // TO_THE_KNOLL recruits Hobb, the porter.
    let mut g = Game::new(scenario(), 2);
    g.start();
    run(&mut g, &TO_THE_KNOLL[..TO_THE_KNOLL.len() - 2]);
    let out = g.command("gather dead wood").join("\n");
    assert!(out.contains("Hobb takes it"), "{out}");
    // Without Hobb, the group carries it itself.
    let mut g = Game::new(scenario(), 2);
    g.start();
    let no_hobb: Vec<&str> = TO_THE_KNOLL[..TO_THE_KNOLL.len() - 2]
        .iter()
        .copied()
        .filter(|c| *c != "recruit hobb")
        .collect();
    run(&mut g, &no_hobb);
    assert_eq!(g.st.scene, "birch_wood");
    let out = g.command("gather dead wood").join("\n");
    assert!(out.contains("fat bundle") && !out.contains("Hobb"), "{out}");
}
