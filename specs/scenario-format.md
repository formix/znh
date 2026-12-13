# znh scenario format, v0 draft

Status: draft for review, step 1 of the plan. Nothing here is implemented yet.
Items marked **[A]** are proposals that need your yes or no.

## 1. Starting point

dcc_judge already has a working adventure format
(`adventures/elders_secret/adventure.yaml`): YAML, scenes as graph nodes,
transitions as links, objects with named rules and authored interactions,
creatures and groups, traps, encounter tables, and saves stored as changes on
top of an immutable adventure. znh keeps that shape so its content can be
ported almost line for line.

The big difference is that znh has **no LLM Judge**. In dcc_judge, anything the
parser does not understand goes to the model. In znh, everything the player can
do must be resolvable from the scenario data plus built-in verbs. So the format
adds three things dcc_judge leaves to the model:

1. **Vocabulary** on every noun-like element (nouns, adjectives), so a classic
   parser can resolve `take the rusty key` without guessing.
2. **General triggers** (event + conditions + effects), replacing the Judge's
   case-by-case rulings.
3. **Party roles**: 4 PCs, 2 hirelings and any number of followers, with
   followers' capacities usable in conditions.

## 2. File layout

One scenario is one directory. YAML, UTF-8.

```
scenarios/<id>/
  scenario.yaml        # header, party rules, start, globals
  scenes/*.yaml        # optional split: scenes, transitions, objects
  creatures.yaml       # optional split: creatures, groups, encounter tables
```

The loader merges all files; a single `scenario.yaml` is also valid. Shared
rule tables (weapons, armour, crit, fumble, occupations, reaction...) are not
part of a scenario: they live in `data/tables/` and are taken from dcc_judge
as-is.

## 3. Top level

| Key | Required | Meaning |
|---|---|---|
| `id`, `title`, `version` | yes | Identity. `version` is the format version (`0`). |
| `start` | yes | `{scene: <id>, time: "08:00", light: lit}` |
| `party` | no | Party constraints and pre-made characters (section 7) |
| `flags`, `counters` | no | Initial named values; counters may have `thresholds` |
| `vocabulary` | no | Scenario-wide synonyms (`{lantern: [lamp]}`) |
| `scenes`, `transitions` | yes | The map |
| `objects` | no | Objects not placed in a scene yet (spawned by effects) |
| `creatures`, `groups`, `npcs` | no | Statistics, groups, talking characters |
| `encounters` | no | Default random encounter table |
| `triggers` | no | Global triggers (section 6) |
| `endings` | no | Win/loss outcomes, each a trigger with `ending: true` |

## 4. Text

Every text field accepts either a string or the dcc_judge perception map
`{light, infravision, touch}`. A string is used for all three. **[A]** Keeping
the map means darkness and infravision work as in dcc_judge with no new design.

`{flag.name}`, `{counter.name}` and `{pc.leader}` are substituted at render
time.

## 5. Map elements

### 5.1 Scene

```yaml
- id: crypt
  name: Flooded Crypt
  lit: false
  safe: false              # safe scenes: no random encounters, no fights
  encounters: default      # default | none | <table id>
  front_rank: 2            # combat frontage, default 2
  first_visit: "Read once, on first entry."
  description: "Permanent description."
  states:                  # optional named states that swap description
    flooded: {description: "Black water to the knee."}
  objects: [...]
  groups: [{group: bone_rats}]
  triggers: [...]          # local triggers, active only while here
```

### 5.2 Transition (exit)

Same as dcc_judge, plus a `direction` and `words` for the parser.

```yaml
- id: crypt_stair
  from: hall
  to: crypt
  minutes: 10              # exploration cost, default 10 (one turn)
  one_way: false
  barrier: crypt_door      # an object; its state gates passage
  hidden: {find: hall_wall, dc: 12, passive: {races: [Elf], dc: 15}}
  requires: {capacity: climbing}   # optional condition (section 6.2)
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
  hidden: {find: altar, dc: 10}    # revealed by searching the altar
  rules: {key: true}               # named engine rules, as in dcc_judge
  state: {}                        # initial state values
  description: "A rusty iron key."
  interactions:                    # authored verbs beyond the built-ins
    - verbs: [turn, twist]
      with: crypt_door             # optional second noun ("turn key in door")
      if: {state: {crypt_door.locked: true}}
      minutes: 0
      text: "The lock grinds open."
      do:
        - {set_state: {crypt_door.locked: false}}
```

