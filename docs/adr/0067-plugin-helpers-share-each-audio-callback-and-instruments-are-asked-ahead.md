# 67. Plugin helpers share three quarters of each audio callback, and plugin instruments are all asked before any is waited for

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
  A helper's run waits for at most what is left of three quarters of
  the callback, and never more than half its own run as before
  (`Deadline::SharedInEachCallback`, `left_for_a_run`). So all helpers
  together wait at most three quarters of the callback (for a callback
  under about 96 frames, the millisecond each run is given at least can
  be more). A lone plugin keeps its half of a run.
- **Why three quarters, not half.** Half the callback, the share ADR 41
  gave each run, took time from helpers that used to fit: a plugin
  instrument rendering in 0.4 of a run left 0.1 of it for a plugin
  effect after it, so an effect taking 0.15 timed out every callback and
  its track stayed silent, though the two together had finished well in
  time (bug 132's spec review). With three quarters, any set of helpers
  whose waits together fit in three quarters of the callback is heard as
  before; past that, the callback was near its deadline anyway. The last
  quarter is left for the engine's own work (3 to 4% of a block, bug
  129) and the trip across.
- **Plugin instruments are asked before any is waited for.** The
  engine tells every instrument the frames of its next run
  (`Instrument::will_process`, which does nothing by default) before it
  asks any to process. A plugin instrument puts its question to its
  helper then, so the helpers render side by side and the waits
  overlap. Collecting an answer once the callback's half is spent still
  looks once, without waiting. `InAHelper` counts on being asked to
  process exactly the run it was told of, next; the engine's
  `PlayedThrough` is the only caller and keeps to that (its two passes
  are tested). Asked for anything else, the helper is still on the
  question already put, so that run is silent, as a late one is.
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
  A helper that misses keeps missing while the others stay as heavy: it
  finishes the abandoned question before the next callback, is asked
  last again and times out again. So such a track can stay silent for
  as long as the load lasts, not only for a slice.
- A run that a note splits off later in a callback gets what is left of
  the callback's share, which can be less than the half of its own run
  it was given before. Since ADR 73 notes no longer split an
  instrument's run; a loop's end still does.
- Plugin effects are still asked one after another: a chain's effects
  depend on each other's output. They share the callback's half, so
  they cannot make the callback late, but when earlier effects use it
  up, later tracks' effects are skipped (silent) for that callback, and
  can be again each callback while the earlier ones stay heavy. Plugin
  instruments are collected before any effect works, so heavy
  instruments use the share first. Every chain's next effect is now
  asked before any is waited for (ADR 70, bug 133).
  Effects on tracks with no plugin instrument are asked before the
  instruments are collected (ADR 71, bug 134).
- The helpers asked first in a callback get its time first; tracks come
  in the engine's order.
- Instruments render in parallel only as far as the Mac has cores for
  their helpers' real-time threads.
- Unverified: whether macOS demotes a helper's real-time thread (ADR 41)
  when a heavy plugin keeps rendering past the computation it asked for.
  Bug 132's leg could not measure it (the machine was loaded by other
  builds); it is carried in bug 133.
