# 154. SAW Check plays a script, and a runner ends it

## Context

Stable copy ticket 04, after ADR 152. SAW Check is to play a script of steps
against the real Rust core, report, and quit by itself, unattended. Save,
open and export each open a macOS panel, which no script can answer. The
page cannot read the files an export writes. A run can hang.

## Decision

- **Scripts are TypeScript in the check bundle** (`ui/check/scripts.ts`),
  chosen by name at launch: `--check-script <name>`, `smoke` if none. A step
  is a named async function given the bridge, the page and the check commands.
  Hand changes go through `sendHandStep`, the page's one gate.
- **The player** (`ui/check/checkRun.ts`) plays the steps in order and stops
  at the first that throws or runs past 60 s, picturing the window as
  `failed-<step>`. It writes `report.json` (each step's result, time, notes
  and pictures, and what it writes outside the folder: its own Application
  Support folder, and the two macOS makes, bug 608), then quits the normal way.
- **Check-only commands below the panels.** `check_save`, `check_open` and
  `check_export` call the same save, open and export code the real commands
  call once their panel has answered, with a plain name inside the check
  folder (`songs/<name>.saw`, `exports/<name>`). They exist only with the
  `check-copy` feature.
- **Audio is judged by numbers.** `check_export` measures each WAV it wrote
  (peak, left and right loudness, brightness: the loudness of the
  sample-to-sample change over the loudness). The page compares them.
- **The runner** (`scripts/run-saw-check.sh`) fills a new folder's `songs/`
  with the repo's old-version projects, starts SAW Check with `open -g -n`,
  finds it by the folder in its arguments, and waits. Past its time it sends
  SIGTERM to that process id and records a hung run. It never sends SIGKILL,
  which leaves a "quit unexpectedly" box; one still running 15 s after
  SIGTERM is reported and left alone. A run that ends without a report gets
  one saying so. Exit 0 passed, 1 failed, 2 hung, 3 still running, 64 used
  wrongly or not started.

## Consequences

- A script sees and does what the page can: not native menus, macOS panels or
  plugin windows. A plugin's controls are read and set as Claude does
  (`plugin_controls`, `set_plugin_controls`).
- A step that changes the project through the bridge shows the result
  through the page's `onPluginEdited` listeners; the page keeps the newer of
  two views, so a picture after a new project can lag behind (the 70-track
  step takes none).
- The smoke script's exports take about 170 MB of the throwaway folder (70
  stems).
