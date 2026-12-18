# 79. A safety copy beside the song, written after a pause

## Context

Don't-lose-work ticket 12. The user chose, following Logic, Cubase and FL
Studio, that autosave is a separate safety copy offered back after a crash,
never the project itself, carrying the music and the conversation together.

## Decision

- **One file holds both.** `Autosave/safety-copy.json` holds the text
  `project.json` and the text `chat.json` would hold, inside one envelope
  (`saw-safety-copy`), written by the same whole-file write as a save. One
  file means the music and the conversation can never come back from
  different moments, and the existing readers, with their limits and
  migrations, read each part.
- **The Rust shell decides when, not the page.** A watcher thread looks once
  a second at a mark of the work: which session is open, the session's
  change point, and how many times the page has sent the conversation (it
  already sends every change to `save_chat`, which now also holds it). Every
  edit, by you, Claude or an outside app, moves the mark, so no edit path has
  to remember to ask for a copy. A mark that has stood for 3 seconds while
  the work is unsaved is copied once; work with nothing unsaved has its copy
  removed.
- **One lock orders copying and removing.** Save, New, Open and the quit
  take the same lock as the watcher, so a copy being written can't come back
  after it was removed, and after the quit the watcher writes nothing. New
  and Open remove the copy this run wrote (the copy of what was left after
  Save, Don't Save or nothing unsaved), not whatever lies at the place, so a
  copy left by a crash is still there to be offered.
- **The question is a native alert from the open path.** Opening a song and
  the reopen at launch both pass through Rust's open, so one alert there
  covers both, as the quit's not-responding alert does. "Newer" compares
  modification times.

## Consequences

- A plugin's own state is copied as the session last heard it: the copy does
  not ask plugin windows to settle, so it never waits on a plugin helper.
- Quit Anyway, after the window stops answering, removes the copy, as Don't
  Save does.
- A never-saved song's copy in SAW's own folder is checked only at launch.
