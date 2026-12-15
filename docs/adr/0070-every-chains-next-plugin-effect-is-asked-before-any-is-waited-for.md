# 70. Every chain's next plugin effect is asked before any is waited for

## Context

ADR 67 let plugin instruments render side by side but left plugin
effects asked one after another, in the engine's order. When the
effects before it used up three quarters of the callback, a later
track's effect was skipped, and while they stayed heavy it was skipped
every callback: the track stayed silent (bug 133). Measured with a fake
effect that renders in 0.4 of a 512-frame run, one on each of three
tracks, 40 callbacks back to back: the third track was silent in 40 of
40 before, and in 0 of 40 after.

## Decision

- **An effect is told its run before it is asked to process it**
  (`Effect::will_process`, which does nothing by default, like
  `Instrument::will_process`). A plugin effect puts the audio and the
  question to its helper then (`Asker::ask_through_ahead`), and its next
  `process` of exactly that run waits for the answer with what is left
  of the callback's share. Anything else asks in turn, as before.
- **Chains are worked side by side, one effect each at a time**
  (`effect_chain::work_side_by_side`). Every chain's first working
  effect is told its run; then, chain by chain, the effect told is
  worked and the chain's next one is told straight away. A chain's
  effects still take turns, since each takes the one before's output;
  different chains' effects render at once.
- **Tracks, then buses.** A bus takes in what its tracks' chains worked,
  so the track chains are worked side by side first, then the bus
  chains side by side.
- An effect switched off and settled is neither told nor worked.
- **The master's chain is worked alone**, after the buses and before
  the master fader. Its effects are still each told their run just
  before they are worked, as every chain's are, but nothing else is
  rendering then, so there is nothing to overlap with.

## Consequences

- Heavy plugin effects on several tracks all keep sounding, as heavy
  plugin instruments do, as far as the Mac has cores for their helpers.
- A plugin effect on one track and a plugin instrument on another still
  take turns: the effect's audio is its track's run, which the engine
  gathers frame by frame together with every other track after the
  instruments are collected. A heavy instrument can still leave too
  little for an effect after it (bug 134). Since ADR 71 the instruments'
  samples are owed to the run, so an effect on a track with no
  instrument is asked before the instruments are waited for.
- Still unverified, as in ADR 67: whether macOS demotes a helper's
  real-time thread when a heavy plugin renders past the computation it
  asked for, and Apple's audio workgroups were not looked into.
