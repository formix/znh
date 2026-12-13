# Scene flow

Scenes are boxes, transitions are solid arrows, labelled with what gates them.
Dotted arrows are events that change the story without moving the party.
Endings are rounded.

```mermaid
flowchart TD
    START([Start: Midsummer night, 20:00]) --> GREEN

    subgraph ACT1[Act 1: Ashford]
        GREEN["Ashford Green<br/>combat: goblin raiders"]
        HEARTH["The Hearth (safe)<br/>talk: Reeve Odda<br/>recruit: Brannoc, Wenna, Tam, Hobb"]
        GREEN <-->|west / east| HEARTH
        GREEN -.->|douse barn| HOBB[/"Hobb can be recruited"/]
    end

    subgraph ACT2[Act 2: The night trail]
        WOOD["Birch Wood<br/>random encounters<br/>tracker or INT 10, else +60 min<br/>gather kindling"]
        KNOLL["Gallows Knoll<br/>goblin patrol at the fire<br/>(returns every 4 h if it fled)"]
        WOOD <-->|north, 30 min| KNOLL
    end

    subgraph EXT[Tomb exterior: opens once the group has entered the tomb]
        SLOPES["Barrow Slopes<br/>random encounters<br/>gather kindling"]
    end

    subgraph ACT3[Act 3: The tomb]
        HALL["Hall of Offerings<br/>combat: warband (5 goblins)<br/>brazier offering"]
        PASS["Narrow Passage<br/>trap: scything blade"]
        WATCH["Chamber of the Watcher<br/>boss: Grusk the bugbear<br/>free Pip from the cage"]
        VAULT["Tomb of the Delian Knights<br/>dark steel sword<br/>optional: 4 Delian dead"]
        HALL <-->|north| PASS
        PASS <-->|west| WATCH
        WATCH <-->|"hidden slab<br/>oath or pick lock"| VAULT
    end

    GREEN -->|"north, 60 min<br/>after the raid"| WOOD
    KNOLL -->|"down the stair<br/>patrol beaten or snuck past"| HALL
    KNOLL <-->|"east, 10 min<br/>after entering the Hall"| SLOPES

    KNOLL -.->|"patrol not defeated"| AMBUSH[/"move_encounter: patrol joins<br/>the boss fight from behind"/]
    AMBUSH -.-> WATCH

    WOOD -.->|"kindling"| FIRE
    SLOPES -.->|"kindling"| FIRE[/"Brazier lit: hall lit,<br/>oath carving revealed, read oath"/]
    FIRE -.-> HALL
    FIRE -.->|"knows the oath"| WATCH

    WATCH -.->|"oath sworn"| PEACE[/"Dead salute, no fight"/]
    WATCH -.->|"lock picked"| RISE[/"Dead rise when disturbed"/]
    PEACE -.-> VAULT
    RISE -.-> VAULT

    GREEN ==>|"Pip freed + sword"| E1([Ending: Pip home, with the sword])
    GREEN ==>|"Pip freed"| E2([Ending: Pip home])
    T6{{"06:00 and Pip not freed"}} ==> E3([Ending: Too late])
    PD{{"every PC and hireling down in any fight"}} ==> E4([Ending: Group lost])
```
