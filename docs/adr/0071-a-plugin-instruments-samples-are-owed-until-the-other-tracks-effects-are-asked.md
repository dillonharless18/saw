# 71. A plugin instrument's samples are owed to the run until the other tracks' effects are asked

## Context

ADR 70 let plugin effects on different tracks render side by side, but
an effect was asked only once the engine had gathered every track's
run, and the gather waited for every plugin instrument on its first
frame. So a heavy instrument on one track used the callback's share
before a heavy effect on another track was even asked: an instrument
and an effect each taking 0.4 of a run left the effect's track silent
in every callback (bug 134).

## Decision

- **The gather does not wait for instruments.** Each instrument is told
  its run as before (ADR 67), but while it has not rendered it, each of
  its frames is **owed** to the run: the engine notes where the sample
  goes, either into the effect chain on its strip, or onto the mix at
  that frame's strip levels, with what else that strip carried for its
  meter.
- **Then, in this order:** every track chain owed nothing is started
  (its first effect told its run); every instrument is collected and
  what it owes is settled into the run; the chains owed something are
  started; all track chains are worked side by side (ADR 70). So an
  effect on a track with no plugin instrument renders while the
  instruments do; an effect on an instrument's own track still waits
  for that instrument.
- **The engine's run ends where the first instrument run begun in it
  ends** (bug 151). Instrument runs end at a loop's end and at the
  callback's end (before ADR 73, also at every note start or end), so
  the engine's next run begins with the instrument's next run, and no instrument begins a
  second run inside the engine's run. A helper renders one run at a
  time, so an instrument's next run cannot be told before its last is
  collected; ending the engine's run there lets the effects be told
  beside both runs instead.
- **An event an instrument hears while its run is unrendered is held**
  (a cycle wrap, a stop or rewind letting its notes go), in a fixed
  array of 256 events, and heard as soon as the run renders. So each
  instrument still hears and renders in the same order as before, and
  hearing does not make the engine wait. A full array, a new run, a swap
  and a hand-back render the run first.
- **The owed frames share one buffer, allocated with the engine**, room
  for eight instruments' runs; nothing is allocated on the audio
  thread. When it has no room for another frame's owed samples, the
  engine's run ends there (bug 151): the effects are still told their
  shorter run before the instruments are collected, and the rest of the
  instruments' runs, rendered by then, is heard in the next engine run.
  Room for every instrument's run (64) would hold about 3 MiB with
  every engine, offline renders included. Amended by ADR 92: the
  buffer grows with the instruments played through, allocated off the
  audio thread.

## Consequences

- A heavy plugin effect keeps sounding beside a heavy plugin
  instrument on another track, as far as the Mac has cores for both
  helpers.
- A callback with a loop's end in it (before ADR 73, any note
  boundary), or with more than eight plugin instruments, is worked as several shorter engine runs, so each
  effect is told and asked more than once in it. A plugin takes any run
  up to the largest block. Many plugin instruments whose notes start on
  different frames cut a callback into as many engine runs, each a
  round trip to every plugin effect's helper. Since ADR 73 an instrument
  hears each note at its frame inside one run, so notes no longer cut
  its runs (bug 185).
- An owed sample is added after the rest of its frame, so the mix can
  differ from before in the last bits of a float.
