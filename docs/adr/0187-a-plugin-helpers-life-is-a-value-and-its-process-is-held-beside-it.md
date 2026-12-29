# 187. A plugin helper's life is a value, and its process is held beside it

## Context

Architecture review 2026-12-28, pattern B and change 2; architecture-review ticket 13. `KeptHelper` decided which state a plugin heads for, whether its last change may be unheard, whether it needs a restart, and what the user is told and when. Its running stage held the live `Helper`, so none of those rules could be run without starting a process, and its own tests covered only a helper that did not start.

## Decision

- **`HelperLife<R>`** (`src-tauri/src/helper_life.rs`) holds the plugin, the stage (`Running`, `Lent { ticket, restating }`, `NotStarted`) and the six flags. Each rule is a method that takes what was heard as plain values (edits, stopped, contents not held, controls relisted, a loan's ticket and answer), updates the life and returns what to do. It holds no process and does no I/O.
- **`KeptHelper<R>`** keeps its API and holds the process beside the life: here, away on loan (only the shared edit channel, ADR 164), or none. It reads the process where it read it before and carries out what the life says.
- **The life names the channel to read** (`Hearing`: the helper, its loan, nothing). Reading edits drains a channel, and when that happens decides whether a turn is taken, dropped or left for later, so that choice stays a rule of the life, not of the shell. The other signs are read only when the process is here, and the signs that drain when read (`controls_changed`, `contents_not_held`) only when the life says so (`reads_signs`, `tells_of_a_stop`), at the moments they were read before.
- **A property test on values** (`helper_life/a_turn_lands_on_its_own_song.rs`) runs random orders of one helper's events against a plain model of which song each turn was made on and whose state the plugin held, in ADR 157's shape (drawn seed, `SAW_HELPER_LIFE_SEED`). The swap is carried out as `planned_for_another_project` does it: loans stopped, the rest left in doubt and lent to restate at once.

Considered and not taken:
- **One `step(life, heard) -> (life, acts)` over an enum of every event.** The calls return different things (edits, news, a refusal, a yes or no), so one step would need an enum of results matched again by every caller. Methods on the value keep each rule pure without that.
- **A trait over the process, with a fake for tests.** The life would still read the process while deciding.

## Consequences

- The running and lent rules have value tests, and the property test runs 1024 lists in about 0.05 s.
- The doubt that drops the watcher's edits until a restate is not reached by the property test, since the swap lends every helper in doubt at once; a value test keeps it.
- Ticket 09 merged the instrument and effect collections on top of this (ADR 189).
- Bug 718 (a turn after a restate's reply, with the loan still out, is dropped by a swap) was found by the property test and is fixed: the life names a fourth channel, the loan's once its state is given (`Hearing::TheLoanOnceItsStateIsGiven`), and takes what it hears there into the state it is heading for. Bug 722 (a turn still unheard when its helper restarts) is pinned in the property test.
