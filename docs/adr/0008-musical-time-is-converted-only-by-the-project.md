# 8. Musical time is converted only by the project

## Context

A project has one tempo and one meter now. A tempo map, with the tempo
changing along the piece, is likely later. If code across the app turned
ticks into seconds or sample frames itself, each place would have to
change when the tempo map comes.

## Decision

`Project` (`crates/saw-core/src/lib.rs`) owns the tempo and the time
signature, and every conversion of musical time starts from it:
`tick_at` (bar and beat to tick), `frame_at_tick`, `tick_at_frame` and
`frames_per_tick`. The last three ask the project's `FrameClock`
(`crates/saw-core/src/clock.rs`), a value holding the tempo and the
sample rate. With a single tempo a tick lasts the same number of
frames everywhere; a tempo map will make `frames_per_tick` depend on
where in the piece it is asked.

## Consequences

- The shell asks the project for frames. The engine asks the project for
  frames when it builds a sequence and keeps the project's `FrameClock`.
  It asks the clock to turn a frame back into a tick for the playhead it
  reports, and divides by the clock's `frames_per_tick` to carry a
  position over to a new tempo. A tempo map changes the clock and that
  carry too.
- `FrameClock::tick_at` is the exact inverse of `frame_at`: it gives the
  latest tick whose frame is at or before the given frame, found against
  `frame_at` itself rather than by dividing. Dividing and flooring gave
  back one tick less at many tempos (bar 3 at 90 bpm and 48 kHz came back
  as the last tick of bar 2), and the page splits a clip at the bar of the
  playhead the engine reports (bugs 29).
- `frame_at_tick` keeps its own order of floating-point steps, apart from
  `frames_per_tick`: changing it could round some frames differently.
