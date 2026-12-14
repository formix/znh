//! The DCC 0-level character sheet: birth augur, derived values, starting
//! equipment, and the lucky roll applied where the engine rolls.

use znh::dice::Rng;
use znh::party::{Augur, MIN_TOTAL_MODIFIER, Member, generate_pc, total_modifier};
use znh::tables::{ability_modifier, race_speed};
use znh::{Game, Scenario};

fn scenario() -> Scenario {
    Scenario::load_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/scenarios/delian_tomb"
    ))
    .expect("Delian Tomb loads")
}

fn pcs(n: u64) -> Vec<Member> {
    (0..n)
        .map(|s| {
            let mut rng = Rng::new(s);
            let mut sheet = Rng::new(s ^ 0xABCD);
            generate_pc(&mut rng, &mut sheet, 0, &[], MIN_TOTAL_MODIFIER)
        })
        .collect()
}

fn with_augur(m: &mut Member, applies_to: &str, modifier: i32) {
    m.augur = Some(Augur {
        roll: 0,
        name: "test".into(),
        applies_to: applies_to.into(),
        modifier,
    });
}

#[test]
fn every_pc_gets_a_complete_level_zero_sheet() {
    let mut augurs = std::collections::BTreeSet::new();
    for m in pcs(400) {
        let a = m.augur.as_ref().expect("birth augur");
        assert!((1..=30).contains(&a.roll));
        augurs.insert(a.roll);
        // The lucky roll is the Luck modifier at creation.
        assert_eq!(a.modifier, ability_modifier(m.ability("Luck")));
        assert_eq!(m.level, 0);
        assert_eq!(m.xp, 0);
        assert!(m.hp >= 1 && m.hp == m.max_hp);
        assert!(m.languages.contains(&"Common".to_string()));
        let w = m.trained_weapon.clone().expect("trained weapon");
        assert_eq!(m.gear[0], w);
        // Weapon, trade good (unless it was coins) and one d24 item.
        assert!(m.gear.len() == 2 || m.gear.len() == 3, "{:?}", m.gear);
        assert!(m.money >= 5);
        let base_hp_max = 4 + ability_modifier(m.ability("Stamina")) + m.lucky("hp");
        assert!(m.max_hp <= base_hp_max.max(1));
        let sheet = m.sheet(None).join("\n");
        for part in [
            "─ Abilities ",
            "─ Birth augur ",
            "Lucky roll",
            "─ Combat ",
            "HP ",
            "AC ",
            "Init ",
            "Speed ",
            "─ Saves ",
            "Reflex ",
            "Fortitude ",
            "Will ",
            "Melee ",
            "Missile ",
            "Trained weapon:",
            "─ Gear and money ",
            "Gear:",
            "Money:",
            "Languages:",
            "XP 0",
        ] {
            assert!(sheet.contains(part), "{part} missing:\n{sheet}");
        }
        // Every row of the box is the same width.
        let widths: std::collections::BTreeSet<usize> =
            m.sheet(None).iter().map(|l| l.chars().count()).collect();
        assert_eq!(widths.len(), 1, "ragged box:\n{sheet}");
    }
    assert_eq!(augurs.len(), 30, "every birth augur comes up");
}

#[test]
fn coin_trade_goods_go_to_the_purse() {
    let m = pcs(3000)
        .into_iter()
        .find(|m| m.occupation == "Tax collector")
        .expect("a tax collector");
    assert!(m.money >= 105, "100 cp + 5d12: {}", m.money);
    assert!(!m.gear.iter().any(|g| g.contains("cp")), "{:?}", m.gear);
}

