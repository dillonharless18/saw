# 61. Taught sounds are kept in SAW's own folder, with their clips

## Context

Beatbox decision B4 makes the sounds you teach SAW's, not a track's or a
project's: one set serves every project, and changing it never rewrites drums
already recorded. B10 keeps the short clips you teach with, so each sound can
be played back. The core holds taught sounds as a value, `TaughtSounds`, whose
ids never repeat (beatbox 02).

## Decision

- Taught sounds live in SAW's own folder, the app config folder that holds
  `settings.json` (`files::config_folder`; on macOS the same folder as the app
  data folder), under `taught-sounds/`. Nothing about them is in a project.
- `taught-sounds/taught-sounds.json`, format `saw-taught-sounds`, version 1 (2 since ADR 62),
  holds the next id and each sound's id, pad (by its name, `"closed hat"`)
  and examples. It is one of `storage`'s file kinds, so it is read with the
  same header, version and size checks, written beside its place and moved
  in, and checked to read back as it is before it is written.
- Each clip is `taught-sounds/clips/<id>/<n>.wav`, mono 32-bit float, so it
  reads back exactly. Clips are found by their sound's id, not listed in the
  file: ids never repeat, so a folder belongs only to its sound. Keeping
  clears the folders of sounds the file does not hold, before and after it
  writes, so a folder left behind is never taken up by a new sound.
- A missing file is nothing taught. A file SAW cannot read, or one a newer
  SAW wrote, is nothing taught, with words saying so, and is left as it is:
  keeping refuses while it is there, rather than writing over it.
- The JSON form is in the core's `storage`; the store, which also writes the
  WAVs, is in the engine (`taught_sounds_in`, `keep_taught_sounds`,
  `clips_of`) and takes SAW's folder as a path.
- Claude has no tool that reaches them (B11).

## Consequences

- An older SAW run after a newer one cannot teach until the newer file is
  gone; the user's sounds from the newer SAW survive it.
- On Linux the config and data folders differ; SAW uses the config folder
  for both its settings and its taught sounds.
