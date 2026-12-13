# Maps

Reference maps for authors. They were used to translate the adventure into
the scene flow (`flow.md`) and to validate it: every room is a scene and every
doorway is a transition. The engine does not read this file. Scale for the tomb: one character is about 2 feet.

## Region

```
                     N
                     ^
              .-----------.         ;;;;;;;;;;;;;
             /  GALLOWS    \  10min ; BARROW    ;  thorn, dead scrub, kindling
            |   KNOLL  [D]  |-------; SLOPES    ;  opens after entering the tomb
             \  o  o   o   /        ;;;;;;;;;;;;;
              '-----+-----'         fire + patrol (3); [D] = tomb door;
                                    o = fallen standing stones
                    |  30 min
          ,,,,,,,,,,|,,,,,,,,,,
          ,  BIRCH  |  WOOD   ,     random encounters (default table)
          ,,,,,,,,,,|,,,,,,,,,,     tracks fork: tracker or INT 10
                    |  60 min
      +-------+  +--+--------------------+
      | THE   |==|  ASHFORD GREEN  (*)   |   (*) = bonfire
      | HEARTH|  |   Pellow barn  [B]    |   start, 20:00, raid
      +-------+  +-----------------------+
```

## The tomb under Gallows Knoll

```
                                N
                                ^
   +-------------------------------+
   |  4  TOMB OF THE DELIAN KNIGHTS|
   |                               |
   |   [c]     .-----------.   [c] |      [c] = plain sarcophagus (4)
   |           | GREAT     |       |      skeleton knights rise if
   |   [c]     | SARCOPH.  |   [c] |      disturbed without the oath
   |           '-----------'       |
   +--------------[S]--------------+
                  [S]  secret slab behind the statue
   +--------------[S]--------------+      (oath, or pick lock DC 15)
   |             (KNIGHT)          |
   |          ===========          |      dais: "To keep it, you must
   |  3  CHAMBER OF THE WATCHER    |      first give it to me."
   |                               |
   |   Grusk (bugbear)      #cage# |      Pip in the cage
   |                               +-------------+
   |                               .      T      |   2  NARROW PASSAGE
   +-------------------------------+-------+     |   T = loose flagstone,
                                           |     |   scything blade
                                           |     |   (DC 12 find, Ag 12
                                           |     |    save, 1d8)
                            +--------------+  .  +--------------+
                            |      oath carved over this door   |
                            |                                   |
                            |  1  HALL OF OFFERINGS             |
                            |          ( brazier )              |
                            |   goblin warband (5), bedrolls    |
                            |                                   |
                            +--------------+  ^  +--------------+
                                           | | |  stair up to
                                           |   |  Gallows Knoll
```
