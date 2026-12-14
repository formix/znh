# znh

zork + nethack: a text, scene-based scenario interpreter in Rust. The player
leads a party of four PCs, two hirelings and any number of followers through
scenarios written in YAML, using a modified Dungeon Crawl Classics ruleset
(exploration turns of 10 minutes, round-based combat) and a classic parser.

- `specs/scenario-format.md`: the scenario format (v0.1).
- `scenarios/delian_tomb/`: first test scenario, adapted from the structure of
  Matt Colville's "The Delian Tomb". See its `flow.md`, `map.md` and `NOTES.md`.
- `data/tables/`: shared DCC rule tables, copied as-is from formix/dcc_judge.

## Running

```
cargo run -- check scenarios/delian_tomb        # load and validate
cargo run -- play scenarios/delian_tomb         # continue the campaign, or a new game
cargo run -- play scenarios/delian_tomb --new-campaign --seed 7
cargo run -- play scenarios/delian_tomb --load delian_tomb.save.json
cargo test
```

In the game: `help`, `look`, `x statue`, `n`/`go north`, `take torches`,
`search floor`, `ask odda about pip`, `recruit brannoc`, `order brannoc first`,
`put out the burning barn`, `sneak past the goblins`, `swear oath`, `status [member or number]`,
`sheet`, `inventory`, `wait 30`, `time`, `save [file]`, `load <file>`, `exit`.

**Game settings.** The campaign rules live in one settings file on the
computer, not in scenarios: `--settings FILE`, else `$ZNH_SETTINGS`, else
`%APPDATA%\znh\settings.yaml` (Windows) or `~/.config/znh/settings.yaml`.
The first run writes it with the defaults:

```yaml
# A new 0-level PC whose six ability modifiers add up to less than this
# rerolls all six (3d6 in order). House rule, not DCC. From -18 (off) to 5.
min_total_modifier: 0
```

A save keeps the settings its game started with, so loading it replays the
same PCs even after the file changes.

`exit` (or `quit`) asks `Save and exit? (y/n)`; yes saves and leaves. Ctrl+C
(and Ctrl+D / Ctrl+Z at the prompt) saves and leaves without asking. The game
is saved to the file last loaded or saved, otherwise `<scenario id>.save.json`
(e.g. `delian_tomb.save.json`) in the current directory, and the full path is
printed with the command to resume it.

**Legacy campaign.** The game is persistent: `play` picks up the campaign's
last save of that scenario (the file last saved or loaded, remembered in
`last_save.txt` beside the settings file). `--new-campaign` starts over
instead; its first save overwrites the default save file. `--load FILE`
picks a save explicitly. `--seed` only applies to a new game.

When the whole group falls, the world stays as it is and the game asks
`Roll a new group now? (y = new group, n = save and quit)`. A new group of
0-level PCs gathers at the start and finds the world as the last one left
it (spec 7.6).

## Status: interpreter core draft (plan step 2)

Done:

- **Loader** (`src/scenario/`): merges every YAML file of a scenario
  directory (YAML 1.2: `on:` stays a key), typed model with unknown keys
  rejected, cross-reference validation (scenes, objects, encounters, NPCs,
  triggers, endings, dice, abilities, `who` values, capacities, specials).
  Errors say where: `scenes[0].objects[0].interactions[0].do[0]: unknown
  variant set_sate`.
- **Dice** (`src/dice.rs`): `NdS±M`, `d%`, DCC dice chain, seeded SplitMix64
  RNG. **Tables** (`src/tables.rs`): Table 1-1 modifiers, Table 1-2 birth
  augurs, Table 3-4 starting equipment, races, occupations, names, 2d6
  reaction, embedded from `data/tables/`.
- **Group** (`src/party.rs`): random 0-level PCs with the full DCC sheet
  (race, occupation, 3d6, birth augur and lucky roll, hp, AC, saves,
  initiative, speed, languages, d24 equipment, 5d12 cp; spec 7.0), hirelings and followers from scenario sheets, race traits
  (`small`, `light`), marching order.
- **Parser** (`src/parser.rs`): built-in verbs and synonyms, phrasal verbs
  contiguous or split (`put the barn out`), authored verbs from the
  scenario, directions, prepositions (`ask odda about pip`, `put coin in
  brazier`). Nouns resolve with nouns/adjectives, the scenario vocabulary and
  plurals.
- **Engine** (`src/engine/`): exploration time in minutes and 10-minute turns,
  authored interactions (`if`/`else`, "You fail.", invisible fallback to
  built-ins, `with`), triggers (all events of spec 6.2, filters,
  `triggered_by`, `once`, `rearm` rounds/minutes/manual, `disable`), every
  effect of spec 6.4, conditions of 6.3 including checks, `who` selectors,
  traps catching followers, perception text (light / infravision / touch),
  hidden things found by search or passive racial perception, random
  encounters, 2d6 reactions, follower morale (spec 7.1), NPC topics and
  recruiting, endings.
- **Saves**: the scenario id, the seed and the journal of commands. Loading
  replays the journal on the unchanged scenario.

Placeholder until step 3 (round-based combat): when a fight starts, `fight`
wins it outright (creatures die, loot drops, `combat_end` fires with
`victory`, 10 minutes pass). `flee [direction]`, `parley` (reaction roll) and
`surrender` end it with the matching outcome.

Engine choices not in the spec, marked **[A]** in the code: random encounters
are checked at 1 in 6 per turn unless the table sets `chance`, and noise
(`loud`) doubles that for one turn; searching rolls d20 in light, d16 by
infravision and d10 by touch, plus Personality; interactions cost 1 minute
unless they say otherwise; a `rearm: {rounds: n}` trap waits one turn outside
combat; the group carries one shared pack.
