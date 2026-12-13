# The Delian Tomb: adaptation notes

## What this is

A personal test scenario for znh, adapted from the structure of Matt
Colville's starter adventure "The Delian Tomb" (Running the Game, episode 1).
Kept from the original: goblins raid a village, the party follows them to an
old knightly tomb, a goblin patrol outside, a goblin band in the offering
hall, a blade trap in the passage, a bugbear boss in front of a great statue,
a riddle whose answer is the knights' oath spoken with your own name, a
hidden burial vault whose dead rise if disturbed, and a magic sword.

Changed or added for znh: all text is new; villagers, place names and the
bugbear are renamed; a kidnapped child (Pip) gives the party a goal and a
deadline (dawn, 06:00); villagers can join as a hireling and followers with
capacities (tracker, torchbearer, porter); the offering brazier and the oath
decide whether the dead rise when the sword is taken.

## How to play it through (expected path)

1. Fight the raiders on the green. Talk to Odda in the inn (`ask odda about
   pip`, `about tomb`). Recruit Brannoc, Wenna, Tam; douse the barn for Hobb.
2. Go north through the birch wood (Wenna's `tracker` saves an hour), find
   Pip's ribbon by searching the tracks.
3. On the knoll, fight the patrol or `sneak` behind the stones. If you sneak
   past, the patrol joins the boss fight from behind.
4. Hall of Offerings: fight the warband, `read oath`, optionally `offer coin`.
5. Passage: `search floor` finds the plate, `jam plate` or `step over plate`;
   otherwise the blade hits everyone on the way through (Agility 12, 1d8).
6. Watcher chamber: fight Grusk, free Pip (`unlock cage` with Grusk's key or
   `break cage`). `recite oath` opens the slab; `pick lock` also works (Ag 15).
7. Vault: `take sword`. With the oath sworn, the dead salute; otherwise four
   Delian dead rise.
8. Walk back to the green with Pip before 06:00.

## Monster conversion

| Original role | znh creature | hp | AC | Atk | Dmg | Notes |
|---|---|---|---|---|---|---|
| Goblin | goblin | 3 | 10 | -1 | 1d6 | DCC core goblin, infravision |
| Raid leader | goblin_boss | 5 | 12 | +0 | 1d6 | carries a whistle |
| Bugbear boss | bugbear (Grusk) | 15 | 14 | +3 | 1d8+2 | DCC bugbear, 3d8 HD |
| Undead knights | delian_dead | 5 | 13 | +1 | 1d8 | armoured skeleton, morale none |
| (added) wolves | wolf | 4 | 12 | +2 | 1d4 | random encounter only |

Totals for four level-0 PCs plus helpers: 5 raiders, 3 patrol, 5 warband,
1 bugbear, 4 optional skeletons. This is deadly for a funnel, as DCC intends;
Brannoc and the oath path are the safety valves.

## Gaps in the spec found while writing this

None of these changed the spec. Each is a place where the scenario either
uses a key the spec doesn't define yet, or works around the missing feature.

1. **`group_defeated` condition** is used in spec section 8 and here, but is
   not in the condition list of section 6.3.
2. **`combat_end` outcome filter.** Section 6.2 names the outcomes but not the
   key. This scenario uses `outcome: party_down` next to `on:`, like `scene:`.
3. **Check failure branch.** An interaction with `if: {check: ...}` has no
   way to say what happens on a failed check (sneaking past the patrol should
   start a fight on failure). Suggest `else: {text, do}` on interactions.
4. **Exit-specific `leave`.** The blade trap should fire only when crossing
   the passage, not when stepping back. Suggest a `via: <transition id>`
   filter on `leave` and `enter`.
5. **`start_combat` with groups from another scene.** The patrol ambush pulls
   the knoll's group into the statue chamber. The spec should say whether
   `start_combat` moves named groups to the current scene (assumed yes) or
   whether a `move_group` effect is needed.
6. **Hireling and follower sheets.** NPCs take their body from a group
   member, so Brannoc has creature stats, not the full character sheet the
   party table asks for; followers' `capacities` are put on group members,
   a key the spec doesn't define.
7. **Creature stat keys.** dcc_judge creatures have no hit dice, initiative,
   saves, speed or special abilities. They are kept as comments in
   `creatures.yaml`. Suggest optional `hd`, `init`, `saves`, `speed`,
   `specials` keys.
8. **Weight-based traps.** The original trap ignores small creatures. No
   condition can test that, so the trap hits everyone.
9. **Recurring patrol.** The original patrol leaves every four hours. A
   repeating `schedule` (`every:`) would express it; it is left out here.
10. **Multi-word verbs** like `put out` or `step over` are not described;
    interactions use single verbs only.
11. **Map.** There is no place in the format for a map. It lives in `map.md`
    as a reference for authors and tests; a later `map` key could let the
    engine print it.
