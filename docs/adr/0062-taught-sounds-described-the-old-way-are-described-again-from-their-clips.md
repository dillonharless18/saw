# 62. Taught sounds described the old way are described again from their clips

## Context

Beatbox 06 changed how the hit finder describes a hit: decay is read off the
5 ms level, not the 24 ms one, and a hit the next one cuts off has its decay
drawn out. A short sound's decay changes most: the user's kept kick read 0.06 s
the old way and 0.018 s now, more apart (in octaves) than the 1.6 that counts
as the same sound. Sounds taught before the change keep their old descriptions
in `taught-sounds.json`, so every new hit, described the new way, would match
them badly and the user's own sounds would go unclear.

## Decision

- The taught sounds file goes to version 2: a file written now holds sounds
  described the new way. A version 1 file holds sounds described the old way.
- Reading a version 1 file, SAW describes each sound again from its kept
  clips, each clip alone in silence, its first hit (`taught_sounds_in`). A
  sound whose clips give no hit (an empty clip) keeps its examples as kept.
  Ids, pads and the next id are unchanged.
- The file is not rewritten on reading; the next change to the taught sounds
  writes version 2 with the new descriptions.
- Any later change to how a hit is described bumps the version the same way.

## Consequences

- A user's taught sounds keep matching their hits across the change, with
  nothing to do.
- An older SAW cannot read a file a newer one has written (ADR 61), so after
  the first change made in this version, going back means teaching again.
- Reading a version 1 file costs a hit search over every clip, each time it is
  read, until something is changed.