#[test]
fn derived_values_follow_dcc_and_the_augur() {
    let mut m = pcs(1).remove(0);
    for a in [
        "Strength",
        "Agility",
        "Stamina",
        "Personality",
        "Intelligence",
    ] {
        m.abilities.insert(a.into(), 10);
    }
    m.abilities.insert("Agility".into(), 16); // +2
    m.race = "Human".into();
    with_augur(&mut m, "skill_checks", 2);
    assert_eq!(m.skill_bonus(), 2);
    assert_eq!(m.save("Reflex", false, false), 2, "not a save augur");
    assert_eq!(m.ac(), 12);
    assert_eq!(m.initiative(), 2);
    assert_eq!(m.save("Reflex", false, false), 2);
    assert_eq!(m.save("Fortitude", false, false), 0);
    assert_eq!(m.speed(), race_speed("Human"));

    with_augur(&mut m, "ac", 2);
    assert_eq!(m.ac(), 14);
    with_augur(&mut m, "initiative", -1);
    assert_eq!(m.initiative(), 1);
    with_augur(&mut m, "speed", 1);
    assert_eq!(m.speed(), 35);
    with_augur(&mut m, "saves", 1);
    assert_eq!(m.save("Will", false, false), 1);
    with_augur(&mut m, "fortitude", 3);
    assert_eq!(m.save("Fortitude", false, false), 3);
    assert_eq!(m.save("Reflex", false, false), 2);
    with_augur(&mut m, "trap_saves", 1);
    assert_eq!(m.save("Reflex", false, false), 2);
    assert_eq!(m.save("Reflex", true, false), 3);
    with_augur(&mut m, "melee_attack", 1);
    assert_eq!(m.melee_attack(None), 1);
    assert_eq!(m.missile_attack(None), 2);
    let w = m.trained_weapon.clone().unwrap();
    with_augur(&mut m, "starting_weapon", 2);
    assert_eq!(m.melee_attack(Some(&w)), 2);
    assert_eq!(m.melee_attack(Some("Longbow-not-trained")), 0);
    with_augur(&mut m, "fumbles", -1);
    assert_eq!(m.lucky("fumbles"), -2, "Broken Star counts double");
}

#[test]
fn status_with_a_name_shows_the_sheet() {
    let mut g = Game::new(scenario(), 3);
    g.start();
    // Bare `status` stays the marching order.
    let out = g.command("status").join("\n");
    assert!(
        out.contains("Marching order") && !out.contains('┌'),
        "{out}"
    );
    let out = g.command("sheet").join("\n");
    assert_eq!(out.matches("─ Birth augur ").count(), 4, "{out}");
    let name = g.st.group[1].name.clone();
    for verb in ["status", "sheet", "examine"] {
        let out = g
            .command(&format!("{verb} {}", name.to_lowercase()))
            .join("\n");
        assert_eq!(out.matches("─ Birth augur ").count(), 1, "{verb}: {out}");
        assert!(out.contains(&format!("│ {name} ")), "{verb}: {out}");
    }
    let out = g.command("status pc1").join("\n");
    assert!(out.contains(&g.st.group[0].name), "{out}");
}

#[test]
fn a_hireling_has_a_sheet_too() {
    let mut g = Game::new(scenario(), 3);
    g.start();
    for c in ["fight", "go inn", "recruit brannoc"] {
        g.command(c);
        while g.in_combat() {
            g.command("fight");
        }
    }
    let out = g.command("status brannoc").join("\n");
    assert!(
        out.contains("(hireling)") && out.contains("Lucky roll"),
        "{out}"
    );
    assert!(!out.contains('_'), "gear ids are shown as words: {out}");
}

#[test]
fn bountiful_harvest_adds_hit_points() {
    // Same game dice (abilities, hp); only the sheet dice (augur) change.
    let main = (0..)
        .find(|s| {
            let m = generate_pc(&mut Rng::new(*s), &mut Rng::new(0), 0, &[], -18);
            ability_modifier(m.ability("Luck")) != 0
        })
        .unwrap();
    let pc = |t: u64| generate_pc(&mut Rng::new(main), &mut Rng::new(t), 0, &[], -18);
    let harvest = (0..5000)
        .map(pc)
        .find(|m| m.lucky("hp") != 0)
        .expect("Bountiful harvest");
    let plain = (0..5000).map(pc).find(|m| m.lucky("hp") == 0).unwrap();
    assert_eq!(harvest.max_hp, (plain.max_hp + harvest.lucky("hp")).max(1));
}

/// The group in the blade hall, every PC human, mid-sized and plain
/// (Personality 10, Agility 10), with the same augur.
fn in_the_blade_hall(seed: u64, applies_to: &str, modifier: i32) -> Game {
    let mut g = Game::new(scenario(), seed);
    g.start();
    for c in [
        "fight",
        "go inn",
        "pc1, take torches",
        "e",
        "n",
        "n",
        "attack goblins",
        "d",
    ] {
        g.command(c);
        while g.in_combat() {
            g.command("fight");
        }
    }
    for m in &mut g.st.group {
        m.race = "Human".into();
        m.traits.clear();
        m.abilities.insert("Personality".into(), 10);
        m.abilities.insert("Agility".into(), 10);
        m.abilities.insert("Strength".into(), 10);
        with_augur(m, applies_to, modifier);
    }
    g.command("light torch");
    g.command("n");
    g
}

