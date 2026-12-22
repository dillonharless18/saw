# 92. The owed buffer grows with the instruments played through

## Context

ADR 71 gave the frames plugin instruments owe the run one buffer,
allocated with the engine, with room for eight instruments' runs. Past
eight plugin instruments it filled before the callback's end and ended
the engine's run there, so a 512-frame callback became several engine
runs, each a round trip to every plugin effect's helper (bug 292).
In-process, 20 instruments with notes on different frames asked an
effect on another track 80 times in 40 callbacks. Room for all 64
instruments in every engine would hold about 3 MiB, offline renders
included.

## Decision

- **The engine's handle counts the tracks it has played through an
  instrument** (`play_through` adds one, `play_built_in` takes it out).
  When the count passes the room the owed buffer has, it allocates a
  buffer with room for that many instruments' runs, at most 64, and
  sends it ahead of the instrument (`Command::RoomForTheOwed`).
- **The audio thread keeps the larger buffer**, moving across any debts
  the old one holds, and hands the other back to be freed off the audio
  thread, as it hands back instruments and chains. Moving them needs no
  allocation: the kept buffer is the larger.
- **The room starts at eight runs and only grows.** An engine with few
  instruments allocates what it did; one that once had many keeps the
  room until it goes.

## Consequences

- Up to 64 plugin instruments, a callback without a loop wrap is one
  engine run: each plugin effect is asked once a callback.
- The handle may count a track that is gone without `play_built_in`;
  that only gives the buffer more room than it needs, never more than
  64 runs.
- ADR 71's last decision and the bug-292 note in ADR 73's consequences
  are amended by this ADR.
