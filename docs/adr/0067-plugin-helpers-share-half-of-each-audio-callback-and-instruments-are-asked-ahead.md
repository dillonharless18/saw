# 67. Plugin helpers share half of each audio callback, and plugin instruments are all asked before any is waited for

## Context

ADR 41 let the audio thread wait for each plugin helper up to half of
that helper's run. The limit was per helper, so helpers waited for one
after another added up: three plugins that each render in 0.4 of a run
took 1.2 runs, and the callback missed the device's deadline. The whole
output then underran (a click), not only the slow tracks (bug 132).
Measured with a fake plugin that renders in 0.4 of a run, 512-frame
callbacks at 48 kHz (10.7 ms), 200 callbacks each:

| Slow plugins | before, median | before, over a run | after, median | after, over a run |
| --- | --- | --- | --- | --- |
| 1 | 4.5 ms | 0 | 4.5 ms | 0 |
| 3 | 13.1 ms | 200 | 4.5 ms | 0 |
| 7 | 30.3 ms | 200 | 4.6 ms | 0 |

With 16 extra CPU-bound processes running, 7 slow plugins went from
30.9 ms (every callback over) to 4.8 ms (4 callbacks of 200 over, the
probe's own thread at normal priority). In every case each slow track
still sounded.

## Decision

- **One limit for the whole callback.** The engine marks each callback
  as it begins (when, and how many frames) for the thread it runs on,
  and clears the mark when it ends (`saw_engine::this_callback_so_far`).
  A helper's run waits for at most what is left of half the callback,
  and never more than half its own run as before
  (`Deadline::HalfTheCallback`, `left_for_a_run`). So all helpers
  together wait at most half the callback. With one plugin nothing
  changes.
- **Plugin instruments are asked before any is waited for.** The
  engine tells every instrument the frames of its next run
  (`Instrument::will_process`, which does nothing by default) before it
  asks any to process. A plugin instrument puts its question to its
  helper then, so the helpers render side by side and the waits
  overlap. Collecting an answer once the callback's half is spent still
  looks once, without waiting.
- **A run with no time left is not asked for.** An effect, or an
  instrument not asked ahead, skips its helper for that run, exactly as
  when the helper is still on an earlier question (ADR 41): the slice is
  silent on that track, and an instrument's notes wait for its next
  question.
- **The mark is a thread-local.** The plugin wrappers run inside the
  callback on the engine's own thread, and every engine (live, offline,
  each test's) runs on its own thread, so no engine sees another's
  callback and nothing is threaded through `Instrument` or `Effect`.
  Outside a callback there is no mark, and a run gets its own half.
  Setting and reading it takes no lock and allocates nothing.
- **Offline render keeps its fixed deadline** (`Deadline::Fixed`),
  which ignores the callback: an export waits for every plugin.

## Consequences

- A set of heavy plugins makes a track miss slices instead of the whole
  mix crackling. A skipped slice is silent, as a late one already was.
- Plugin effects are still asked one after another: a chain's effects
  depend on each other's output. They share the callback's half, so
  they cannot make the callback late, but when earlier effects use it
  up, later tracks' effects are skipped (silent) for that callback, and
  can be again each callback while the earlier ones stay heavy. Asking
  every chain's next effect before waiting on any is left open (bug 133).
- The helpers asked first in a callback get its time first; tracks come
  in the engine's order.
- Instruments render in parallel only as far as the Mac has cores for
  their helpers' real-time threads.
