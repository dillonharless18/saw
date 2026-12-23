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
- **Points are in rising tick order, and a moment holds at most two,** an
  instant jump (automation-editing ticket 01, 2026-12-12; this replaces
  "one per tick"). A point needs no id: it is named by its tick and, at a
  jump, which of the two it is (`Which::First` or `Second`; a lone point is
  the first). Adding where one point stands makes the second; a third is
  refused. A point moved onto a lone point lands on the side it came from,
  so points never pass each other at a moment. A point can also be moved
  onto another (`CurveEdit::MoveOnto`): it takes that point's place and
  the other goes, in one edit, as a lane does when a dragged dot is
  dropped onto its neighbour's (automation-editing ticket 02).
- **The value at a tick is a pure function of the curve,**
  `Curve::value_at`: none with no points, so the setting itself applies;
  the first point's value before it, the last's after it, and a ramp
  between neighbours, straight unless the earlier point bends it. At a jump the curve holds the first point's
  value up to the moment and **the second point's value is heard at the
  moment itself**. The engine reads its frame curve the same way, and its
  strips glide each level change over 10 ms, so a jump is heard as fast as
  a level can change without a click.
- **Edits are one command, `EditCurve { of, edit }`,** where `CurveEdit` is
  add, move, move with bend, move onto, delete, move several, delete several,
  bend, clear, write or restore (move, move with bend, move onto, delete and the two for several name their
  points by tick and `Which`), and `Curve::edited` is the pure function that
  makes the new curve. Several points move by the same ticks and value; one
  that reaches a moment held by a point that stays arrives on the side it
  came from (automation-editing ticket 04). The page may send every edit but
  restore: a whole curve from the page could write over a change it had not
  seen yet, while an edit that names points it saw is refused if they are
  gone. Each edit's inverse restores the
  whole curve as it was, so undo of a move that re-orders points is exact
  without working out where each point went. Curves are small, so this
  costs the history little.
- **A ramp can bend** (automation-editing ticket 05, 2026-12-13): a
  point's `bend`, from -1 to 1 and 0 straight, shapes the ramp leaving it,
  so a ramp needs no identity of its own, a moved point takes its bend
  along, and an added point is straight. `CurveEdit::Bend` names the point;
  a point with no ramp after it (the last, or the first of a jump) is
  refused. The shape is a power curve, `t^p` or `1-(1-t)^p` with
  `p = 2^(3|bend|)`, chosen so a positive bend bows above the straight
  line whichever way the ramp runs; bend 0 is exactly the straight line.
  One function, `ramp_value`, gives the value for the core and the engine;
  the page computes the same formula to draw it. After every edit a point
  with no ramp leaving it is made straight, so a write or a
  `CurveEdit::MoveWithBend` (a move that sets the point's bend, which SAW's
  assistant sends for `change_point`, ticket 09) can't leave a bend that
  shapes nothing. The assistant's layer runs its edit through
  `Curve::edited` first and refuses, in words, a bend that would be lost
  that way, and refuses one outside -100 to 100 percent rather than holding
  it at the edge, since its card would otherwise say a bend that isn't so.
- **A value past its setting's range is held at the edge,** as a drag past
  a lane's top lands at the top. A value that is not a number, a tick past
  the furthest a project reaches, a third point at one moment, a point
  that isn't there, and a curve of more than 10,000 points are refused.
- **Curve edits are always undo steps** and leave the notes alone, so an
  open proposal stays open through them. This differs from a plain mix
  setting, which the mixer may keep outside undo.
- **The file keeps each curve as a list of `{ tick, value }`,** left out
  while empty, under file version 6 (ADR 4). Opening refuses a curve whose
  points go back in time, hold three at one tick, lie out of range or out
  of reach. A jump is saved as two entries with the same tick, in order,
  so the file version did not change for it. A bend is saved as a `bend`
  field, left out when straight, so files from before open with straight
  ramps; a bend past -1 to 1 in a file is refused, while one sent in an
  edit is held at the edge as a value is.

## Consequences

- The engine gets each curve as an ordered list it can search without
  allocating, and a value it can turn into a level, pan or send as the
  setting's own slider does.
- A curve's identity is its setting, so a lane, a tool and the engine all
  name a curve the same way.
- Clip-attached automation, ramp shapes other than the bend's power curve, and
  recorded automation are not in this model; each would add to it.

## Update, mixer 56

- **A curve can drive one knob of one effect,**
  `Automated::Control { strip, effect, control }`: the strip the effect is
  on, its slot's id (`EffectSlotId`) and the knob's id (`ControlId`, the id
  `plugin_controls` gives each knob, the same for SAW's own effects and for
  plugins). The core does not check that the effect has that knob: only a
  running plugin knows its knobs, so the lane and SAW's assistant check
  before they send.
- **Its range is 0 to 1: the knob's position from its least to its most,**
  along the knob as it is drawn (so evenly through the octaves on a log
  knob), as a volume curve keeps the fader's position. So the core needs no
  plugin to know a curve's range, a missing plugin's curves open and save
  unchanged, and a plugin update that moves a knob's ends keeps the curve's
  shape. The engine, the lane and the assistant turn positions into the
  knob's units.
- **Every effect has a slot with an id that never changes,** drawn from the
  project's shared id counter (as tracks, buses and clips are), so no two
  slots share one and none is given again while the project lives. The
  knob curves live in the slot (`EffectSlot.curves`), beside the strip's
  effects and on-switches by place. So moving an effect, in its chain or to
  another strip, takes its curves; removing it takes them in the same undo
  step and undo brings both back; a duplicated track's effects get new
  slots holding copies of the curves.
- **Switching an effect to another plugin** is `Command::ReplaceEffect`: the
  slot keeps its id and on-switch, its curves go in the same undo step, and
  `Session::replace_effect` returns the curves that went, for the card. A
  plugin that is merely missing keeps its curves.
- **Saved under file version 19:** each effect saves its `slot` and its
  `curves` (`[{ control, points }]`, left out when there are none). A file
  from before gets slot ids when it is opened, from its counter in the
  order of its tracks, buses and the master. A slot id that another slot,
  track, bus or clip holds, or that the counter has not given out yet, is
  refused, as is a knob with two curves.

