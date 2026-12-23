# 41. Each plugin plays in a helper process, and the audio thread waits for it up to a deadline

## Context

A plugin is code SAW did not write. If it crashes inside SAW, the user
loses their work (plugins-and-voice decision 10), so plugins are hosted
out of process. ADR 13 says the audio thread never locks, allocates or
frees, and so never waits on anything. But a plugin in another process
can only be heard in time if the audio thread asks it for each slice
and waits for the answer. The user chose that wait over rendering a
slice ahead, which would put a slice of delay on every note played live
on a plugin track (decision 32, 2026-12-08: "I don't want to affect my
live playing if I can help it"). On Apple silicon, macOS 11 and later
loads Audio Units in a separate process (Apple's AudioToolbox
documentation), and developers report Logic offers no in-process option
there, so Logic too waits on a plugin in another process (as found for
decision 32; not checked again here).

## Decision

- **Each plugin runs in a helper process of its own,** the program
  `saw-plugin-helper`, a bin of the app's package, run from its own
  app bundle, `SAW Plugin Helper.app` (ADR 60). It runs ADR 40's
  plugin host. One plugin to a
  helper, so a crash takes one track (ticket 13d).
- **Control is text, sound is shared memory.** SAW starts the helper
  with a name, from which both sides name a POSIX shared-memory region
  and a semaphore, and the sample rate,
  then sends `Request`s on its stdin and reads `Reply`s from its stdout,
  one line each. Both names are unlinked once the helper is ready, so a
  crash leaves nothing behind. The region holds one question (the notes
  heard since the last one, each at a frame, whether to reset first, and
  how many frames) and its answer (up to 512 frames), all as atomics.
  Amended by ADR 95: the region's first word names its layout, the
  question also carries a run's knob turns, and the helper says
  `ready <layout>`.
  For an effect, the question also carries the run's audio in, written
  into the same frames the answer comes back in (ticket 16b): a plugin
  renders in place, as the engine's `Effect` does (ADR 46), and an
  instrument's run starts as silence.
  It is reached through calls into the system library written by hand,
  with no crate; it is macOS only, and a Windows link is its own module.
- **The audio thread asks and waits, up to a deadline** (decision 32).
  For each run the engine plays, `InAHelper` (the engine's `Instrument`,
  in the shell) writes the question, posts the semaphore and spins on
  the answer's number, reading the clock. That is a bounded wait, which
  this ADR allows in place of ADR 13's "never waits", for this one case;
  posting a semaphore never blocks, and nothing on the audio thread
  takes a lock or allocates. The helper sleeps on the semaphore, so an
  idle helper costs nothing.
- **The helper answers on a real-time thread.** Its answering thread
  asks macOS for the time-constraint policy before its first question:
  a period of one 512-frame block at its sample rate, and half of that
  for computation and constraint, the time the audio thread waits. At
  normal priority a busy Mac woke it late: 7 helpers with 16 extra
  CPU-bound processes overran 3 to 121 blocks in 750; real-time, none in
  3,000 (bug 129's leg, 2026-12-15). If macOS refuses, the helper says
  so on its log and answers at normal priority.
- **The deadline is half the run's time, and at least a millisecond.**
  A slice the helper misses is silent on that track only. While the
  helper is still on an earlier question, the engine asks nothing more
  and plays silence at once, so a stuck or dead helper costs one wait,
  not one a slice. Notes heard meanwhile are kept for the next question,
  so a late helper loses sound but no note-on or note-off, up to 1,024
  notes waiting at once; past that, later ones are dropped.
- **Measured:** a 512-frame slice of the fake tone takes about 26 µs
  there and back (99% within 35 µs, worst seen 78 µs), against a
  deadline of 5.3 ms at 48 kHz. Rendering a slice ahead stays the
  fallback if real plugins show the wait costs too much.

## Consequences

- Playback and offline render through a helper give the same frames as
  the plugin played in SAW's own process: there is no added delay.
- The deadline is a value handed to `InAHelper`. Offline render, where
  nothing is heard live, should be given a long one, so a busy machine
  can't put silence in an export (wired with ticket 13e).
- The deadline is set for each run of one track, not for the whole
  audio callback: the engine splits a callback into runs at every note,
  a run under 96 frames still gets a millisecond, and several plugin
  tracks each late at once add their waits together, which can make the
  whole callback late. A stuck helper costs only one wait, so this needs
  two or more stuck at once. ADR 67 settles it: the helpers share three
  quarters of each callback, and plugin instruments are all asked before
  any is waited for.
- Each plugin track costs the audio thread its plugin's render time
  spent waiting, as it would in-process, plus the trip across.
- The helper's control and render threads share its host behind a
  mutex. That is in the helper, not on SAW's audio thread; a slow load
  there can make that one track miss slices.
