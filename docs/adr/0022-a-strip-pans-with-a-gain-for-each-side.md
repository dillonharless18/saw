# 22. A strip pans with a gain for each side

## Context

Mixer ticket 10 places each track between left and right by its pan.
Centre must sound exactly as before, so today's projects and the golden
render do not change. A pan change must glide like a level, with no
click. An instrument track and an audio track pan differently: an
instrument is a mono voice placed in the field, an audio clip may be a
stereo recording whose two sides must keep their own content. Before
this, each strip had one level, and the leftover path (ADR 16) carried
one level too, so a sound that lost its track would have jumped to the
centre.

## Decision

- **A strip's gain is a gain for each side.** `Gains { left, right }`
  (`crates/saw-engine/src/gains.rs`) replaces the strip's one level. The
  target is the track's panning times its level, and the strip glides
  each side to it with the level's one-pole glide (10 ms). Gliding the
  gains, not the pan position, keeps trigonometry off the audio thread.
- **Instrument tracks pan with constant power, normalised to centre**
  (`crates/saw-engine/src/pan.rs`): left = √2·sin((1−p)·π/4),
  right = √2·sin((1+p)·π/4), for p from −1 (hard left) to 1. Centre is
  exactly 1 on both sides; a hard-panned track is +3 dB on its side and
  exactly silent on the other, as Logic's compensated law. The sine form
  makes the far side exactly zero, where a cosine leaves ~1e-16.
- **Audio tracks are balanced:** the same gains, each side held at most
  1. The near side stays as recorded; the far side is turned down along
  the same curve.
- **An audio track is a track that audio regions play on.** The core
  has no track kind yet; when it gains one, the engine's `pan_law_of`
  reads it instead.
- **The sequence carries each track's panning** in its `TrackMix`,
  centred for every track until the core carries a pan.
- **The leftover path carries gains, not a level.** A sound whose track
  a load deleted dies away at both of the gains its strip had, and a
  replaced drum hit's or sample voice's fade-out is scaled side by side
  by the gains it was heard at and goes on the leftover path at unity.
  Nothing jumps to the centre.

## Consequences

- At centre every gain is exactly 1, so the one-channel golden render
  and the before-the-strips fixtures hold unchanged.
- A hard-panned loud track can pass full scale on its side; each side
  is held within full scale until the limiter (clips 45) takes that on.
- For the ~10 ms of a glide between two pans the gains pass slightly off
  the constant-power curve.
- Tracks past the 64th share strip 63's pan as they share its level.
