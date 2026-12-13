# znh

zork + nethack: a text, scene-based scenario interpreter in Rust. The player
leads a party of four PCs, two hirelings and any number of followers through
scenarios written in YAML, using a modified Dungeon Crawl Classics ruleset
(exploration turns of 10 minutes, round-based combat) and a classic parser.

- `specs/scenario-format.md`: the scenario format (draft v0).
- `scenarios/delian_tomb/`: first test scenario, adapted from the structure of
  Matt Colville's "The Delian Tomb". See its `flow.md`, `map.md` and `NOTES.md`.

Status: design. No engine code yet.
