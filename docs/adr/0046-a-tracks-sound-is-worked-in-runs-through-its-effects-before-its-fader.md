# 46. A track's sound is worked in runs, through its effects, before its fader

## Context

Plugins ticket 16a. ADR 26 gave every effect one shape and noted that
the engine rendered one frame at a time, so an effect in its path ran on
a block of one. An effect plugin lives in a helper process (ADR 41), and
a round trip costs about 26 µs, so it cannot be asked once a frame. A
track's effects sit before its fader, pan and send, and the fader,
the send, the reverb return and the master all worked frame by frame.

## Decision

- **A call is worked in runs** of at most 512 frames
  (`MOST_FRAMES_A_RUN`, the size of a helper's run), in three steps:
  1. *Gathering:* each frame of the run is made as before up to the
     strips (fade, click, sources, glides, live keys, audition,
     recording). Each track that has effects takes its strip's dry
     signal, with that frame's gains and send, out of the strips. What
     is left of the mix, the send and what plays beside the strips is
     kept for the frame.
  2. *Effects:* each track's chain (`EffectChain`) puts its run through
     its effects, in order, in place.
  3. *Meeting:* each frame's kept mix and send, plus each chain's frame
     at its own gains and send, go to the reverb return and the master
     as before. *Since mixer 33 what meets the master is kept for the
     whole run, the master's own chain (`Strip::Master`) works the run,
     and then the master gain, meter and limiter go frame by frame. The
     master chain has a place of its own beyond the 64 shared by the
     tracks' and buses' chains.* *Since bugs 397 the tracks' chains and
     the buses' chains have 64 places each, as there are 64 bus slots, so
     a plugin on every bus still leaves each track room for its chain.*
     *Since ADR 91 the tracks' chains have a place for every track a
     project may hold.*
- **With no effects, nothing changes.** No chain adds nothing, and the
  sums are made in the same order, so the golden render and every
  fixture hold bit for bit.
- **A chain is a track's whole list of effects,** built on the handle's
  side with its run's memory (`EngineHandle::put_effects_on`) and swapped
  in whole; the old one is handed back to be freed. An empty list takes
  the chain off. The audio thread neither allocates nor frees (ADR 13).
- **No compensation for an effect's latency** (the user, 2026-12-10,
  decision A): the track sounds late by it. Superseded by ADR 49, which
  works an effected track out ahead by its effects' latency.
- **A track's effects are not reset on Stop or Seek:** their tails ring
  on, as the reverb return's does.

## Consequences

- Live keys and plugin instruments on a track go through its effects;
  a deleted track's ringing notes and the audition pad do not.
- A track beyond the 64th shares the last strip (ADR 13); of the
  chains on such tracks, only the first hears that strip, and the
  others run on silence. *No longer since ADR 91: every track has a
  strip of its own.*
- The engine's own test effect, `ScaledAndRaised`, is public, so other
  crates' tests can put a track through it.
- Stems and the reverb stem still take instruments only; ticket 16d
  gives them effects.