#[test]
fn guardian_angel_helps_the_reflex_save_against_the_blade() {
    for seed in 1..40 {
        let mut g = in_the_blade_hall(seed, "trap_saves", 3);
        if g.st.scene != "blade_hall" {
            continue;
        }
        let out = g.command("w").join("\n");
        if !out.contains("Reflex save") {
            continue;
        }
        assert!(out.contains("+3 augur"), "{out}");
        return;
    }
    panic!("never reached the blade trap");
}

#[test]
fn fox_cunning_finds_and_disarms_the_trap() {
    for seed in 1..40 {
        let mut g = in_the_blade_hall(seed, "find_traps", 20);
        if g.st.scene != "blade_hall" {
            continue;
        }
        let out = g.command("search flagstones").join("\n");
        assert!(out.contains("loose flagstone"), "{out}");
        let out = g.command("jam the flagstone").join("\n");
        assert!(
            out.contains("+20 augur") && out.contains("success"),
            "{out}"
        );
        return;
    }
    panic!("never reached the blade hall");
}

#[test]
fn born_under_the_loom_helps_ability_checks() {
    for seed in 1..40 {
        let mut g = in_the_blade_hall(seed, "skill_checks", 2);
        if g.st.scene != "blade_hall" {
            continue;
        }
        g.command("search flagstones");
        let out = g.command("jam the flagstone").join("\n");
        if out.contains("Agility check") {
            assert!(out.contains("+2 augur"), "{out}");
            return;
        }
    }
    panic!("never rolled the disarm check");
}

#[test]
fn the_sheet_counts_carry_slots_and_picked_up_things() {
    let mut g = Game::new(scenario(), 3);
    g.start();
    for c in ["fight", "go inn"] {
        g.command(c);
        while g.in_combat() {
            g.command("fight");
        }
    }
    g.st.group[0].abilities.insert("Strength".into(), 10);
    let n = g.st.group[0].gear.len();
    let out = g.command("status pc1").join("\n");
    assert!(
        out.contains(&format!(
            "Slots: {n}/10 used, {} free (Strength 10)",
            10 - n
        )),
        "{out}"
    );
    g.command("pc1, take torches");
    let out = g.command("status pc1").join("\n");
    assert!(out.contains("torches"), "{out}");
    assert!(!out.contains(&format!("Slots: {n}/10")), "{out}");
    g.st.group[0].abilities.insert("Strength".into(), 1);
    let out = g.command("status pc1").join("\n");
    assert!(out.contains("/1 used, overloaded"), "{out}");
}

#[test]
fn weak_pcs_are_rerolled_under_the_house_rule() {
    let mut weak = 0;
    for s in 0..500u64 {
        let by_the_book = generate_pc(&mut Rng::new(s), &mut Rng::new(s ^ 7), 0, &[], -18);
        let house = generate_pc(&mut Rng::new(s), &mut Rng::new(s ^ 7), 0, &[], 0);
        assert!(total_modifier(&house.abilities) >= 0);
        if total_modifier(&by_the_book.abilities) < 0 {
            weak += 1;
            assert_ne!(house.abilities, by_the_book.abilities);
        } else {
            assert_eq!(house.abilities, by_the_book.abilities, "kept as rolled");
        }
    }
    // About 29% of 3d6-in-order sets total below 0.
    assert!((100..200).contains(&weak), "{weak} weak of 500");
    // The game applies the default to every PC.
    for seed in 0..30 {
        let g = Game::new(scenario(), seed);
        for m in &g.st.group {
            assert!(
                total_modifier(&m.abilities) >= MIN_TOTAL_MODIFIER,
                "seed {seed}"
            );
        }
    }
}

#[test]
fn status_takes_the_roster_number() {
    let mut g = Game::new(scenario(), 3);
    g.start();
    for (n, i) in [("1", 0), ("3", 2), ("#4", 3)] {
        let name = g.st.group[i].name.clone();
        let out = g.command(&format!("status {n}")).join("\n");
        assert!(out.contains(&format!("│ {name} ")), "{n}: {out}");
    }
    g.command("order pc3 first");
    let name = g.st.group[0].name.clone();
    let out = g.command("status 1").join("\n");
    assert!(
        out.contains(&format!("│ {name} ")),
        "follows marching order: {out}"
    );
    for n in ["0", "5"] {
        let out = g.command(&format!("status {n}")).join("\n");
        assert!(out.contains("No one is number"), "{n}: {out}");
    }
    let out = g.command("sheet 2").join("\n");
    assert_eq!(out.matches("─ Birth augur ").count(), 1, "{out}");
}
