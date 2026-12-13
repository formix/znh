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
    // A PC carries it, in case Hobb bolts with it.
    "take kindling from hobb",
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
    // Money is an offering, not fuel.
    let out = g.command("put 3 copper in brazier").join("\n");
    assert!(out.contains("place your coins"), "{out}");
    assert!(g.st.flag("made_offering"));
    // No fuel yet.
    let out = g.command("light brazier").join("\n");
    assert!(out.contains("nothing in the bowl to burn"), "{out}");
    // Fuel it, but with no flame.
    g.command("douse torch");
    let out = g.command("put kindling in brazier").join("\n");
    assert!(out.contains("heap it over the cold ash"), "{out}");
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
fn the_wood_gives_as_many_bundles_as_you_gather() {
    let mut g = Game::new(scenario(), 2);
    g.start();
    run(&mut g, &TO_THE_KNOLL[..TO_THE_KNOLL.len() - 3]);
    assert_eq!(g.st.scene, "birch_wood");
    for _ in 0..3 {
        let out = play(&mut g, "collect brambles");
        assert!(out.contains("fat bundle"), "{out}");
    }
    assert_eq!(bundles(&g), 3);
    // Four slots each: the porter takes what fits without overloading;
    // the rest go to others.
    let hobb = g.st.group.iter().find(|m| m.id == "hobb").unwrap();
    let held = (hobb.ability("Strength") / 4) as usize;
    let inv = g.command("inventory").join("\n");
    assert!(
        inv.contains(&format!("Hobb (follower) {}/", 4 * held.min(3))),
        "{inv}"
    );
    assert!(!inv.contains("overloaded"), "{inv}");
}

fn bundles(g: &Game) -> usize {
    g.st.object_loc
        .keys()
        .filter(|k| k.split('#').next() == Some("kindling") && g.st.carried(k))
        .count()
}

#[test]
fn the_barrow_slopes_are_always_open_and_give_kindling() {
    let mut g = Game::new(scenario(), 4);
    g.start();
    // Skip the wood's kindling this time.
    run(&mut g, &TO_THE_KNOLL[..TO_THE_KNOLL.len() - 3]);
    play(&mut g, "n");
    assert_eq!(g.st.scene, "gallows_knoll");
    play(&mut g, "attack goblins");
    // Open from the start, before anyone has been inside.
    let look = g.command("look").join("\n");
    assert!(look.contains("scrub and thorn"), "{look}");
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
    let out = play(&mut g, "gather brambles");
    assert!(out.contains("fat bundle"), "{out}");
    // Two bundles' worth up here, then nothing.
    let out = play(&mut g, "gather scrub");
    assert!(out.contains("fat bundle"), "{out}");
    let out = play(&mut g, "gather scrub");
    assert!(out.contains("stripped the slope"), "{out}");
    assert_eq!(bundles(&g), 2);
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
    run(&mut g, &TO_THE_KNOLL[..TO_THE_KNOLL.len() - 3]);
    let out = g.command("gather dead wood").join("\n");
    assert!(
        out.contains("Hobb now carries: bundle of kindling"),
        "{out}"
    );
    // Without Hobb, someone else carries it.
    let mut g = Game::new(scenario(), 2);
    g.start();
    let no_hobb: Vec<&str> = TO_THE_KNOLL[..TO_THE_KNOLL.len() - 3]
        .iter()
        .copied()
        .filter(|c| *c != "recruit hobb")
        .collect();
    run(&mut g, &no_hobb);
    assert_eq!(g.st.scene, "birch_wood");
    let out = g.command("gather dead wood").join("\n");
    assert!(
        out.contains("now carries: bundle of kindling") && !out.contains("Hobb"),
        "{out}"
    );
}

#[test]
fn camping_warns_first_then_takes_eight_hours() {
    let mut g = Game::new(scenario(), 3);
    g.start();
    run(&mut g, &["fight", "go inn"]);
    assert_eq!(g.st.scene, "the_hearth");
    g.command("wait 120");
    let before = g.st.now;
    let out = g.command("camp").join("\n");
    assert!(
        out.contains("8 hours") && out.contains("06:00") && out.contains("(yes/no)"),
        "{out}"
    );
    assert!(g.command("no").join("\n").contains("not to camp"));
    assert_eq!(g.st.now, before);
    g.command("camp");
    let out = g.command("yes").join("\n");
    assert!(out.contains("without a fire"), "{out}");
    // 20:xx + 8 h runs past 06:00: Pip is lost.
    assert_eq!(g.ended(), Some("too_late"), "{out}");
}

#[test]
fn a_campfire_burns_one_bundle() {
    let mut g = Game::new(scenario(), 2);
    g.start();
    run(&mut g, &TO_THE_KNOLL[..TO_THE_KNOLL.len() - 3]);
    run(&mut g, &["gather wood", "gather wood"]);
    assert_eq!(bundles(&g), 2);
    g.command("camp");
    let out = g.command("yes").join("\n");
    assert!(
        out.contains("campfire with the bundle of kindling"),
        "{out}"
    );
    assert_eq!(bundles(&g), 1);
}

