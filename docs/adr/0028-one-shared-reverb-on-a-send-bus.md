# 28. One shared reverb on a send bus

Superseded by ADR 74: SAW has no reverb of its own.

## Context

Mixer ticket 12. The mixer's decisions (feature plan, confirmed by the
user on 2026-11-30) give every track a send to one shared reverb, taken
after the fader so muting, soloing another or turning a track down takes
its reverb with it; give the reverb a size and a mix; and have its tails
ring out after Stop and across a seek and the cycle wrap, as in Logic.
The audio thread never allocates (ADR 13), effects share one shape
(ADR 26), and the strips meet on a master bus (ADR 25). Before this, the
engine had no bus but the master, and every source stopped with the
transport: while stopped the strips are not filled and the sources are
reset.

## Decision

- **One reverb, on one send bus.** `Reverb`
  (`crates/saw-engine/src/reverb.rs`) is the second `Effect`. Its return
  joins the strips' sum on the master bus before the master gain; the
  pad preview stays dry. The send bus is no more than the sum of the
  strips' sends (`ChannelStrips::sent`), so the processor runs the
  reverb on it (`next_reverb_return`): this amends ADR 26's "run by the
  bus it sits on", since a bus value holding the reverb would only pass
  the call on.
- **The send is one gain per strip, after the fader and before the pan.**
  Each strip mixes its signal down to one side (`(left + right) / 2`)
  and sends it at a gain gliding to `level · send` with the strips'
  level glide, carried over a load as the side gains are (ADR 16). Mute
  and solo reach the engine as a level of 0, so they send nothing. The
  bus is mono, as Freeverb's input is.
- **Freeverb, written by hand.** Jezar's public-domain design: per side
  eight low-pass-feedback combs into four allpasses, the classic tunings
  at 44.1 kHz scaled to the sample rate, the right side 23 frames
  longer so the sides differ. No crate.
- **Size is feedback only; mix is the return's gain.** Size sets the comb
  feedback, `0.7 + 0.28 · size`, and never a delay length, so the delay
  lines made in `create_engine` serve every size and a size change never
  allocates. Mix is a linear gain, `2 · mix`, so the default 0.5 is
  Freeverb's own wet level and 0 is silence. Both glide with the level
  glide, so a change never jumps. The engine takes both as 0..1; the
  curves the user sees belong to tickets 13 and 14.
- **The reverb runs every frame, outside the stopped-transport path.**
  The transport fade scales the sources before they reach the strips,
  so it is ahead of the sends. Stop, a seek and the cycle wrap never
  touch the reverb, so its tail rings on; it is never reset in play.
- **A tail ends in exact silence.** Stored values under 1e-20 are
  flushed to 0, so a tail never runs on in denormals. A send that is not
  a finite number is taken as silence, so one bad sample cannot fill the
  reverb's memory for good.

## Consequences

- Every send is 0 until ticket 13 reads it from the project, so nothing
  heard changes: the reverb's return is exactly 0 and the golden render
  holds.
- A sound on the leftover path (a deleted track's die-away, a replaced
  hit's or region's fade-out) sends nothing, so its share of the
  reverb's input stops at once (bug 47).
- Running the reverb every frame costs 24 delay-line steps a frame even
  when nothing is sent.
