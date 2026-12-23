# 97. A plugin's curved knobs step on the song's 64-frame grid, and a curve let go asks for the saved state back

## Context

A curve on a plugin effect's knob (mixer 61) reaches the plugin through
the run's knob turns (ADR 95), read from the song each run (ADR 94).
The spike chose one value every 64 frames. Playback runs 512 frames at a
time, the export 256, and a latent chain tells each effect a frame ahead
of the playhead, so a step counted from each run's start would land on
different frames in playback, a stem and the mix file. A curve stores
the knob's position from 0 to 1; the plugin takes its own units. When a
curve is cleared, the plugin keeps the last value it was turned to,
while the user expects the knob back where they saved it.

## Decision

- **Steps on the song's grid.** A plugin effect is handed its knobs
  before it asks its helper (`Effect::will_process_following`). It is
  turned at a run's first frame to the curve at the song frame rounded
  down to 64, then at each song frame that is a multiple of 64, and at
  once where a loop wraps (to the curve at the loop's start). So a knob's
  value at a song frame is the same in playback, stems and the mix file.
  Stopped, a knob is turned once a run.
- **Units from the plugin.** At start the shell asks the helper its
  controls and keeps each settable knob's `KnobScale`: named values are
  steps, `logarithmic` moves through the octaves, any other moves evenly.
  A knob the plugin doesn't report is not turned; a knob whose range
  changed plays the curve's positions over its new range.
- **At most 128 knobs turned a run**, so 8 steps of 128 fill the
  helper's 1024 turns.
- **A curve let go asks for the saved state back.** The audio thread
  keeps the knobs it turned last run in a list made at start. When one
  is no longer curved, it raises a flag the shell shares. The plugin
  watcher's poll (`window_edits`) then gives that effect its saved state
  again. The flag is raised only by a run of the new song, so no turn
  from the old curve can follow the state given back.

## Consequences

- No allocation or lock on the audio thread; about 6 to 7 ns a frame per
  plugin with one to five curved knobs (test build), about 12 to 15 ns a
  frame for a track through a helper with one or two (mixer 61's plan).
- A cleared curve's knob stays where the curve left it until the
  watcher's next poll.
- Starting a plugin effect asks one more question of its helper.
- A plugin effect is turned only on the frames the grid gives: a curve's
  instant jump between grid frames is heard at the next grid frame.
