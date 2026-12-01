# 24. A master limiter at full scale, with no lookahead

## Context

Clips ticket 45. Until now nothing but a hard clamp stood between the
mix and the output: each side was held within ±1.0 and anything that
was not a number was silenced. The synth, the kit and the strips were
kept quiet enough that no project reached it. Imported audio (ticket 49)
can be full scale on its own, and summed with anything else it would be
squared off by the clamp. Today's projects must sound exactly as they
did: the demo's loudest side is about 0.30, and the golden render pins it.

## Decision

- **One limiter on the output, after everything is mixed.** It sits
  after the strips, the leftover path, live keys and the pad preview are
  summed, and before the clamp, which stays as the guard against
  rounding and against sides that are not numbers. Exports run through
  the same frame, so they are limited too.
  Since ADR 25 the limiter and the clamp are the last stages of the
  master bus, after its master gain.
  Since ADR 26 the limiter is the first effect of the engine's one
  effect shape.
- **Threshold and ceiling are full scale.** At unity gain a frame within
  ±1.0 is multiplied by exactly 1.0, so anything that never reached the
  clamp before passes bit for bit. No headroom is kept for peaks between
  samples; keeping it would colour mixes that pass untouched today.
- **No lookahead.** Lookahead delays the whole output by its length,
  which would move the playhead against what is heard, every frame-exact
  test and the golden render. Without it the attack is instant: a frame
  over full scale pulls the gain down at once to exactly what holds it
  at full scale.
- **One gain for both sides,** taken from the louder side, so the image
  does not shift while it acts.
- **A one-pole release of 0.1 s on the reduction.** The limiter keeps
  how far below unity it is, not the gain itself, because near 1.0 an
  f32 gain cannot take the small steps a release makes and would stall
  just short of unity. A reduction too small to change the gain is
  dropped, so the limiter returns to exactly unity.
- **Sides that are not finite do not move the gain;** the clamp silences
  them as before.
- **The state lives with the output,** through Stop, Seek and Load.

## Consequences

- The rising edge of the first peak over full scale still sits at full
  scale until the peak turns, as with any limiter that has no lookahead.
  Once the gain is down the wave keeps its shape: in the test of a
  full-scale tone beside the demo, about a thirteenth as many samples
  touch full scale as when clipped.
- A loud event leaves the mix audibly quieter for about a third of a
  second while the gain recovers, and the gain is back at exactly unity
  within about 1.6 s at 48 kHz.
- The pads were kept quiet partly for this reason. Raising them is now
  safe, but it would change how today's projects sound, so it is not
  done here.
