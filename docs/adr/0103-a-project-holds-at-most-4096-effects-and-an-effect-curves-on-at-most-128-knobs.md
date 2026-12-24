# 103. A project holds at most 4,096 effects, and an effect curves on at most 128 of its knobs

## Context

A project held at most 1000 tracks and 64 buses, and a curve at most
10,000 points, but nothing bounded how many effects a project held or
how many knobs of one effect had a curve. What opening a song costs, in
memory and in work on the audio thread, grows with both: each of SAW's
own effects starts inside SAW when the song opens, and every curve of an
effect is followed on every run of sound. A song file is read from
whoever sent it, so its cost on open has to be bounded by what a
project may hold, as it already is for tracks, buses and points.

## Decision

- **A project holds at most 4,096 effects** (`saw_core::MAX_EFFECTS`),
  counted over every track, every bus and the master together. A limit
  on one strip would not bound the project: 1000 tracks and 64 buses
  each at their limit would still hold tens of thousands.
- **An effect holds curves on at most 128 of its knobs**
  (`saw_core::MAX_CURVES_ON_AN_EFFECT`).
- **Both are far above a real song.** A 30-track song with ten effects
  on every track holds 300 effects, SAW's own effects have six knobs at
  most, and a hand-drawn effect has a handful of curves.
- **A file past either limit is refused as damaged**, with the count and
  the limit in its words, before any effect starts or any curve is read.
- **Every way an effect arrives is held to the project's limit**: adding
  one, duplicating a track, and putting an effect, a track or a bus back
  on undo. A first point on a knob is refused when its effect already
  holds 128 curves; points on a knob that has a curve are not counted.
  So nothing SAW saves is refused when it is opened again.

## Consequences

- An undo that would put back a track, a bus or an effect past 4,096
  effects is refused with the same words as adding one. It can only
  happen when effects were added elsewhere after the removal and the
  removal is then undone out of order.
- There is no limit on effects on one strip below the project's, so the
  mixer has none to tell the user about.
- SAW's own effects follow only the curves on knobs they have, so a
  curve on a knob an effect lacks is kept in the song and costs the
  audio thread nothing.
