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
  buffer with room for the next power of two of instruments' runs (16,
  32, then 64, so at most three buffers an engine) and sends it ahead of
  the instrument (`Command::RoomForTheOwed`).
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
- If the command queue is full, the room is not sent and the handle
  does not count it as given; the next instrument played through tries
  again. The same full queue can drop a `PlayBuiltIn`, so the handle
  stops counting an instrument the audio thread still plays. Either way
  the room can fall short, and the run is cut as before, never lost.
- A debt is 104 bytes, so room for 64 instruments' runs is about
  3.3 MiB, made only in an engine given more than 32 instruments.
- ADR 71's last decision and the bug-292 note in ADR 73's consequences
  are amended by this ADR.

Amended by ADR 93: the command queue no longer refuses anything, so the
room and a `PlayBuiltIn` are always handed over, in order.
