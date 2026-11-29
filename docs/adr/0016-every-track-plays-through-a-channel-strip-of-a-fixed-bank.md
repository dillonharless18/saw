# 16. Every track plays through a channel strip of a fixed bank

## Context

The mixer adds pan and a reverb send to each track (mixer plan,
2026-11-26). Both need a track's signal on its own, before it meets the
others. Until now each voice and each drum hit multiplied itself by its
track's level and every sound was added into one sample, so no track's
signal existed anywhere. The audio thread must still never allocate
(ADR 13), and a voice whose track a load deleted must still die away at
the level its track last had, not at the level of whatever track now
holds its slot.

## Decision

- **A fixed bank of stereo channel strips, one per level slot.**
  `ChannelStrips` (`crates/saw-engine/src/strips.rs`) holds 64 strips,
  each a level and the signal written into it this frame. It is a field
  of `AudioProcessor`, made by `create_engine`, and holds only arrays.
- **The strips own the level.** A strip glides to its track's level and
  applies it; the processor no longer keeps the levels or the glide.
- **A sound writes into its strip unscaled.** Where a sound goes is its
  `Route`: its track's slot, or the leftover path.
- **The leftover path carries what lost its track.** A sound whose track
  went away with a load takes the level its slot had at that load and
  keeps it. It is written to one shared leftover sum, scaled by that
  level, and never through the strip of the track that took the slot.
- **What is already at its loudness in the mix goes on the leftover
  path at level 1** (`Route::AS_HEARD`). The fade-out of a drum hit
  that another hit replaced carries the level the replaced hit was heard
  at when it was struck, so a strip must not scale it again.
- **The mix is every strip heard plus the leftover.** Each strip's
  signal times its level, all added together, is what the processor
  plays; the fade, the pad preview and the channel layout come after it
  as before.
- **The sources move over one at a time** (mixer tickets 1 to 3): first
  the synth and the one-note bass, then the drums, then the sample
  player. Until each moves, it still takes its level from the strip bank
  and is added the old way, so the golden render checks each step.

## Consequences

- Pan, sends and a master bus act on each strip's signal without
  touching the voices.
- Scaling a strip's sum rounds differently from scaling each voice, so
  renders can differ from before in the last bits; the golden file's
  tolerance is well above that.
- Mixing all 64 strips each frame costs 64 stereo multiply-adds, whether
  or not a slot is in use.
