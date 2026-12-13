//! The Delian sword: an intelligent +1 lawful longsword (spec 7.5).

use znh::engine::WeaponBonus;
use znh::{Game, Scenario};

fn scenario() -> Scenario {
    Scenario::load_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/scenarios/delian_tomb"
    ))
    .expect("Delian Tomb loads")
}

fn play(g: &mut Game, cmd: &str) -> String {
    let mut out = g.command(cmd).join("\n");
    while g.in_combat() {
        out.push('\n');
        out.push_str(&g.command("fight").join("\n"));
    }
    out
}

/// In the burial chamber with the oath sworn and every member Lawful but
/// the last PC (Chaotic).
fn at_the_sarcophagus(seed: u64) -> Game {
    let mut g = Game::new(scenario(), seed);
    g.start();
    for c in [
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
        "take kindling from hobb",
        "n",
        "attack goblins",
        "d",
        "put kindling in brazier",
        "light brazier",
        "read the oath",
        "n",
        "w",
        "take key",
        "unlock cage",
        "search statue",
        "swear oath",
        "n",
    ] {
        play(&mut g, c);
    }
    assert_eq!(g.st.scene, "burial_chamber", "seed {seed}");
    for m in &mut g.st.group {
        m.alignment = "Lawful".into();
    }
    g.st.group[3].alignment = "Chaotic".into();
    g
}

#[test]
fn the_sword_goes_to_a_lawful_member_and_greets_them() {
    let mut g = at_the_sarcophagus(4);
    let out = play(&mut g, "take sword");
    let i = g.st.holder("delian_sword").expect("someone carries it");
    assert_eq!(g.st.group[i].alignment, "Lawful");
    let name = g.st.group[i].name.clone();
    assert!(
        out.contains(&format!(
            "{name} feels it through the dark steel sword: a steady warmth"
        )),
        "{out}"
    );
}

#[test]
fn a_chaotic_wielder_is_hurt_and_gets_no_bonus() {
    let mut g = at_the_sarcophagus(4);
    play(&mut g, "take sword");
    let hp = g.st.group[3].hp;
    let chaotic = g.st.group[3].name.to_lowercase();
    let out = play(&mut g, &format!("give sword to {chaotic}"));
    assert_eq!(g.st.holder("delian_sword"), Some(3), "{out}");
    assert!(out.contains("cold contempt"), "{out}");
    assert!(g.st.group[3].hp < hp, "1d4 damage: {out}");

    let goblin = g.scenario().creatures["goblin"].clone();
    assert_eq!(
        g.weapon_bonus("delian_sword", 3, &goblin),
        WeaponBonus::default()
    );
}

#[test]
fn a_lawful_wielder_gets_the_plus_one_and_bane_dice() {
    let mut g = at_the_sarcophagus(4);
    play(&mut g, "take sword");
    let i = g.st.holder("delian_sword").unwrap();
    let mut goblin = g.scenario().creatures["goblin"].clone();
    assert_eq!(
        g.weapon_bonus("delian_sword", i, &goblin),
        WeaponBonus {
            bonus: 1,
            bane_dice: vec![]
        }
    );
    goblin.kinds.push("demon".into());
    assert_eq!(
        g.weapon_bonus("delian_sword", i, &goblin).bane_dice,
        vec!["1d6".to_string()]
    );
}

#[test]
fn the_sword_wants_chaotic_foes_dead() {
    let mut g = at_the_sarcophagus(4);
    play(&mut g, "take sword");
    // The goblin patrol (chaotic) turns up again in the statue chamber.
    play(&mut g, "s");
    assert_eq!(g.st.scene, "statue_chamber");
    let patrol = g.st.encounters.get_mut("patrol").unwrap();
    patrol.scene = Some("statue_chamber".into());
    patrol.attitude = "hostile".into();
    for m in &mut patrol.members {
        m.status = znh::engine::FoeStatus::Alive;
    }
    let out = g.command("attack").join("\n");
    assert!(out.contains("a fierce, rising eagerness"), "{out}");
}
