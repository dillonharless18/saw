# 18. The project's range is the cycle above the core

## Context

The project has one playback range: playback wraps from its end back to
its start. It was called the loop everywhere. Clips are to repeat, and
the user chose "loop" as the word for a clip's repeats (clips plan,
2026-11-25), so the range needed another name, and "cycle" was chosen.
Saved files hold the range under the key `loop`, and every file saved
so far has it.

## Decision

- **Everything a person or Claude reads says cycle.** The ruler and the
  piano roll, the change card (`Cycle bars 1 to 4 → bars 3 to 4`), the
  project facts (`Cycle: 1.1.000 up to 5.1.000.`), the refusals,
  `set_project`'s fields `cycle_start_bar` and `cycle_end_bar`, and the
  system prompt.
- **The UI code and the bridge say cycle too**: `cycleRange`,
  `setCycle`, `cycleStartBar`, `cycleEndBar`, with the shell's DTOs
  that match them. The shell turns them into the core's names.
- **The saved file keeps the key `loop`,** so older files open as they
  are and no file version is spent on a name.
- **The core and the engine keep their own names for now**
  (`Project::loop_range`, `Command::SetLoop`, `CommandError::BadLoop`).
  No one reads them, and renaming them
  touches many tests. They are to be renamed before clips get loops in
  the core, so that "loop" means one thing in the code too.
  `ProjectSettings::cycle` (a `CycleAsked`), what Claude asks for, says
  cycle already. The engine's own cycle, the frames playback wraps
  between, is a `Cycle` already: it holds the one rule for where a seek
  may land, where Stop returns and where playback wraps. The render to
  the project's end plays with the cycle off up to that end
  (`Cycle::running_on_to`): it runs from bar 1, releases every held note at the
  end instead of wrapping, and runs on while the notes ring out.
  Playback with the cycle off (`Cycle::stopping_at`) runs to the same
  end, releases every held note there and stops as Stop does. A seek
  at or past that end lands on bar 1, and a Play there starts where
  Stop returns to: where the playhead was last put, or bar 1.
- Whether the cycle is on is the project's (`Cycling`, held by the core,
  an undo step through `Command::SetCycling` and saved as `cycle_on`,
  written only when off). The engine reads it from the project when it
  builds a sequence (`Sequence::from_project`), so every load follows it.

## Consequences

- Between the shell and the core one name is turned into the other:
  `CommandDto::SetCycle` becomes `Command::SetLoop`.
- An old saved chat holds `set_project` calls with `loop_start_bar`.
  They are history and are never run again, so they need no shim.