Built-in verbs (take, drop, open, close, unlock, light, search, break,
force, attack, give, equip...) work on any object whose rules allow them.
`interactions` only add or override.

### 5.4 Creatures, groups, NPCs

`creatures` and `groups` are dcc_judge's (hp, ac, attack, damage, morale,
morale_fail, kinds, loot; groups with members, chief, attitude). Additions:

```yaml
npcs:
  - id: old_maud
    group: maud_group            # body and stats come from the group member
    topics:                      # "ask maud about the key"
      key:  {text: "\"The priest has the other one.\"", do: [{set_flag: knows_priest}]}
      _default: {text: "She shrugs."}
    recruit: {as: follower, if: {flag: maud_freed}}   # or as: hireling
```

## 6. Triggers and effects

### 6.1 Shape

```yaml
- id: door_slams
  on: enter                      # event
  scene: crypt                   # optional filter
  if: {not: {flag: crypt_sealed}}
  once: true
  do:
    - message: "The door slams shut behind you."
    - set_flag: crypt_sealed
    - set_state: {crypt_door.locked: true}
```

### 6.2 Events (`on`)

`enter`, `leave`, `turn` (each exploration turn), `round` (each combat round),
`take`, `drop`, `use` (an interaction id), `talk` (topic), `flag` (a flag
changes), `counter` (a threshold is crossed), `time` (`at:` a game time or
`after:` minutes since an event), `combat_start`, `combat_end`
(`outcome: victory | fled | surrendered | party_down`), `hp_zero`.

### 6.3 Conditions (`if`)

A map; several keys mean AND. `all`, `any` and `not` combine.

`flag`, `counter: {name: {gte: 3}}`, `state: {obj.key: value}`,
`has_item` (anyone in the party), `in_scene`, `visited`, `light` (lit/dark),
`mode` (exploration/combat), `capacity` (someone in the party, followers
included, has it), `party_size: {gte: n}`, `chance: 0.25`,
`check: {ability: Strength, dc: 12, who: best | leader | each}`.

### 6.4 Effects (`do`)

dcc_judge's world ops, renamed to one-key form, plus a few new ones:

| Effect | Meaning |
|---|---|
| `message` | Print text |
| `set_flag`, `clear_flag`, `add: {counter: n}` | Named values |
| `set_state`, `set_description`, `set_scene_state` | Change an object or scene |
| `reveal`, `hide` | Hidden object or exit |
| `spawn`, `remove`, `move_item`, `give_item` | Item locations |
| `damage: {who, dice, check}`, `heal`, `condition` | Party harm and help |
| `douse`, `soak`, `loud` | Light and noise (as dcc_judge) |
| `move_party: scene` | Teleport, chute, fall |
| `advance: minutes` | Spend time |
| `start_combat` | Switch to combat (section 8) |
| `set_attitude: {group, attitude}` | Reaction change |
| `recruit: npc`, `dismiss: npc` | Hireling or follower joins or leaves |
| `schedule: {after: minutes, do: [...]}` | Timed event; runs while the party is away |
| `end: ending_id` | Game over or victory |

Unknown keys are load errors, as in dcc_judge.

## 7. Party

```yaml
party:
  pcs: {count: 4, level: 0, generate: random}     # or a list of pre-mades
  hirelings: {max: 2}
  followers: {max: null}                         # unlimited
  capacities:                                    # scenario adds to the base list
    rope_bearer: "Carries rope; enables climbing transitions."
```

