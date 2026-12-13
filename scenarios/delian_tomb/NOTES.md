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
deadline (dawn, 06:00); villagers can join as a hireling (Brannoc) and followers
with capacities (tracker, torchbearer, porter); the offering brazier and the oath
decide whether the dead rise when the sword is taken.

## How to play it through (expected path)

1. Fight the raiders on the green. Talk to Odda in the inn (`ask odda about
   pip`, `about tomb`). Recruit Brannoc, Wenna, Tam; douse the barn for Hobb.
2. Go north through the birch wood (Wenna's `tracker` saves an hour), find
   Pip's ribbon by searching the tracks. `gather dead wood` (brambles, dead
   leaves and fallen wood, 10 min) makes a bundle of kindling (4 slots,
   `combustible`; as many as you like; a porter takes it if there is room).
   A bundle also makes a campfire for one `camp` (8 hours: 2 hp instead of
   1, but camping eats the night before Pip's 06:00 deadline).
3. On the knoll, fight the patrol or `sneak` behind the stones. If you sneak
   past, the patrol joins the boss fight from behind.
4. Hall of Offerings: fight the warband. The oath carving is hidden in the
   shadows until the brazier burns: `put kindling in brazier`, then `light
   brazier` from a burning torch. The fire lights the hall (scene state
   `firelit`) and reveals the carving; then `read oath`, optionally `offer 2 silver`: the first
   offering of 2 sp or more gives every PC +1 Luck (once); less is flavour.
   Forgot the kindling? The Barrow Slopes, east of the knoll (area
   `tomb_exterior`, 10 min each way, random encounters), have two more
   bundles' worth: `gather brambles` there. Anything combustible the group
   carries works as fuel. Without fuel there is no oath, so the slab needs
   `pick lock`.
5. Passage: `search floor` finds the plate, `jam plate` disables it;
   otherwise the blade hits the first two in marching order on the way to
   the statue (Agility 12, 1d8). Halflings don't set it off; it passes over
   dwarves and halflings. Goblins reset it (manual re-arm).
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

## Spec gaps found while writing this

Writing the first version turned up 11 gaps in spec v0. All were settled
with Jean-Philippe on 2026-12-13 and folded into spec v0.1, and this scenario
now uses the v0.1 keys:

| Gap | Settled as (spec section) |
|---|---|
| Monster bands were "groups" | "group" is the players' side only; monster bands are `encounters`, planned or random; tables are `random_tables`, scenes pick one with `random:` (0, 5.4) |
| No `group_defeated` condition | `encounter_defeated`: every member dead, fled, surrendered or pacified; sneaking past doesn't count (6.3) |
| No `combat_end` outcome key | `outcome:` filter with nine outcomes, including `party_down` (PCs down, hirelings play on) and `group_down` (game over) (6.2, 7) |
| No branch for a failed check | `else: {text, do}` on interactions and triggers (5.3) |
| `leave` fired on every exit | `via: <transition>` filter; traps are triggers with `rearm:` (rounds, minutes or manual) and `disable` (6.2, 6.5) |
| Encounters couldn't change scene | `move_encounter` moves the survivors; members who fled rally and return (6.4) |
| Hireling and follower sheets | `characters:` section; NPCs point to a character and a scene (5.5, 5.6) |
| Creature keys too thin | `hd`, `init`, `attacks`, `action_dice`, `speed`, `saves`, `alignment`, `specials` (5.4) |
| Small and light creatures and traps | `who:` selectors with marching order and race traits (`small`, `light`); `triggered_by` (6.6) |
| Recurring patrol | `on: time, every:, until:` (6.2) |
| Multi-word verbs | Phrasal verbs in `verbs:` (5.3) |
| Map | No engine map. `map.md` is an author's reference to translate and validate the scene flow (2) |

Also settled: every description keeps its light, infravision and touch
versions; followers stay out of combat unless an encounter has
`targets_followers` (the patrol does, since it ambushes from behind), each
follower has a 10% chance to be caught by the blade trap, and every follower
checks 2d6 morale (base 7) at the first encounter after entering the tomb
(the warband in the Hall of Offerings), then on the usual
old-school triggers.

Party rules settled at the same time: hirelings never check morale (no loyalty
score); followers check morale; when every PC and hireling is down, the
followers flee.
