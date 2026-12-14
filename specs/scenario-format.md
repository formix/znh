# znh scenario format, v0.1 draft

Status: draft. Nothing here is implemented yet. v0.1 folds in the decisions
taken while translating *The Delian Tomb* (see `scenarios/delian_tomb/`).
Items marked **[A]** are details I filled in; they stand unless you object.

## 0. Terms

| Term | Meaning |
|---|---|
| **group** | The players' side only: PCs, hirelings and followers. Never used for monsters. |
| **active member** | A PC or a hireling. Followers are group members but not active ones. |
| **encounter** | A band of creatures (monsters or non-joining NPCs) the group meets. It is either **planned** (placed in a scene) or **random** (drawn from a random table). |
| **defeated** | An encounter none of whose members is still a threat: each is dead, fled, surrendered or pacified. Peaceful outcomes count. |
| **area** | A named set of scenes, such as a dungeon. Leaving the area means moving to a scene with another area. |

## 1. Starting point

dcc_judge already has a working adventure format
(`adventures/elders_secret/adventure.yaml`): YAML, scenes as graph nodes,
transitions as links, objects with named rules and authored interactions,
creatures, traps, encounter tables, and saves stored as changes on top of an
immutable adventure. znh keeps that shape so its content can be ported almost
line for line (dcc_judge `groups` become znh `encounters`).

The big difference is that znh has **no LLM Judge**. Everything the player can
do must be resolvable from the scenario data plus built-in verbs. So the format
adds:

1. **Vocabulary** on every noun-like element (nouns, adjectives) and phrasal
   verbs, so a classic parser can resolve `put out the burning barn`.
2. **General triggers** (event + filters + conditions + effects, with an
   `else` branch), replacing the Judge's case-by-case rulings.
3. **The group**: 4 PCs, 2 hirelings and any number of followers, with
   followers' capacities usable in conditions.

## 2. File layout

One scenario is one directory named after the scenario `id`. YAML 1.2,
UTF-8. (YAML 1.2 matters: a YAML 1.1 reader such as PyYAML reads the key
`on:` as the boolean `true`. serde_yaml follows 1.2; tools in other languages
must too, or quote `"on"`.)

```
scenarios/<id>/
  scenario.yaml        # header, party rules, characters, npcs, globals, endings
  scenes/*.yaml        # optional split: scenes, transitions, objects
  creatures.yaml       # optional split: creatures, encounters, random tables
  flow.md              # scene flow diagram (Mermaid), for authors
  map.md               # reference map, for authors (see below)
  NOTES.md             # sources, adaptation notes, expected playthrough
```

The loader merges all YAML files; a single `scenario.yaml` is also valid.
`flow.md`, `map.md` and `NOTES.md` are never read by the engine.
`map.md` is a reference used when translating an adventure into the scene
flow, and to validate that translation (every room is a scene, every door a
transition). There is no in-game map.

Shared rule tables (weapons, armour, crit, fumble, occupations, reaction...)
are not part of a scenario: they live in `data/tables/` and are taken from
dcc_judge as-is.

## 3. Top level

| Key | Required | Meaning |
|---|---|---|
| `id`, `title`, `version` | yes | Identity. `version` is the format version (`0`). |
| `start` | yes | `{scene: <id>, time: "08:00", light: lit}` |
| `party` | no | Group constraints (section 7) |
| `characters` | no | Recruitable hirelings and followers (section 5.5) |
| `flags`, `counters` | no | Initial named values; counters may have `thresholds` |
| `vocabulary` | no | Scenario-wide synonyms (`{lantern: [lamp]}`) |
| `scenes`, `transitions` | yes | The map |
| `objects` | no | Objects not placed in a scene yet (spawned by effects) |
| `creatures`, `encounters`, `npcs` | no | Statistics, encounters, talking characters |
| `random_tables` | no | Random encounter tables; the one named `default` is used by scenes that don't pick one |
| `triggers` | no | Global triggers (section 6) |
| `endings` | no | Win/loss outcomes, each a trigger with `ending: true` |

## 4. Text

Every text field accepts either a string or the dcc_judge perception map
`{light, infravision, touch}`. A string is used for all three. Every
description should give all three; a plain string is a shortcut for scenes
that are always lit.

`{flag.name}`, `{counter.name}`, `{state.object.key}` and `{pc.leader}` are
substituted at render time.

## 5. Map elements

### 5.1 Scene