/// Regression: `put bundle in brazier` with a bundle of torches also carried
/// read as an offering, and `light brazier` then found nothing to burn.
#[test]
fn the_kindling_bundle_loads_and_lights_the_brazier() {
    let mut checked = 0;
    for seed in 1..=12 {
        let mut g = Game::new(scenario(), seed);
        g.start();
        let path: Vec<&str> = TO_THE_KNOLL
            .iter()
            .copied()
            .filter(|c| *c != "take kindling from hobb")
            .collect();
        run(&mut g, &path);
        run(&mut g, &["attack goblins", "d"]);
        assert_eq!(g.st.scene, "antechamber", "seed {seed}");
        if bundles(&g) == 0 {
            continue; // Hobb bolted with it at the warband (morale).
        }
        checked += 1;
        let out = g.command("put bundle in brazier").join("\n");
        assert!(
            out.contains("loaded and ready to light"),
            "seed {seed}: {out}"
        );
        assert_eq!(bundles(&g), 0);
        let x = g.command("examine brazier").join("\n");
        // Base description, then what the container holds.
        assert!(
            x.contains("meant to burn.\nIn it: the bundle of kindling."),
            "seed {seed}: {x}"
        );
        let x = g.command("look in brazier").join("\n");
        assert_eq!(x, "In it: the bundle of kindling.", "seed {seed}");
        let out = g.command("light brazier").join("\n");
        assert!(out.contains("leap out of the shadow"), "seed {seed}: {out}");
        let x = g.command("examine brazier").join("\n");
        assert!(
            x.contains("blazes") && !x.contains("In it"),
            "fuel burnt, seed {seed}: {x}"
        );
        // The wall carving points at the inscription; the inscription
        // spells it out.
        let x = g.command("look at the carving").join("\n");
        assert!(
            x.contains("you could read it") && !x.contains("I, who stand here"),
            "seed {seed}: {x}"
        );
        let x = g.command("look at the inscription").join("\n");
        assert!(x.contains("I, who stand here"), "seed {seed}: {x}");
    }
    assert!(checked >= 3, "only {checked} seeds kept the bundle");
}

#[test]
fn brambles_name_the_kindling_bundle() {
    let mut g = Game::new(scenario(), 7);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    run(&mut g, &["attack goblins", "d"]);
    let out = g.command("put brambles in brazier").join("\n");
    assert!(out.contains("loaded and ready to light"), "{out}");
    assert!(!g.st.flag("made_offering"));
}

#[test]
fn containers_take_things_and_list_them() {
    let mut g = Game::new(scenario(), 7);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    run(&mut g, &["attack goblins", "d"]);
    assert_eq!(
        g.command("look in brazier").join("\n"),
        "The brass brazier is empty."
    );
    g.command("put brambles in brazier");
    assert_eq!(bundles(&g), 0);
    // Taking it back out unloads the brazier.
    let out = g.command("take kindling").join("\n");
    assert!(out.contains("bundle of kindling"), "{out}");
    assert_eq!(bundles(&g), 1);
    assert!(
        g.command("light brazier")
            .join("\n")
            .contains("nothing in the bowl")
    );
    // Before the fire, the inscription above the carving is in shadow.
    let x = g.command("examine knights").join("\n");
    assert!(x.contains("demons") && x.contains("lost in shadow"), "{x}");
    // There is no painting.
    assert!(
        g.command("look at painting")
            .join("\n")
            .contains("don't see")
    );
}

fn pc_luck(g: &Game) -> Vec<i32> {
    g.st.group
        .iter()
        .filter(|m| m.id.starts_with("pc"))
        .map(|m| m.ability("Luck"))
        .collect()
}

fn purses(g: &Game) -> Vec<i64> {
    g.st.group.iter().map(|m| m.money).collect()
}

#[test]
fn an_offering_of_two_silver_gives_every_pc_one_luck_once() {
    let mut g = Game::new(scenario(), 7);
    g.start();
    run(&mut g, TO_THE_KNOLL);
    run(&mut g, &["attack goblins", "d"]);
    assert_eq!(g.st.scene, "antechamber");
    // Everyone has a purse; hirelings' money is their own.
    for m in &mut g.st.group {
        m.money = match m.role {
            znh::scenario::Role::Hireling => 500,
            _ => 15,
        };
    }
    let luck = pc_luck(&g);
    // No amount named: the game asks for one.
    assert!(g.command("offer").join("\n").contains("How much"));
    // Under 2 sp: flavour only. Paid from the first member onward.
    let out = g.command("offer 1 silver").join("\n");
    assert!(
        out.contains("place your coins") && !out.contains("hand on the shoulder"),
        "{out}"
    );
    assert_eq!(pc_luck(&g), luck);
    assert_eq!(purses(&g)[0], 5, "the first in marching order pays first");
    // More than the group can spend, not counting the hireling's 500 cp.
    let out = g.command("offer 5 gold").join("\n");
    assert!(out.contains("don't have that much"), "{out}");
    // 2 silver: every PC gains 1 Luck, paid across several purses.
    let out = g.command("offer two silver coins").join("\n");
    assert!(
        out.contains("hand on the shoulder") && out.contains("gains 1 Luck"),
        "{out}"
    );
    let after: Vec<i32> = luck.iter().map(|l| (l + 1).min(18)).collect();
    assert_eq!(pc_luck(&g), after);
    let hireling =
        g.st.group
            .iter()
            .find(|m| m.role == znh::scenario::Role::Hireling)
            .unwrap();
    assert_eq!(hireling.money, 500, "never paid from a hireling");
    // Only once.
    let out = g.command("put 2 sp in brazier").join("\n");
    assert!(!out.contains("gains 1 Luck"), "{out}");
    assert_eq!(pc_luck(&g), after);
    let inv = g.command("inventory").join("\n");
    assert!(inv.contains("5 gp"), "{inv}");
}
