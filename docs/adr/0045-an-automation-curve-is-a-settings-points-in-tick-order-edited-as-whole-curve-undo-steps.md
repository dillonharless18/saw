# 45. An automation curve is a setting's points in tick order, and each edit is an undo step of the whole curve

## Context

The automation plan (`local_documentation/automation/plan.md`, defaults 1
to 5) lets a track's volume, pan and reverb send, and the master volume,
change over the song. Curves belong to the track, not its clips; a curve
is points joined by straight ramps, flat outside them; points are drawn
by hand first; editing them is undoable and works with proposals as other
edits do. The engine (tickets 02 and 03) reads curves on the audio thread,
the lanes (05) drag points, and Claude (06) writes and clears curves.

## Decision

- **One curve per setting,** named by `Automated`: `Volume(track)`,
  `Pan(track)`, `ReverbSend(track)` or `MasterVolume`. A track holds its
  three in `TrackAutomation`; the project holds the master's. Removing a
  track removes its curves and undo brings them back; duplicating a track
  copies them, as it copies the rest of its mix.
- **A point is a tick and a value,** the value in the setting's own units
  and range: the fader's position from 0 to 1 for volume (as
  `Track.volume`, not the level heard), -100 to 100 for pan, 0 to 100 for
  a send and for the master volume. Values are `f32`, not rounded, since a
  ramp passes through fractions anyway.
- **Points are in strictly rising tick order, one per tick,** so a point is
  named by its tick and needs no id. A sudden change is two points a tick
  apart.
- **The value at a tick is a pure function of the curve,**
  `Curve::value_at`: none with no points, so the setting itself applies;
  the first point's value before it, the last's after it, and a straight
  line between neighbours.
- **Edits are one command, `EditCurve { of, edit }`,** where `CurveEdit` is
  add, move, delete, clear or restore, and `Curve::edited` is the pure
  function that makes the new curve. Each edit's inverse restores the
  whole curve as it was, so undo of a move that re-orders points is exact
  without working out where each point went. Curves are small, so this
  costs the history little.
- **A value past its setting's range is held at the edge,** as a drag past
  a lane's top lands at the top. A value that is not a number, a tick past
  the furthest a project reaches, a point where one already is, a point
  that isn't there, and a curve of more than 10,000 points are refused.
- **Curve edits are always undo steps** and leave the notes alone, so an
  open proposal stays open through them. This differs from a plain mix
  setting, which the mixer may keep outside undo.
- **The file keeps each curve as a list of `{ tick, value }`,** left out
  while empty, under file version 6 (ADR 4). Opening refuses a curve whose
  points are out of order, share a tick, lie out of range or out of reach.

## Consequences

- The engine gets each curve as an ordered list it can search without
  allocating, and a value it can turn into a level, pan or send as the
  setting's own slider does.
- A curve's identity is its setting, so a lane, a tool and the engine all
  name a curve the same way.
- Clip-attached automation, curve shapes other than straight ramps, and
  recorded automation are not in this model; each would add to it.