| Role | Slots | Controlled | Rules |
|---|---|---|---|
| PC | 4 | Fully, by order | Full DCC character |
| Hireling | 2 | By order; may refuse | Full character sheet, plus `loyalty` (2d6 score, checked like morale on danger) **[A]** |
| Follower | unlimited | Not individually | Level 0, 1d4 hp, no attacks by default; each has one or more `capacities` |

Capacities are the point of followers. A follower with `torchbearer` holds
the light so no PC needs a free hand; `porter` adds carry slots; `climbing`
satisfies `requires: {capacity: climbing}`. In combat, followers stay in the
rear and are random targets only when the front rank breaks **[A]**.

## 8. Modes and combat switching

The engine is always in `exploration` or `combat`.

- **Exploration:** each action costs time; 10 minutes is one turn. Random
  encounters, torches and timed events advance per turn.
- **Combat:** round based (DCC: initiative, attacks, morale). The fight costs
  10 minutes in total when it ends, as in dcc_judge.

Combat starts when:

1. an effect says `start_combat: {groups: [g1], surprise: party | enemies | none}`;
2. a group's reaction comes out `hostile`, or a party member attacks;
3. a random encounter entry has `group:` and its reaction is hostile.

Combat ends on victory, flight, enemy surrender or party down. Each fires
`combat_end` with the outcome, so scenarios react without special syntax:

```yaml
- on: combat_end
  if: {group_defeated: crypt_guard}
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
  bone_rat: {name: bone rat, hp: 2, ac: 9, attack: 0, damage: 1d3, morale: 5, kinds: [vermin]}
groups:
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
          - verbs: [open, lift]
            if: {check: {ability: Strength, dc: 10, who: best}}
            text: You heave it open. Cold air rises.
            do: [{set_state: {trapdoor.open: true}}, {loud: true}]
  - id: crypt
    name: Flooded Crypt
    lit: false
    description: Black water to the knee. Something gnaws in the dark.
    groups: [{group: rats}]
    triggers:
      - on: enter
        once: true
        do: [{start_combat: {groups: [rats], surprise: none}}]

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
    if: {group_defeated: rats}
    do: [{message: The crypt is quiet. The bell is yours.}, {end: rats_cleared}]
```

Player input that this supports: `look`, `x trapdoor`, `open hatch`, `d`,
`all attack rats`, `flee up`.

## 10. What to reuse from dcc_judge

| From dcc_judge | Use in znh |
|---|---|
| `data/tables/*.yaml` (weapons, armour, gear, occupations, augurs, crit, fumble, reaction, materials, character) | Copy as-is; load with serde |
| Adventure YAML shape (scenes, transitions, objects, groups, creatures, traps, encounters) | Base of this format |
| Dice: `NdS±M` parser, DCC dice chain, step-die, seedable RNG (`engine/dice.py`, `services/dice_service.py`) | Port to Rust (about 60 lines); seeded RNG for tests |
| Save = immutable scenario + ordered changes (`engine/state.py`, `world.py`) | Same model; serde to JSON |
| Rules: ability modifiers (Table 1-1), occupation d20/d10 checks, 2d6 reaction and morale, encounter level, light and vision table, 0 HP body recovery, crits and fumbles (`engine/rules.py`, `combat.py`) | Port the logic; design.md sections 6, 9 to 11 are the spec |
| Character generation (`engine/character.py`) | Port for PCs, hirelings and followers |
| Parser verb patterns (`engine/parser.py`) | Reuse the verb list and synonyms; rewrite as a tokenizer plus grammar, not regexes |
| Effect op vocabulary and loader strictness | Basis of section 6.4 |

Not reused: the MCP server, the LLM Judge, the proposal/`act` protocol and
the Judge's invented furnishings.

## 11. Open questions

1. Keep the three-way `{light, infravision, touch}` text, or start with
   plain strings and add darkness later?
2. Hirelings: loyalty as a 2d6 morale-style score, or something from your
   modified DCC rules?
3. Should followers ever fight or die in combat, or only in traps and events?
4. Fight cost: keep dcc_judge's flat 10 minutes per combat?
5. Where should the spec and the code live: a new `formix/znh` repo?
