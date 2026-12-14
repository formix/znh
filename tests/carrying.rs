//! Carrying and handing items between group members (spec 7.2), on the
//! Delian Tomb.

use znh::{Game, Scenario};

fn scenario() -> Scenario {
    Scenario::load_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/scenarios/delian_tomb"
    ))
    .expect("Delian Tomb loads")
}

fn cmd(g: &mut Game, c: &str) -> String {
    g.command(c).join("\n")
}

/// At the Hearth with Brannoc (hireling), Tam (torchbearer) and Hobb
/// (porter) recruited, and every member's Strength set to 10.
fn at_the_hearth() -> Game {
    let mut g = Game::new(scenario(), 7);
    g.start();
    for c in [
        "fight",
        "go inn",
        "recruit brannoc",
        "recruit tam",
        "e",
        "put out the burning barn",
        "w",
        "recruit hobb",
    ] {
        g.command(c);
        while g.in_combat() {
            g.command("fight");
        }
    }
    assert_eq!(g.st.scene, "the_hearth");
    for m in &mut g.st.group {
        m.abilities.insert("Strength".into(), 10);
    }
    g
}

fn holder(g: &Game, obj: &str) -> Option<String> {
    g.st.holder(obj).map(|i| g.st.group[i].id.clone())
}

#[test]
fn a_pickup_goes_to_the_member_with_most_room_unless_someone_is_named() {
    let mut g = at_the_hearth();
    // Tam and Hobb carry nothing; Tam is first in marching order. Brannoc,
    // a hireling, is never picked on his own.
    let out = cmd(&mut g, "take torches");
    assert!(out.contains("Tam takes the bundle of torches"), "{out}");
    assert_eq!(holder(&g, "torch_bundle").as_deref(), Some("tam"));
    let out = cmd(&mut g, "pc2, take torches");
    assert!(out.contains("hands the bundle of torches to"), "{out}");
    assert_eq!(holder(&g, "torch_bundle").as_deref(), Some("pc2"));
}

#[test]
fn give_and_take_from_move_items_between_members() {
    let mut g = at_the_hearth();
    cmd(&mut g, "pc1, take torches");
    let out = cmd(&mut g, "give torches to hobb");
    assert!(out.contains("to Hobb"), "{out}");
    assert_eq!(holder(&g, "torch_bundle").as_deref(), Some("hobb"));
    // `take from` hands it to whoever has the most room (Tam, not Hobb).
    let out = cmd(&mut g, "take torches from hobb");
    assert!(
        out.contains("Hobb hands the bundle of torches to Tam"),
        "{out}"
    );
    // Starting gear moves too.
    let gear = g.st.group[0].gear[0].clone();
    let word = gear.split([' ', '_']).next_back().unwrap().to_string();
    let out = cmd(&mut g, &format!("give {word} to pc2"));
    assert!(g.st.group[1].gear.contains(&gear), "{out}");
}

#[test]
fn followers_hold_only_what_their_capacity_needs() {
    let mut g = at_the_hearth();
    let gear = g.st.group[0].gear[0].clone();
    let word = gear.split([' ', '_']).next_back().unwrap().to_string();
    let out = cmd(&mut g, &format!("give {word} to tam"));
    assert!(out.contains("Tam won't carry"), "{out}");
    assert!(g.st.group[0].gear.contains(&gear));
    // The porter holds anything.
    let out = cmd(&mut g, &format!("give {word} to hobb"));
    assert!(out.contains("to Hobb"), "{out}");
}

#[test]
fn a_hireling_keeps_what_he_is_given_after_a_warning() {
    let mut g = at_the_hearth();
    cmd(&mut g, "pc1, take torches");
    let out = cmd(&mut g, "give torches to brannoc");
    assert!(
        out.contains("keeps whatever") && out.contains("(yes/no)"),
        "{out}"
    );
    assert_eq!(holder(&g, "torch_bundle").as_deref(), Some("pc1"));
    let out = cmd(&mut g, "no");
    assert!(out.contains("You keep it"), "{out}");
    assert_eq!(holder(&g, "torch_bundle").as_deref(), Some("pc1"));
    cmd(&mut g, "give torches to brannoc");
    let out = cmd(&mut g, "yes");
    assert!(out.contains("Brannoc's now"), "{out}");
    assert_eq!(holder(&g, "torch_bundle").as_deref(), Some("brannoc"));
    let out = cmd(&mut g, "take torches from brannoc");
    assert!(out.contains("part of the pay"), "{out}");
    let out = cmd(&mut g, "drop torches");
    assert!(out.contains("part of the pay"), "{out}");
    assert_eq!(holder(&g, "torch_bundle").as_deref(), Some("brannoc"));
    // Any other command cancels the question and runs.
    cmd(&mut g, "pc1, take spear from brannoc");
    let gear = g.st.group[0].gear[0].clone();
    let word = gear.split([' ', '_']).next_back().unwrap().to_string();
    cmd(&mut g, &format!("give {word} to brannoc"));
    let out = cmd(&mut g, "look");
    assert!(
        out.contains("You keep it") && out.contains("The Hearth"),
        "{out}"
    );
}

#[test]
fn overload_doubles_time_and_lowers_agility_checks() {
    let mut g = at_the_hearth();
    g.st.group[0].abilities.insert("Strength".into(), 2);
    // Weapon and trade good; the d24 starting item is dropped to keep the count.
    g.st.group[0].gear.truncate(2);
    let pcs_gear = g.st.group[0].gear.len() as i32;
    assert!(pcs_gear >= 2);
    let out = cmd(&mut g, "pc1, take torches");
    assert!(out.contains("overloaded"), "{out}");
    let inv = cmd(&mut g, "inventory");
    assert!(inv.contains("3/2 slots, overloaded"), "{inv}");
    // Twice the slots is the hard limit.
    g.st.group[0].abilities.insert("Strength".into(), 1);
    let out = cmd(&mut g, "give torches to tam");
    assert!(out.contains("to Tam"), "{out}");
    let out = cmd(&mut g, "pc1, take torches");
    assert!(out.contains("can't carry any more"), "{out}");
    // Moving with an overloaded member takes twice as long.
    let before = g.st.now;
    cmd(&mut g, "e");
    assert_eq!(g.st.now - before, 2, "1-minute walk doubled");
}

#[test]
fn a_porter_takes_the_kindling_and_hands_it_over() {
    let mut g = at_the_hearth();
    for c in ["e", "n", "search tracks"] {
        g.command(c);
        while g.in_combat() {
            g.command("fight");
        }
    }
    assert_eq!(g.st.scene, "birch_wood");
    let out = cmd(&mut g, "gather dead wood");
    assert!(out.contains("Hobb now carries"), "{out}");
    assert_eq!(holder(&g, "kindling").as_deref(), Some("hobb"));
    let out = cmd(&mut g, "pc1, take kindling from hobb");
    assert!(
        out.contains("Hobb hands the bundle of kindling to"),
        "{out}"
    );
    assert_eq!(holder(&g, "kindling").as_deref(), Some("pc1"));
    // A dismissed follower hands back what the group gave him.
    cmd(&mut g, "give kindling to hobb");
    let out = cmd(&mut g, "dismiss hobb");
    assert!(
        out.contains("Hobb hands back the bundle of kindling"),
        "{out}"
    );
    assert!(g.st.carried("kindling"));
}
