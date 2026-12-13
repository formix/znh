//! Engine rules on small inline scenarios.

use znh::{Game, Scenario};

/// The example from spec section 9.
const BELL_CRYPT: &str = r#"
id: bell_crypt
title: The Drowned Bell
version: 0
start: {scene: chapel, light: lit}
party: {pcs: {count: 4, level: 0}, hirelings: {max: 2}}

creatures:
  bone_rat: {name: bone rat, hd: 1d3, ac: 9, attack: 0, damage: 1d3, morale: 5, kinds: [vermin]}
encounters:
  rats: {name: bone rats, attitude: hostile, members: [{creature: bone_rat, count: 4}]}

scenes:
  - id: chapel
    name: Ruined Chapel
    lit: true
    safe: true
    description: Rain falls through the broken roof onto cracked pews.
    objects:
      - id: trapdoor
        name: trapdoor
        nouns: [trapdoor, hatch]
        adjectives: [iron]
        state: {open: false}
        description: An iron trapdoor behind the altar.
        interactions:
          - verbs: [open, lift, "pull up"]
            if: {check: {ability: Strength, dc: 10, who: best}}
            text: You heave it open. Cold air rises.
            do: [{set_state: {trapdoor.open: true}}, {loud: true}]
            else: {text: It doesn't budge. Something below scratches at the iron.}
  - id: crypt
    name: Flooded Crypt
    area: crypt
    lit: false
    description: Black water to the knee. Something gnaws in the dark.
    encounters: [{encounter: rats}]
    triggers:
      - on: enter
        once: true
        do: [{start_combat: {encounters: [rats], surprise: none}}]

transitions:
  - id: chapel_crypt
    from: chapel
    to: crypt
    barrier: trapdoor
    ends:
      chapel: {direction: down, words: [trapdoor, hatch]}
      crypt:  {direction: up,   words: [ladder]}

endings:
  - id: rats_cleared
    on: combat_end
    encounter: rats
    outcome: [victory, encounter_fled]
    ending: true
    do: [{message: The crypt is quiet. The bell is yours.}, {end: rats_cleared}]
"#;

#[test]
fn the_spec_example_plays() {
    let mut g = Game::new(Scenario::from_yaml(BELL_CRYPT).unwrap(), 4);
    g.start();
    assert!(g.command("d").join("\n").contains("trapdoor is closed"));
    // Strength checks until the hatch opens; failures run the `else` text.
    let mut tries = 0;
    while g.st.object_state["trapdoor"]["open"] != serde_json::Value::Bool(true) {
        let out = g.command("pull up the hatch").join("\n");
        assert!(
            out.contains("You heave it open") || out.contains("doesn't budge"),
            "{out}"
        );
        tries += 1;
        assert!(tries < 50);
    }
    g.command("go down");
    assert!(g.in_combat());
    let out = g.command("fight").join("\n");
    assert!(out.contains("The bell is yours"), "{out}");
    assert_eq!(g.ended(), Some("rats_cleared"));
}

#[test]
fn on_key_is_not_a_boolean() {
    // YAML 1.1 would read `on:` as `true`; spec requires YAML 1.2.
    let sc = Scenario::from_yaml(BELL_CRYPT).unwrap();
    assert_eq!(sc.endings[0].on, znh::scenario::EventKind::CombatEnd);
}

#[test]
fn load_errors_name_every_problem() {
    let bad = BELL_CRYPT
        .replace("to: crypt\n", "to: cellar\n")
        .replace("dc: 10, who: best", "dc: 10, who: bestest")
        .replace("hd: 1d3", "hd: 1dx");
    let err = Scenario::from_yaml(&bad).unwrap_err().to_string();
    assert!(err.contains("unknown scene `cellar`"), "{err}");
    assert!(err.contains("unknown `who` value `bestest`"), "{err}");
    assert!(err.contains("bad die size"), "{err}");

    let typo = BELL_CRYPT.replace(
        "{set_state: {trapdoor.open: true}}",
        "{set_sate: {trapdoor.open: true}}",
    );
    let err = Scenario::from_yaml(&typo).unwrap_err().to_string();
    assert!(err.contains("unknown variant `set_sate`"), "{err}");
    assert!(
        err.contains("scenes[0].objects[0].interactions[0].do[0]"),
        "{err}"
    );

    let key = BELL_CRYPT.replace("    safe: true\n", "    safe: true\n    saef: false\n");
    let err = Scenario::from_yaml(&key).unwrap_err().to_string();
    assert!(err.contains("unknown field `saef`"), "{err}");
}

const TRAP: &str = r#"
id: trap_test
title: Trap test
version: 0
start: {scene: hall, light: lit}
scenes:
  - id: hall
    name: Hall
    area: dungeon
    lit: true
    random: none
    description: A hall.
    objects:
      - {id: floor, name: floor, nouns: [floor]}
      - id: plate
        name: loose flagstone
        nouns: [plate, flagstone]
        hidden: {find: floor, dc: 1}
        interactions:
          - {verbs: [jam], text: Jammed., do: [{disable: blade}]}
    triggers:
      - id: blade
        on: leave
        via: hall_room
        triggered_by: {not_traits: [light]}
        rearm: manual
        do:
          - message: A blade sweeps!
          - damage: {who: {first: 2, not_traits: [small]}, dice: "5", followers: 0}
  - {id: room, name: Room, area: dungeon, lit: true, random: none, description: A room.}
  - {id: yard, name: Yard, lit: true, safe: true, random: none, description: Outside.}
transitions:
  - id: hall_room
    from: hall
    to: room
    minutes: 1
    ends: {hall: {direction: west}, room: {direction: east}}
  - id: hall_yard
    from: hall
    to: yard
    minutes: 1
    ends: {hall: {direction: up}, yard: {direction: down}}
"#;

fn trap_game() -> Game {
    let mut g = Game::new(Scenario::from_yaml(TRAP).unwrap(), 1);
    g.start();
    let setups = [
        ("Halfling", vec!["small", "light"]),
        ("Dwarf", vec!["small"]),
        ("Human", vec![]),
        ("Elf", vec![]),
    ];
    for (m, (race, traits)) in g.st.group.iter_mut().zip(setups) {
        m.race = race.into();
        m.traits = traits.into_iter().map(String::from).collect();
        m.hp = 20;
        m.max_hp = 20;
    }
    g
}

fn hp(g: &Game) -> Vec<i32> {
    g.st.group.iter().map(|m| m.hp).collect()
}

#[test]
fn the_blade_passes_over_small_members() {
    let mut g = trap_game();
    let out = g.command("w").join("\n");
    assert!(out.contains("A blade sweeps"), "{out}");
    // First two are a halfling and a dwarf: the blade passes over both.
    assert_eq!(hp(&g), vec![20, 20, 20, 20]);
}

#[test]
fn marching_order_decides_who_is_hit_and_manual_traps_rearm_on_leaving_the_area() {
    let mut g = trap_game();
    let human = g.st.group[2].name.clone();
    g.command(&format!("order {human} first"));
    g.command("w");
    assert_eq!(
        hp(&g),
        vec![15, 20, 20, 20],
        "only the human in front is hit"
    );
    // Unarmed now: going back and through again does not fire it.
    g.command("e");
    let again = g.command("w").join("\n");
    assert!(!again.contains("A blade sweeps"), "{again}");
    // Leaving the area re-arms a manual trap.
    g.command("e");
    g.command("u");
    g.command("d");
    assert!(g.command("w").join("\n").contains("A blade sweeps"));
}

#[test]
fn light_members_do_not_set_it_off_and_jamming_disables_it() {
    let mut g = trap_game();
    for m in g.st.group.iter_mut() {
        m.traits = vec!["small".into(), "light".into()];
    }
    assert!(
        !g.command("w").join("\n").contains("A blade sweeps"),
        "nobody heavy enough"
    );

    let mut g = trap_game();
    assert!(
        g.command("jam plate").join("\n").contains("don't"),
        "hidden until found"
    );
    assert!(
        g.command("search floor")
            .join("\n")
            .contains("loose flagstone")
    );
    assert!(g.command("jam plate").join("\n").contains("Jammed"));
    assert!(!g.command("w").join("\n").contains("A blade sweeps"));
}

#[test]
fn hidden_true_is_reveal_only_and_hidden_false_is_an_error() {
    let ok = BELL_CRYPT.replace(
        "        description: An iron trapdoor behind the altar.\n",
        "        description: An iron trapdoor behind the altar.\n        hidden: true\n",
    );
    let mut g = Game::new(Scenario::from_yaml(&ok).unwrap(), 4);
    g.start();
    g.command("search");
    g.command("search altar");
    let out = g.command("open trapdoor").join("\n");
    assert!(out.contains("don't see"), "{out}");
    let bad = BELL_CRYPT.replace(
        "        description: An iron trapdoor behind the altar.\n",
        "        description: An iron trapdoor behind the altar.\n        hidden: false\n",
    );
    let err = Scenario::from_yaml(&bad).unwrap_err().to_string();
    assert!(err.contains("hidden"), "{err}");
}

/// The crypt as seen with no torch, after its `enter` trigger runs `effect`.
fn crypt_look(effect: &str) -> String {
    let yaml = BELL_CRYPT
        .replace(
            "    description: Black water to the knee. Something gnaws in the dark.\n",
            "    description: {light: Black water to the knee., infravision: Cold shapes., touch: Cold water.}\n    states: {bright: {lit: true}}\n",
        )
        .replace(
            "        do: [{start_combat: {encounters: [rats], surprise: none}}]",
            &format!("        do: [{effect}]"),
        );
    let mut g = Game::new(Scenario::from_yaml(&yaml).unwrap(), 4);
    g.start();
    g.command("douse torch");
    for _ in 0..20 {
        if g.st.object_state["trapdoor"]["open"] == serde_json::Value::Bool(true) {
            break;
        }
        g.command("open trapdoor");
    }
    g.command("d");
    assert_eq!(g.st.scene, "crypt");
    g.command("look").join("\n")
}

#[test]
fn a_scene_state_can_light_the_scene() {
    let dark = crypt_look("{message: You step down.}");
    assert!(!dark.contains("Black water"), "{dark}");
    let lit = crypt_look("{set_scene_state: {crypt: bright}}");
    assert!(lit.contains("Black water"), "{lit}");
}

#[test]
fn any_container_takes_things_and_lists_them() {
    let yaml = BELL_CRYPT.replace(
        "    objects:\n      - id: trapdoor\n",
        "    objects:\n      - {id: chest, name: oak chest, nouns: [chest], rules: {container: true}, description: An oak chest.}\n      - {id: candle, name: tallow candle, nouns: [candle], portable: true, description: A candle.}\n      - id: trapdoor\n",
    );
    let mut g = Game::new(Scenario::from_yaml(&yaml).unwrap(), 4);
    g.start();
    g.command("take candle");
    assert_eq!(
        g.command("look in chest").join("\n"),
        "The oak chest is empty."
    );
    let out = g.command("put candle in chest").join("\n");
    assert!(
        out.contains("You put the tallow candle in the oak chest."),
        "{out}"
    );
    assert_eq!(
        g.command("examine chest").join("\n"),
        "An oak chest.\nIn it: the tallow candle."
    );
    assert!(!g.command("look").join("\n").contains("tallow candle"));
    g.command("take candle");
    assert!(g.st.carried("candle"));
    assert!(
        g.command("put candle in trapdoor")
            .join("\n")
            .contains("can't put things")
    );
}
