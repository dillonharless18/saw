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
  Every track from the 64th on is heard through the last strip, at that
  strip's level, and a load that moves one of them carries over what
  the last strip was heard at, as it does for every other strip.
  *Since ADR 91 the bank holds a strip for every track a project may
  hold, so no track shares one.*
- **The strips own the level.** A strip glides to its track's level and
  applies it; the processor no longer keeps the levels or the glide.
  Since ADR 22 that level is a gain for each side, the track's panning
  times its level.
- **A sound writes into its strip unscaled.** Where a sound goes is its
  `Route`: its track's slot, or the leftover path.
- **The leftover path carries what lost its track.** A sound whose track
  went away with a load takes the level its slot had at that load and
  keeps it. It is written to one shared leftover sum, scaled by that
  level, and never through the strip of the track that took the slot.
  Since ADR 22 a strip's level and this leftover level are a gain for
  each side, so a sound keeps its pan too. Since ADR 159 it keeps its
  slot's heading as well, and the leftover is summed where it heads.
- **What is already at its loudness in the mix goes on the leftover
  path at level 1** (`Route::AS_HEARD`). The fade-out of a drum hit
  that another hit replaced carries the level the replaced hit was heard
  at when it was struck, so a strip must not scale it again. Since ADR
  159 that fade goes unscaled through its own track's strip instead.
- **The mix is every strip heard plus the leftover.** Each strip's
  signal times its level, all added together, is what the processor
  plays; the pad preview and the channel layout come after it as before.
  Since ADR 25 that mix meets the pad preview on the master bus.
  Since ADR 23 the transport fade scales the sequence's sources on their
  way into the strips instead, so that live keys can share the strips
  unfaded.
- **The sources moved over one at a time** (mixer tickets 1 to 3): first
  the synth and the one-note bass, then the drums, then the sample
  player, so the golden render checked each step.
- **A source never reads a level.** Every sound source only writes into
  a strip bank. Where it needs a loudness (what a replaced sound was
  heard at), it asks the strip bank, `gains_of(route)`; where a load
  moves its track (or takes it away), the strip bank says where its
  route goes, `after_a_load`, from the levels it kept from before the
  load. The levels live in the strip bank alone.
- **The pad preview plays through a strip bank of its own,** settled at
  level 1 and never gliding. It stays outside the tracks' faders, mute
  and the transport fade, and is added after them.

## Consequences

- Pan, sends and a master bus act on each strip's signal without
  touching the voices.
- Scaling a strip's sum rounds differently from scaling each voice, so
  renders can differ from before in the last bits; the golden file's
  tolerance is well above that.
- Mixing all 64 strips each frame costs 64 stereo multiply-adds, whether
  or not a slot is in use.
