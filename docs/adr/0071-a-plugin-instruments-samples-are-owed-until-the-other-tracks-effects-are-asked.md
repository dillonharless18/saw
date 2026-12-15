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
- **An instrument is collected before it hears anything** (a note on or
  off inside the run, a cycle wrap, a stop), and what it owes is settled
  before it begins another run, which reuses its buffer. So each
  instrument still hears and renders in the same order as before.
- **The owed frames share one buffer, allocated with the engine**, room
  for eight instruments' runs; nothing is allocated on the audio
  thread. When more instruments are owed than that, everything owed is
  settled at once mid-gather, and the rest of the run is collected as
  before.

## Consequences

- A heavy plugin effect keeps sounding beside a heavy plugin
  instrument on another track, as far as the Mac has cores for both
  helpers.
- An instrument that begins a second run inside a run (a note starting
  or ending mid-callback), or hears an event inside one (a cycle wrap,
  a stop), is waited for at that frame, before any effect is asked;
  past eight plugin instruments, the same. Those runs take turns as
  before ADR 71 (bug 151).
- Settling one instrument's owed frames mid-run walks the shared
  buffer (at most eight runs' frames) once, and only when that
  instrument owes something; at worst once per instrument run begun
  inside the run.
- An owed sample is added after the rest of its frame, so the mix can
  differ from before in the last bits of a float.
