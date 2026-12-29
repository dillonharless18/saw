# 158. The stable copy goes in only after SAW Check of its commit passes

## Context

Stable copy ticket 05, after ADRs 124, 152 and 154. At each relay milestone the
coordinator builds the stable copy. The user agreed (2026-12-25) that a failed
check keeps the previous stable SAW. The coordinator runs unattended, with
foreground commands of at most 10 minutes. The two release builds share
`target/release` and each rebuilds the `saw` crate after the other (about 3 to
4 minutes each), and a check run may take up to its 5-minute limit, so the
steps cannot be one command.

## Decision

- **Four commands, in order, in the main checkout at the milestone commit:**
  `scripts/build-stable-saw.sh --hold <folder>`, `scripts/build-saw-check.sh`,
  `scripts/run-saw-check.sh '<checkout>/target/release/bundle/macos/SAW Check.app' <new folder>`,
  and, only after a pass, `scripts/build-stable-saw.sh --passed <that folder> <folder>`.
- **`--hold`** builds the stable copy as before but puts it in
  `<folder>/.saw-stable/held/`, noted with its commit and inode. It changes
  neither `SAW.app` nor a build already waiting for SAW to quit, and starts no
  waiter. A plain run, with no flag, still builds and swaps, for a build by hand.
- **One commit.** Both builds refuse uncommitted changes, build HEAD, and
  refuse the result if HEAD moved or changes appeared while they ran. A commit
  is its 12-character hash in both.
  `build-saw-check.sh` compiles the commit into SAW Check's page
  (`VITE_SAW_COMMIT`), and SAW Check writes it in its report as `builtFrom`.
  `--passed` lets the held build in only when the report says `passed: true`
  for the `smoke` script, the runner did not find the run hung (no
  `hung.json`), its `builtFrom` is the held build's commit (compared again
  under the lock), and the held build is the one the script put there.
  Anything else (a failed or missing report, another script, a hung run, no
  commit, another commit, nothing held, a held build changed by hand) refuses
  and changes nothing. Once let in, it swaps in as before, or waits for SAW to quit.
- **A failed check** lets nothing in: `SAW.app` stays, and so does a build an
  earlier pass left waiting for SAW to quit. The held build stays held until
  the next `--hold` replaces it. The run's folder is kept whole.
- **A passed run** removes the folder's `songs/` (the runner's copies and the
  songs the run saved) and `exports/` (about 170 MB), and keeps `report.json`,
  `pictures/` and `app-data/` (a few small files).
- Both release builds unset every Apple signing variable, from one shared
  `scripts/release-build.sh`.

## What a pass proves about the stable build, and what it does not

SAW Check is a separate build from the same commit: its own identifier
(`com.saw.app.check`) and the `check-copy` feature (ADR 152). The stable
binary that goes in is never launched by the check.

- **A pass proves** that the code at that commit, built in release from the
  same sources, plays the smoke script without failing against the real Rust
  core: the page draws, Apple's own Audio Units load, a track duplicates, save,
  open and export work, the exports' numbers are right, older projects open, a
  table reply draws, and the main screens are pictured.
- **It does not prove** anything that differs between the two builds: the
  keychain (left out of SAW Check), sound output to a device (SAW Check runs a
  silent clock), the plugin scan and the user's own plugins, the songs folder
  in `~/Music/SAW`, the real Claude (SAW Check's is scripted), the page's
  non-check paths, the identifier's own settings and channel to outside apps,
  or the stable bundle itself (its packing, its helpers beside it). Nor native
  menus, macOS panels, plugin windows, or anything heard. Those stay hand
  checks.

## Consequences

- About 10 to 12 minutes of the coordinator's time per milestone, in four
  commands, nearly all of it the two builds.
- A main that moves between the commands makes the commits differ, and
  `--passed` refuses: the coordinator starts again from `--hold`.
- Untracked files (for example an `.env.local` the page's build would read)
  are not looked for, as before (ADR 124): a commit names the tracked files.
- `--passed` does not refuse a commit older than the installed one: a pass of
  the held commit is what it asks for.
- A held build that never passes stays in `.saw-stable/held/` (one app's size)
  until the next milestone replaces it.
- Legs add their agent-checkable hand checks to the smoke script (working
  agreement), so the check grows with each milestone and a step that fails
  holds the stable copy back.
