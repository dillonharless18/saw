# 8. Musical time is converted only by the project

## Context

A project has one tempo and one meter now. A tempo map, with the tempo
changing along the piece, is likely later. If code across the app turned
ticks into seconds or sample frames itself, each place would have to
change when the tempo map comes.

## Decision

`Project` (`crates/saw-core/src/lib.rs`) owns the tempo and the time
signature, and every conversion of musical time goes through it:
`tick_at` (bar and beat to tick), `frame_at_tick`, `tick_at_frame` and
`frames_per_tick`. With a single tempo a tick lasts the same number of
frames everywhere; a tempo map will make `frames_per_tick` depend on
where in the piece it is asked.

## Consequences

- The engine and the shell ask the project for frames and ticks, so a
  tempo map changes only these methods.
- `frame_at_tick` keeps its own order of floating-point steps, apart from
  `frames_per_tick`: changing it could round some frames differently.
