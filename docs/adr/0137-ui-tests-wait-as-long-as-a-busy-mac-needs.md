# 137. UI tests wait as long as a busy Mac needs

## Context

The whole UI suite failed by chance when the Mac was saturated (load
23 to 37 on 16 cores): a different two or three tests each run, each
a Testing Library wait that gave up at its default 1 s (bug 496).

The tests do nothing wrong. What they wait for is the product's own
CPU work: the first lyric check in a file parses the bundled 3.6 MB
pronunciation dictionary (about 190 ms in one quiet process), opening
Appearance works out the 15 gallery themes on both sides (about
235 ms), and the whole App renders around them. Timing all 29,138
waits of a whole run on a quiet Mac (15 workers): the longest took
509 ms, 15 took over 250 ms, none over 750 ms. The slowest test with
no limit of its own took 1.86 s against vitest's 5 s. So the waits had
2× headroom and the tests 2.7×; a saturated Mac gives each worker a
half to a third of its quiet share.

Run on the four efficiency cores only (`taskpolicy -b`), the tests
fail the same way: the Settings files and four chat files at 8
workers, 14 of 248; the whole suite at 3 workers, 8 of 7,775.

## Decision

- **A Testing Library wait gives up after 5 s**, ten times the longest
  wait on a quiet Mac.
- **A test gives up after three times that, 15 s,** so a wait that
  runs out says what it waited for before the test's own limit ends
  it. Tests with a longer limit of their own keep it.
- Both are set once, in `ui/test-setup.ts`, from
  `ui/testing/busyMachine.ts`. Bug 127's file, which had chosen the
  same two numbers for itself, now uses the defaults.

Not chosen: fewer workers when the Mac is loaded, which only lowers
our own share of the load (the whole suite failed starved at three
workers too); and
cheaper stand-ins for the dictionary or the themes, which would test
less of the real path.

## Consequences

- A green run takes as long as before.
- A broken test takes up to 5 s per missing element to fail instead
  of 1 s.

Bug 508, filed with it, had another cause: a test that left SAW
mounted, whose key rules then took the next files' keys. A test that
leaves listeners on the window now fails by name
(`ui/testing/listenersLeftBehind.ts`).
