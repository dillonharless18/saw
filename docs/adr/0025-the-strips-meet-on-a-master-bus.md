# 25. The strips meet on a master bus

## Context

Mixer ticket 4. The signal graph the overview asks for runs instrument,
effects, channel, buses, master. Since ADR 16 every track plays through
a strip, and since ADR 24 one limiter and a clamp stand before the
output, but the processor added the strips and the pad preview and ran
the sum through its own limiter field, so there was no single place for
master volume (mixer 9), the reverb return (mixer 12) or recording's
click to plug in. Nothing heard may change: the golden render pins it.

## Decision

- **One master bus after the strips.** `MasterBus`
  (`crates/saw-engine/src/master.rs`) takes the strips' sum (every
  strip heard and the leftover path) and carries it, in order, through a
  master gain, the limiter and the clamp. The processor holds the bus in
  place of its limiter; `fill` still writes what comes out to the
  output channels.
  Since ADR 26 the bus runs the limiter as an effect.
- **The bus is a value with one pure step,** `carrying(strips,
  beside_the_strips, level)`, which returns the next bus and the frame heard, as the
  limiter does. Its state (the gain and the limiter's reduction) lives
  with the output through Stop, Seek and Load.
- **The master gain glides like a strip's level,** with the same
  10 ms one-pole glide and the same arrival (`gains::level_glide`,
  `gains::glided`). It is one gain for both sides; pan stays on the
  strips. The level it glides to is passed in each frame, as a strip's
  target comes from the sequence; until mixer 9 the processor passed
  1.0, and at 1.0 the gain multiplies every sample by exactly 1.0, so
  every render was bit for bit what it had been. Since mixer 9 the
  sequence carries the project's master volume as that level, and the
  bus settles at it when play starts with nothing sounding.
- **The transport fade stays ahead of the bus.** It scales the
  sequence's sources on their way into the strips (ADR 23), so live
  keys and the bus are untouched by it.
- **The pad preview joins after the master gain and before the
  limiter,** the place ADR 24 gave it. Moving it under the master gain
  is a change you can hear, so it waits for master volume (mixer 9),
  which turns down everything heard, the preview included. *Since
  mixer 9 the preview joins the strips before the master gain, so the
  master turns it down with the music; the limiter still comes after.*
  *Since recording 6 the input beside the strips is named for what it
  carries, the pad preview and the metronome's click together, so the
  master turns the click down with the music and the limiter holds it
  within full scale; neither reaches a strip or the reverb.*
  *Since mixer 33 the master strip runs effects: everything that meets
  the master (the strips and buses, the reverb return, the pad
  preview, the clip heard and the click) goes through the master's
  effects, then the master gain, then the master meter, then the
  limiter, which stays last.*

## Consequences

- Master volume, the reverb return and the click each need only a level
  or a signal handed to the bus, not a change to how the strips mix.
- Gliding to a level near 1.0 stalls about 1.4e-5 short of it in f32,
  as a strip's level does (bug 44); while the master stays at 1.0 it
  never glides, so nothing is affected until mixer 9.