```yaml
- id: crypt
  name: Flooded Crypt
  area: barrow             # optional; used by trap re-arming and "leaving the dungeon"
  lit: false
  safe: false              # safe scenes: no random encounters, no fights
  random: default          # default | none | <random table id>
  front_rank: 2            # combat frontage, default 2
  first_visit: "Read once, on first entry."
  description: "Permanent description."
  states:                  # optional named states (set_scene_state) that swap description and/or light
    flooded: {description: "Black water to the knee."}
    torchlit: {lit: true}  # overrides `lit` while current
  objects: [...]
  encounters: [{encounter: bone_rats}]    # planned encounters placed here
  triggers: [...]          # local triggers, active only while here
```

### 5.2 Transition (exit)

```yaml
- id: crypt_stair
  from: hall
  to: crypt
  minutes: 10              # exploration cost, default 10 (one turn)
  one_way: false
  barrier: crypt_door      # an object; its state gates passage
  hidden: {find: hall_wall, dc: 12, passive: {races: [Elf], dc: 15}}
  requires: {capacity: climbing}   # optional condition (section 6.3)
  ends:
    hall:  {direction: down, words: [stair, steps], description: "Steps go down."}
    crypt: {direction: up,   words: [stair, steps], description: "Steps go up."}
```

`go down`, `down`, `d`, `go stair` all resolve to this exit from `hall`.

### 5.3 Object

```yaml
- id: rusty_key
  name: rusty key
  nouns: [key]
  adjectives: [rusty, iron]
  material: iron
  portable: true
  slots: 0                         # carry slots (7.2): 1 if left out, 0 tiny, 2+ bulky
  tags: [key]                      # item kinds (7.2); `combustible` = burns (fuel, campfire, 7.3)
  copies: false                    # true: any number of identical copies (below)
  hidden: {find: altar, dc: 10}    # revealed by searching the altar
                                   # `hidden: true`: no search finds it; only a `reveal` effect
  rules: {key: true}               # named engine rules, as in dcc_judge
  sword: {...}                     # an intelligent magic sword (7.5)
  state: {}                        # initial state values
  description: "A rusty iron key."
  interactions:                    # authored verbs beyond the built-ins
    - verbs: [turn, twist, "turn over"]
      with: crypt_door             # optional second noun ("turn key in door")
      if: {check: {ability: Agility, dc: 10, who: best}}
      minutes: 1
      text: "The lock grinds open."
      do:
        - {set_state: {crypt_door.locked: false}}
      else:                        # optional; runs when `if` is false
        text: "The key snaps in the lock."
        do: [{remove: rusty_key}]
```

**Verbs.** `verbs` may hold phrasal verbs written with a space (`"put out"`).
The parser matches the longest verb first; the particle may come before or
after the noun (`put out fire`, `put fire out`). Built-in phrasal synonyms
(`pick up` = take, `put down` = drop, `look at` = examine...) need not be
listed.

**`if` and `else`.** When `if` is true, `text` and `do` run. When it is false:

- with `else`, the `else` text and effects run;
- without `else`, a failed `check` prints a generic "You fail.";
- without `else`, any other false condition makes the interaction invisible,
  and the built-in verb applies.

An attempt costs `minutes` whether it succeeds or fails.

**`with`.** When the command names one noun, it may be the host or the `with`
object (`fill brazier`, `put kindling`). When it names two (`put kindling in
brazier`), they must be the host and its `with`; an unknown noun never stands
for the `with` object, so `put coin in brazier` does not run a `with:
kindling` interaction. Interactions are tried in order; the first whose `if`
holds (or that has an `else`) runs.

`with: {tag: combustible}` matches any object with that tag that the group
carries (`put kindling in brazier`, `put cage in brazier` if someone carried
it). With only the host named (`fill brazier`), it picks what the group
carries if all such things are copies of one object; otherwise the player
must name one. In effects, `remove: $with` removes the object `with`
matched, and a `set_state` value `$with` stores its name (`set_state:
{brazier.fuel: $with}`, shown with `{state.brazier.fuel}`). When a noun fits
several things (`bundle`: kindling or torches), the one some `with` here
would take wins. **[A]**

