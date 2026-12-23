# 94. A running effect follows the curves of the place it was started for, read each run from the song

## Context

A curve on an effect's knob (mixer 56) lives in the effect's slot in the
project and stores the knob's position from 0 to 1. The engine must hear
it every frame, in playback, stems and the mix file (mixer 57), and
plugins must reuse the same reading (mixer 61). Curves change with every
edit, while a chain of running effects is restarted only when its
plugins change (`chain_changes`): a running chain whose plugins keep
their ids is re-stated by place, so the effect running at place 2 always
holds place 2's settings. Live chains run every effect that started,
switched off or not; the export's chains run only those switched on; a
missing plugin is left out of both. So an effect's place in the engine's
chain is not its place on the strip.

## Decision

- **The song carries the curves.** `Sequence` gains a table of each
  effect slot's knob curves in frames (by the song's clock, as volume
  curves are), keyed by the strip, the effect's place on the strip and
  its plugin id. It is rebuilt at every load and freed off the audio
  thread with the old sequence.
- **A running effect knows the place it was started for.** The shell
  wraps each effect it starts in `Placed` (a decorator: place and plugin
  id), live and for export. `Effect::placed()` is `None` by default, so an
  effect nobody placed follows nothing.
- **Each run, the chain hands each effect its knobs**: `Knobs`, a view of
  its curves and the transport told to it (latency already worked in),
  through `Effect::process_following`, which by default is `process`.
  `Knobs::each_at(at)` gives every curved knob's position at a frame of
  the run. SAW's Filter and Reverb read it every frame; a plugin (61)
  can step it every 64 frames.
- **A position becomes units by the knob's `KnobScale`** (saw-core):
  log knobs move evenly through the octaves, stepped knobs take the
  nearest step. A plugin's scale comes from its `Parameter`.
- **The plugin id guards the gap** between a load and a chain's restart:
  a place now holding another plugin follows nothing until its chain is
  restarted.

## Consequences

- The engine's commands are unchanged; no allocation or lock is added on
  the audio thread (the lookup is a scan of the song's curved effects).
- With no curves an effect takes its old path, bit for bit.
- A built-in effect first heard on a curve starts at the curve's value
  rather than gliding in from its saved one; afterwards it glides 10 ms
  to each new aim, as a turned knob does.
- Following a curve costs, in the test build, about 30 to 40 ns a frame
  per track for one curve on SAW's Filter and 110 to 135 ns for all eight
  knobs of its Filter and Reverb (mixer 57's plan).
- Two effects with the same plugin id swapped on a strip keep running
  where they were and swap settings and curves together, as their
  settings already did.
