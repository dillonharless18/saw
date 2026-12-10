# 26. Effects share one shape

## Context

Mixer ticket 5. The overview's signal graph runs instrument, effects,
channel, buses, master. Later work needs several kinds of effect: the
shared reverb on a send bus (mixer 12), inserts on a strip, more buses
and a plugin host. Before this, the master limiter (ADR 24) was the only
effect, and it had a shape of its own: two pure steps, `meeting` and
`applied_to`, which the master bus called in turn. Each new effect would
have brought its own shape, and every place that holds effects would
have had to learn each one. Nothing heard may change: the golden render
pins it.

## Decision

- **One trait for every effect.** `Effect`
  (`crates/saw-engine/src/effect.rs`) has two methods:
  - `process(&mut self, audio: &mut [Stereo])` changes stereo frames in
    place, for a block of any length, the empty block and a block of one
    frame included;
  - `reset(&mut self)` puts the effect back as it was when it was made,
    with the same sample rate and the same memory.
- **An effect is made when the engine is created.** Each effect has its
  own constructor, which takes the sample rate and whatever else that
  kind of effect needs, and allocates any memory it will use (a
  reverb's delay lines, say) there. The trait has no constructor: a
  plugin host needs more than a sample rate to make an effect, so one
  fixed signature would not fit every kind. The engine is made for one
  sample rate (`create_engine`), so an effect never has to change its
  sample rate.
- **Processing never allocates or frees, and neither does a reset**
  (ADR 13). Both run on the audio thread.
- **The trait is `Send` and dyn-compatible,** so a later list of
  inserts or a plugin host can hold `Box<dyn Effect>` made before the
  processor moves to the audio thread.
- **The trait is public from `saw-engine`,** as the seam a plugin host
  implements. What implements it inside the engine (the limiter) stays
  private.
- **The engine renders one frame at a time,** so an effect in its path
  runs on a block of one through `effect::through`. Processing a block
  in place gives exactly what processing its frames one at a time gives,
  so a later move to whole blocks changes nothing heard.
- **The limiter is the first effect.** It keeps its pure step
  (`Limiter::hearing`, which is `meeting` then `applied_to`); its
  `process` runs that step on each frame, and its `reset` drops the
  reduction to none. The master bus runs it as an effect. The bus never
  resets it: its state lives with the output through Stop, Seek and
  Load (ADR 24).
- **Only the shape and one user.** No chain of inserts is built until
  something needs one.

## Consequences

- ADR 46 works a call in runs of up to 512 frames and gives each track
  a chain of effects, built on the handle's side and swapped in whole,
  so the frame-at-a-time rendering and "no chain of inserts" above no
  longer hold.
- The reverb (mixer 12) is the second effect, made in `create_engine`
  with its memory, and run by the bus it sits on.
- The limiter runs exactly as before, bit for bit, so the golden render
  and every fixture hold unchanged.
- An effect that does nothing, run in the engine's path, leaves every
  frame exactly as it was, NaN and the infinities included.