**Containers.** An object with `rules: {container: true}` holds other
objects. Built in: `put <thing> in <container>` (the group must carry it, 1
minute), `look in <container>`, and `take <thing>` for what it holds.
Examining a container prints its description, then what it holds ("In it:
the bundle of kindling."); the scene's "You see:" line leaves contents out.
In effects, `move_item: {object: ..., to: <container>}` puts something in
and `empty: {in: <container>, tag: ...}` destroys what it holds (all, or
only things with the tag; fuel that burns). Condition `contains: {in:
<container>, tag: ... | object: ...}` is true while it holds such a thing.
Authored interactions still come first (the brazier's `put` takes fuel).
**[A]**

**`copies: true`.** `give_item` or `spawn` of an object that is already
somewhere makes a new, identical copy (ids `kindling#2`, `kindling#3`...;
copies that were used up are reused). Copies are interchangeable: a command
naming them picks any one, `has_item: kindling` is true if the group carries
any, and `remove: kindling` removes one the group carries. Count gathering
with a counter to limit it. **[A]**

Built-in verbs (take, drop, open, close, unlock, light, search, break, force,
attack, give, equip...) work on any object whose rules allow them.
`interactions` only add or override.

### 5.4 Creatures, encounters, random tables

```yaml
creatures:
  bugbear:
    name: bugbear
    hd: 3d8              # hp rolled per creature from this...
    hp: 15               # ...unless a fixed hp is given
    init: 1
    ac: 14
    attacks:
      - {name: spiked club, bonus: 3, damage: 1d8+2}
    action_dice: [1d20]
    speed: 30
    saves: {fort: 2, ref: 1, will: 0}
    morale: 9
    morale_fail: flee    # flee | surrender | fight
    alignment: chaotic
    sees_in_dark: true
    specials: [surprise_1_in_3]
    kinds: [goblinoid]
    loot: [...]          # objects dropped on death
```

All keys but `name`, `ac` and one of `hd`/`hp` are optional. The dcc_judge
shorthand `attack: 3` + `damage: 1d8+2` stays valid for a single attack.
`specials` are named engine rules, like object `rules` (examples: `undead`,
`half_damage: piercing`, `surprise_1_in_3`); unknown names are load errors.

```yaml
encounters:
  crypt_guard:
    name: the crypt guard
    attitude: hostile          # hostile | uncertain | unaware | friendly | neutral
    targets_followers: false   # true: monsters may attack followers (7)
    members:
      - {creature: bugbear, chief: true, name: Grusk}
      - {creature: goblin, count: 3}
    description: "A bugbear and three goblins around a brazier."

random_tables:
  default:
    level: 1
    table:
      - {id: rats, weight: 3, limit: 2, encounter: rats, text: "..."}
      - {id: drip, weight: 1, text: "Water drips somewhere."}   # flavour only
```

An encounter id is used both for planned placement (`scene.encounters`) and
in random table entries (`encounter:`). Its state (hp of each member, who fled,
who surrendered) persists for the whole game.

### 5.5 Characters (hirelings and followers)

Recruitable people are characters, not creatures.

```yaml
characters:
  brannoc:
    role: hireling
    level: 1
    class: warrior
    occupation: soldier
    race: Human
    abilities: {str: 13, agi: 10, sta: 14, per: 9, int: 8, luck: 11}
    hp: 9
    equipment: [spear, leather_armour, shield]
    wage: {silver: 2, per: day}
  wenna:
    role: follower
    occupation: shepherd
    capacities: [tracker]
    alignment: neutral             # lawful | neutral | chaotic; rolled if left out
```

A hireling is a full DCC character; any value left out is generated from
occupation, race and level, as for a random PC. Apart from being a hireling,
they stand like a PC: they take 10% of the treasure as pay, and now and then
ask to keep a magic item. A hireling never has the `porter` trait. A follower
needs only an occupation and its capacities; level 0 and 1d4 hp come from the
rules. Followers have no class and can be hired too, for less than a
hireling.

### 5.6 NPCs

```yaml
npcs:
  - id: brannoc
    character: brannoc           # a recruitable character...
    scene: the_hearth            # where the NPC stands until recruited
    topics:                      # "ask brannoc about wages"
      wages: {text: "\"Two silver a day.\"", do: [{set_flag: knows_wage}]}
      _default: {text: "He shrugs."}
    recruit: {as: hireling, if: {flag: raid_over}}
  - id: reeve_odda
    encounter: odda              # ...or a member of an encounter, for talkers who never join
    scene: the_hearth
    topics: {...}
```

## 6. Triggers and effects

### 6.1 Shape

```yaml
- id: blade
  on: leave                      # event
  scene: blade_hall              # filters (6.2)
  via: blade_statue
  triggered_by: {not_traits: [light]}
  if: {state: {plate.jammed: false}}   # conditions (6.3)
  rearm: {rounds: 0}             # or once: true (6.5)
  do:                            # effects (6.4)
    - message: "A blade sweeps out of the ceiling!"
    - damage: {who: {first: 2, not_traits: [small]}, dice: 1d8, check: {ability: Reflex, dc: 12}}
  else: {...}                    # optional, as for interactions
```

### 6.2 Events (`on`) and filters

| Event | Filters |
|---|---|
| `enter`, `leave` | `scene`, `via: <transition id>` |
| `turn` (each exploration turn), `round` (each combat round) | `scene` |
| `take`, `drop` | `scene`, `object` |
| `use` (an interaction id), `talk` (topic) | `scene` |
| `flag`, `counter` (a threshold is crossed) | name |
| `time` | `at: "06:00"`, `after: minutes`, or `every: minutes` (from game start) with optional `until: <condition>` |
| `combat_start` | `scene`, `encounter` |
| `combat_end` | `scene`, `encounter`, `outcome` (one value or a list) |
| `hp_zero` | `who` |

Every filter accepts one value or a list (`encounter: [raiders, patrol]`).

`triggered_by: <who selector>` (6.6) restricts which group members can set off
an `enter`/`leave` trigger; if nobody matches, the trigger does not fire.

**Combat outcomes:** `victory` (every member killed), `encounter_fled`,
`encounter_surrendered`, `pacified` (ended by talk, bribe or reaction),
`group_fled`, `group_surrendered`, `party_down` (every PC down; hirelings play
on), `group_down` (every active member down; followers flee, the game ends).

### 6.3 Conditions (`if`)

A map; several keys mean AND. `all`, `any` and `not` combine.

`flag`, `counter: {name: {gte: 3}}`, `state: {obj.key: value}`,
`has_item` (anyone in the group), `in_scene`, `in_area`, `visited`,
`light` (lit/dark), `mode` (exploration/combat),
`capacity` (someone in the group, followers included, has it),
`party_size: {gte: n}`, `encounter_defeated: <id>`,
`chance: 0.25`, `check: {ability: Strength, dc: 12, who: best | leader | each}`.

A `check` (and a `damage` effect's `check`) names an ability or one of the
DCC saving throws `Reflex`, `Fortitude` or `Will` (user decision). An ability
check is d20 + ability modifier; a save is d20 + the save (Agility, Stamina or
Personality modifier at level 0). The member's birth augur adds its lucky
roll where it applies (7.0). Traps should use saves: the Delian blade trap is
`check: {ability: Reflex, dc: 12}`.

`encounter_defeated` is true when every member is dead, fled, surrendered or
pacified (attitude made friendly or neutral by talk, a bribe, a reaction roll
or `set_attitude`). Sneaking past does not defeat an encounter. If fled
members come back (`move_encounter`), the encounter is no longer defeated.

### 6.4 Effects (`do`)

| Effect | Meaning |
|---|---|
| `message` | Print text |
| `set_flag`, `clear_flag`, `add: {counter: n}` | Named values |
| `set_state`, `set_description`, `set_scene_state` | Change an object or scene |
| `reveal`, `hide` | Hidden object or exit |
| `spawn`, `remove`, `move_item`, `give_item` | Item locations; `give_item: obj` or `give_item: {object, to}` (7.2) |
| `damage: {who, dice, check}`, `heal`, `condition` | Harm and help; `who` per 6.6 |
| `douse`, `soak`, `loud` | Light and noise (as dcc_judge) |
| `move_party: scene` | Teleport, chute, fall |
| `advance: minutes` | Spend time |
| `start_combat: {encounters: [...], surprise}` | Switch to combat (section 8); only encounters in the current scene |
| `move_encounter: {encounter, to: <scene> \| here}` | Move an encounter's remaining members (see below) |
| `set_attitude: {encounter, attitude}` | Reaction change |
| `recruit: npc`, `dismiss: npc` | Hireling or follower joins or leaves |
| `schedule: {after \| every: minutes, until, do: [...]}` | Timed event; runs while the group is away |
| `rearm: <trigger id>` | Arm a trap trigger again (also clears `disabled`) |
| `disable: <trigger id>` | Disarm a trap until `rearm` |
| `morale: {npc, add: n}` | Change a follower's morale score |
| `sword_says: {object, text}` | A magic sword communicates with whoever carries it (7.5) |
| `end: ending_id` | Game over or victory |

`move_encounter` moves the encounter as it is, never a fresh copy: wounded
members keep their hp, the dead stay dead, surrendered and pacified members
stay behind, and members who fled rally and come back with it.

Unknown keys are load errors, as in dcc_judge.

### 6.5 Firing limits and traps

A trigger fires every time by default. `once: true` makes it fire once.
A trap is an ordinary trigger (usually `enter`/`leave` with `via`) plus a
hidden object to find, with `rearm:` instead of `once`. After it fires it is
unarmed until it re-arms:

| `rearm` | Re-arms |
|---|---|
| `{rounds: n}` | automatically after n combat rounds; `{rounds: 0}` is instant |
| `{minutes: n}` | automatically after n minutes |
| `manual` | when the group leaves the trap's `area`, or earlier by chance: 10% after the first turn spent in the area, 20% after the second, and so on; the chance resets once re-armed |
| `{manual: {per_turn: 0.05}}` | same, with another step |

Jamming or disarming a trap (an interaction with `disable: <trigger id>`)
stops it re-arming until a `rearm` effect, for example a monster resetting it.

### 6.6 Who: selecting group members

`who` is used by `damage`, `heal`, `condition`, `check` and `triggered_by`.

| Value | Selects |
|---|---|
| `each` | every active member (PCs and hirelings) |
| `all` | the whole group, followers included |
| `leader` | the character at the head of the marching order |
| `best` | (checks only) the active member with the best modifier |
| `random` | one active member |
| `pcs` | every living PC, standing or down |
| `{first: n}` | the first n of the marching order |
| filter map | `{traits: [...], not_traits: [...], races: [...]}`, combinable with `first` |

Characters have **traits** that come from race: halflings are `small` and
`light`; dwarves are `small`. What a trait means is up to each trigger: the
Delian blade is not set off by `light` characters and passes over `small`
ones. The player sets the marching order (`order brannoc first`).

**Followers and traps.** `who` selectors pick active members only (except
`all`). In addition, whenever a trap's `damage` fires, **each follower** rolls
percentile dice and is caught too on a roll under the trap's `followers`
chance (default 10%). Traits still apply: a `small` follower is not hit by the
Delian blade.

```yaml
- damage: {who: {first: 2}, dice: 1d8, followers: 0.25}
```

## 7. The group

```yaml
party:
  pcs: {count: 4, level: 0, generate: random}     # or a list of pre-mades
  hirelings: {max: 2}
  followers: {max: null}                          # unlimited
  capacities:                                     # scenario adds to the base list
    tracker: "Reads tracks."                        # a description...
    rope_bearer:                                    # ...or a description and what it holds (7.2)
      text: "Carries rope; enables climbing transitions."
      holds: [rope]
```

| Role | Slots | Active | Controlled | Morale |
|---|---|---|---|---|
| PC | 4 | yes | Fully, by order | never |
| Hireling | 2 | yes | By order; may refuse | never checks morale |
| Follower | unlimited | no | Not individually | checks morale (7.1) |

- Play goes on while at least one active member stands. All PCs down is
  `party_down`, and the hirelings carry on.
- When every active member is down, the followers flee and the game ends
  (`group_down`).
- Followers are level 0 with 1d4 hp, have no attacks by default and carry
  one or more `capacities`. A follower with `torchbearer` holds the light so
  no PC needs a free hand; `porter` carries any of the group's load (7.2);
  `tracker` keeps the trail; `climbing` satisfies
  `requires: {capacity: climbing}`. Only followers can have `porter`.
- Followers stay out of harm's way. In combat, monsters never target them
  unless the encounter says so with `targets_followers: true` (an ambush from
  behind, archers, a monster that hunts the weak). Traps can still catch them
  (6.6).

### 7.0 The 0-level character sheet

Every generated PC gets the full DCC 0-level sheet (DCC core rules, chapter
1; tables from dcc_judge in `data/tables/`):

| Entry | Rule |
|---|---|
| Abilities | 3d6 in order: Str, Agi, Sta, Per, Int, Luck; Table 1-1 modifiers |
| Minimum total (house rule) | Not DCC: if the six modifiers add up to less than 0, all six are rolled again (Purple Sorcerer's generator offers this as "Minimum Total Ability Bonus Allowed Per Sheet"). It is a campaign rule, so scenarios cannot change it. The campaign is the game installed on the computer (user decision): campaign rules are the game settings (`min_total_modifier`, default 0, from -18 = off to 5; see README) |
| Birth augur | d30 on Table 1-2 (`birth_augurs.yaml`). The lucky roll is the Luck modifier at creation and never changes afterwards, even when Luck is spent or lost |
| Hit points | 1d4 + Stamina modifier (+ Bountiful harvest), minimum 1 **[A: minimum 1]** |
| Occupation | Race-weighted roll on the occupations table: trained weapon and trade good. A trade good that is only coins (tax collector, merchant...) goes to the purse |
| Equipment | one d24 roll on Table 3-4 (`starting_equipment.yaml`) |
| Money | 5d12 cp |
| AC | 10 + Agility modifier (+ Charmed house). No armour is worn: the engine has no `wear` action yet |
| Initiative | Agility modifier (+ Speed of the cobra) |
| Saves | Reflex = Agi, Fortitude = Sta, Will = Per modifiers (+ save augurs) |
| Attack | level 0 has no attack bonus: melee Str, missile Agi, melee damage Str (+ attack/damage augurs; Pack hunter with the trained weapon only) |
| Speed | race speed (`races.yaml`), Wild child 5' per point |
| Languages | Common; dwarves, elves and halflings also their own tongue **[A]**. DCC's extra languages (Intelligence, Birdsong) come from Appendix L, which dcc_judge has no table for; they are not rolled yet |
| Alignment, XP | random alignment; XP 0 |

Hirelings also roll a birth augur (they are full characters); followers do
not. `status <member>` (a name, or the number `status` shows in front of them) shows the sheet, boxed for a terminal (sections: abilities, birth augur, combat, saves, gear and money with carry slots used/free, other); `sheet [member]` and `examine <member>` do too. Bare `status` stays the marching-order roster; bare `sheet` shows every PC and hireling.

Where the lucky roll is applied today: ability checks (Born under the loom),
saves (Lucky sign, Struck by lightning, Lived through famine, Resisted
temptation, Guardian angel when a trap's `damage` calls for the save),
searching (Fox's cunning for hidden things that disarm a trap, Four-leafed
clover for hidden exits), checks to disarm a trap (an interaction with a
`disable` effect: Fox's cunning), hit points, AC, initiative, speed. The
combat augurs (attack, damage, crits, fumbles, mounted, unarmed) are on the
sheet and ready for round-based combat (plan step 3). Spells, turning,
corruption, magical healing and poison have no roll in the engine yet.

### 7.1 Follower morale

DCC itself has no 2d6 morale; dcc_judge already uses the old-school 2d6 check
(design 9.7), so followers use it too.

- **Roll:** 2d6 per follower. A roll equal to or under the morale score holds;
  a higher roll fails.
- **Score:** base 7, plus modifiers, capped between 2 and 12:

| Modifier | Value |
|---|---|
| Every active member is up and well (none at 0 hp, none below half hp) | +1 |
| The group leader's Personality modifier **[A]** | -3 to +3 |
| A group member died in this area **[A]** | -1 |
| Follower paid or rewarded beyond the usual (an effect `morale: {npc, add}`) **[A]** | +1 |
| Scenario modifiers (`morale_modifiers` on the scene or encounter) | any |

- **When:**
  - **Entering a dungeon:** each time the group enters a dungeon (an
    `area`), the first encounter met inside triggers one check per follower,
    before the fight or talk begins. Later encounters in the same visit don't.
  - **After that, the old-school triggers**, as in dcc_judge design 9.7,
    applied to the group. Each fires once per dungeon visit, and triggers set
    off by the same event make one check:
    - the first death in the group;
    - half or more of the active members down;
    - the group leader down;
    - the follower itself caught by a trap (unexpectedly great danger) **[A]**.
  - When every active member is down there is no roll: all followers flee.
- **Failure:** the follower bolts. It leaves the group and runs to the last
  safe scene the group passed through, where it waits and can be recruited
  again once the group returns. **[A]**

### 7.2 Carrying and handing items over

One rule for everyone in the group: each member carries their own load.

- **Slots.** A member has carry slots equal to their Strength score. An item
  takes the object's `slots` (1 if left out; 0 for tiny things such as a key
  or a purse; 2 or more for bulky ones). Each line of starting gear takes 1
  slot. **[A]**
- **Overload.** A member may carry up to twice their slots, never more.
  While anyone standing carries more than their slots, travel and
  exploration take twice as long (transitions, interactions, searching), and
  each overloaded member rolls one die lower on the dice chain (d16 for d20)
  for Agility checks and attacks.
- **Who holds what.**
  - PCs hold anything.
  - Hirelings hold anything, but whatever the group hands them is theirs, as
    pay. Giving to a hireling warns and asks for a yes or no first. A
    hireling never gives back, drops or hands over what they hold (while
    alive).
  - A follower with `porter` holds anything.
  - Any other follower holds only what its capacities need, matched on the
    object's `tags`: `torchbearer` holds `light` (any object with
    `rules: {light_source: true}` counts), and a scenario capacity holds its
    `holds` tags. Everything else is refused. Starting gear counts as `light`
    when it names a torch, lantern or candle, and `rope` when it names rope.
    **[A]**
- **Commands.**
  - `give <item> to <member>`: the holder hands it over.
  - `take <item> from <member>`: it goes to whoever else has the most free
    slots.
  - `take <item>`: picks it up; it goes to whoever has the most free slots
    and would hold it, never to a hireling (that would make it their pay);
    ties go to the first in marching order.
  - `<member>, take <item> [from <member>]`: names who takes it.
  - `inventory`: every member's load, slots used and free, and who is
    overloaded.
  - A hand-over or pick-up costs 1 minute. **[A]**
- **`give_item` effect.** `give_item: kindling` puts the object with the
  carrier picked as for `take`. `give_item: {object: kindling, to: porter}`
  names the member, by member id (`pc1`, an NPC id) or by capacity (the first
  member standing with it). With no one able, the object lands on the floor.
  `move_item: {to: group}` works like `give_item`.
- **Leaving the group.** A dismissed follower hands back what it carried; a
  dismissed hireling keeps it. A follower who bolts (7.1) runs off with its
  load, and has it again if recruited again. **[A]**
- A dead or downed member's load stays with them; `take <item> from
  <member>` gets it back, from a dead hireling too.

### 7.3 Camping

`camp` (also `make camp`, `sleep`) is a full rest of 8 hours, outside combat.

- The game first warns how long it takes ("It is 22:01; you would break camp
  at 06:01"), adds the `warning` of each `time` trigger or ending whose `at`
  falls before then and whose `if` holds, and asks yes or no.
- If anyone carries a `combustible` object, the first one found makes a
  campfire and is used up.
- Time passes turn by turn: random encounters and timed triggers happen as
  usual. A fight cuts the rest short, with no healing.
- An unbroken rest heals every member who is not dead 1 hp (DCC overnight
  rest), or 2 hp by a campfire. **[A]**

```yaml
- id: too_late
  on: time
  at: "06:00"
  if: {not: {flag: pip_freed}}
  ending: true
  warning: Pip must be freed before sunrise (06:00), or it will be too late.
```

### 7.4 Money

Each member carries their own money (user decision). 1 gp = 10 sp = 100 cp.

- **Start.** A generated level-0 PC starts with 5d12 cp (DCC). A hireling
  or follower starts with its sheet's `money` (`money: {sp: 2}`, or a
  number of cp), else none. `inventory` shows each member's money.
- **Paying.** Money is taken from the first member in marching order, then
  the next, and so on, never from a hireling (their purse is their pay). If
  the others together can't pay, nothing is paid.
- **Amounts in commands.** `2 silver`, `20 copper coins`, `one gold piece`,
  `5 sp`. An interaction with `with: money` takes an amount named in the
  command (`offer 2 silver`, `put 5 copper in brazier`); it does not run if
  the group can't pay ("You don't have that much"). Condition `amount: {gte:
  {sp: 2}}` (also `gt`, `lte`, `lt`) tests that amount; effect `pay: $with`
  pays it, `pay: {sp: 2}` pays a fixed sum.
- **Ability changes.** Effect `ability: {who: pcs, name: Luck, add: 1}`
  raises (or lowers) a score, kept within 3 to 18. `who: pcs` selects every
  living PC, standing or down.

```yaml
- verbs: [offer, give, put, leave, donate]
  with: money
  if: {all: [{amount: {gte: {sp: 2}}}, {not: {flag: knights_blessing}}]}
  do:
    - pay: $with
    - set_flag: knights_blessing
    - ability: {who: pcs, name: Luck, add: 1}
```

### 7.5 Magic swords

Every magic sword in DCC is intelligent: it has an alignment, an
Intelligence, a way to communicate, and may have banes, a special purpose and
powers. A sword is an object with a weapon rule, its `+n` as the `bonus`
rule, and a `sword` block. Scenario authors fix the values from the DCC
magic sword tables; the engine does not roll them.

```yaml
- id: delian_sword
  name: dark steel sword
  portable: true
  rules: {weapon: longsword, bonus: 1}
  sword:
    alignment: lawful              # lawful | neutral | chaotic
    intelligence: 8                # 1 to 20
    communication: empathy         # none | urges | empathy | speech | telepathy
    purpose:
      text: Slay the servants of chaos.
      against: {alignment: chaotic}      # and/or kinds: [...]
    banes:
      - {kinds: [demon], damage: 1d6}    # kinds and/or alignment
    powers: []                     # text for now; no engine effect yet
    misaligned: {damage: 1d4}      # harm to a wielder of another alignment
    voice:                         # what it communicates, and when
      taken: ...                   # a member of its alignment takes it up (once each)
      misaligned: ...              # a member of another alignment takes it up
      purpose: ...                 # a fight starts against its purpose's foes
      bane: ...                    # a fight starts against a bane (wins over purpose)
```

**Alignment.** Every group member has a DCC alignment (Lawful, Neutral,
Chaotic): rolled for random PCs, given or rolled for characters (5.5), and
shown in `status`. Holding a sword counts as wielding it until combat has an
equip step. **[A]**

- A member of the sword's alignment gets its `+n` to attack and damage and
  its bane dice (extra damage against a bane).
- A member of another alignment gets neither, and takes the `misaligned`
  damage each time they take the sword up (pick up, be handed it, or get it
  from an effect). **[A]**
- When the engine picks who carries a sword (`take` without a name,
  `give_item` without `to`), it picks a member of the sword's alignment
  first. **[A]**

**Communication.** The `voice` texts and the `sword_says` effect reach only
the member who carries the sword, in the sword's way: **[A]**

| `communication` | Shown as |
|---|---|
| `none` | nothing |
| `urges` | "Ana feels an urge from the dark steel sword: ..." |
| `empathy` | "Ana feels it through the dark steel sword: ..." |
| `speech` | The dark steel sword speaks: "..." (everyone hears) |
| `telepathy` | A voice in Ana's mind, from the dark steel sword: "..." |

Write each text to fit the mode: a short command for urges, a feeling for
empathy, the sword's own words for speech and telepathy. Nothing is shown
while nobody in the group carries the sword.

**Combat.** At the start of a fight, a carried sword reacts once: `voice.bane`
if any foe matches a bane, else `voice.purpose` if any matches the purpose.
Until round-based combat (plan step 3), the `+n` and bane dice are computed
by the engine but the `fight` placeholder does not roll them.

### 7.6 Legacy campaign

The game is persistent (user decision). The campaign is the game installed
on the computer: its rules are the game settings, and `znh play` continues
from the last save unless started with `--new-campaign`.

When no active member of the group stands, the game stops as before (the
scenario's `group_down` ending, if any, still shows), but the world is kept
as it is: scene states, flags, counters, defeated and living encounters,
revealed things and the clock. The player is asked (user decision):

- **y**: a new group of random 0-level PCs (the scenario's `party.pcs`,
  game settings applied) gathers at the scenario's start scene, and play
  goes on in the same world. `new group` is the command (it is journaled,
  so saves replay it).
- **n**: the game saves and quits. The next launch loads that save and asks
  the same question.

What happens to the fallen group **[A]**:

- Objects its members carried stay in the scene where it fell, for the next
  group to find. Starting gear is text only and is lost with its owner.
- Followers who fled go back to the scene where they were found and can be
  recruited again. Fallen hirelings and followers are gone.
- The new group arrives at once: no time passes, so the scenario's clock
  (deadlines, torches) carries on. Its names never repeat a fallen member's.

## 8. Modes and combat switching

The engine is always in `exploration` or `combat`.

- **Exploration:** each action costs time; 10 minutes is one turn. Random
  encounters, torches, timed events and trap re-arming advance per turn.
- **Combat:** round based (DCC: initiative, attacks, morale). Every fight
  costs a flat 10 minutes when it ends, whatever its number of rounds. That
  10 minutes includes searching the bodies, binding wounds and other
  after-fight actions.

Combat starts when:

1. an effect says `start_combat: {encounters: [e1], surprise: party | enemies | none}`;
2. an encounter's reaction comes out `hostile`, or a group member attacks;
3. a random table entry has `encounter:` and its reaction is hostile.

Combat ends with one of the outcomes in 6.2 and fires `combat_end`:

```yaml
- on: combat_end
  encounter: crypt_guard
  outcome: [victory, encounter_surrendered, pacified]
  do: [{reveal: crypt_lever}]
```

## 9. Example

```yaml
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
```

Player input that this supports: `look`, `x trapdoor`, `pull up hatch`, `d`,
`all attack rats`, `flee up`.

## 10. What to reuse from dcc_judge

| From dcc_judge | Use in znh |
|---|---|
| `data/tables/*.yaml` (weapons, armour, gear, occupations, augurs, crit, fumble, reaction, materials, character) | Copy as-is; load with serde |
| Adventure YAML shape (scenes, transitions, objects, groups, creatures, traps, encounters) | Base of this format; `groups` renamed `encounters`, encounter tables renamed `random_tables`, traps expressed as triggers |
| Dice: `NdS±M` parser, DCC dice chain, step-die, seedable RNG | Port to Rust; seeded RNG for tests |
| Save = immutable scenario + ordered changes | Same model; serde to JSON |
| Rules: ability modifiers, occupation checks, 2d6 reaction and morale, encounter level, light and vision, 0 HP recovery, crits and fumbles | Port the logic |
| Character generation | Port for PCs, hirelings and followers |
| Parser verb patterns | Reuse the verb list and synonyms; rewrite as a tokenizer plus grammar with phrasal verbs |
| Effect op vocabulary and loader strictness | Basis of section 6.4 |

## 11. Open questions

None open. Settled in v0.1: the three-way perception text stays; hirelings
have no loyalty score and never check morale; followers check 2d6 morale
(7.1), stay out of combat unless an encounter targets them, and can be caught
by traps; every fight costs a flat 10 minutes; code and spec live in
`formix/znh`. Settled after v0.1: carrying and handing items over (7.2): slots
equal to Strength, overload up to double with double time and -1d, only
followers can be porters, hirelings keep what they are given as pay. Magic
swords (7.5): every one is intelligent, with fixed DCC stats; "loyal" for the
Delian sword means its Lawful alignment (user decision).
