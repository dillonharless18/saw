# 186. The settings file tells its failures apart, and a damaged one is set aside at launch

## Context

Bug 708, from finding A of the 2026-12-28 functional-core review. SAW's
`settings.json` read a missing file, one it could not open and one that
was not valid JSON alike as "all defaults", and the next change wrote
those defaults over it with `fs::write`, which empties the file first.
Nothing held the read and the write together, and some commands that
write it (the opens and the revert, through the window layout) run off
the main thread. The file holds things the user made: saved layouts,
their colour themes, the AI apps they allowed.

## Decision

This amends ADR 53's settings file; the settings themselves are as they were.

- **Reading tells four cases apart**, in the pure `settings_read_from`:
  none yet (not found), read, damaged (not text, not JSON, or not a JSON
  object of settings) and cannot open (any other error, such as no
  permission). One field that cannot be read still falls back alone, so
  only a file that is wholly unreadable is damaged. Every reader still
  gets plain settings (`settings_in`), the defaults for the last three,
  so adding a setting is still one field, one `SettingChange` and one arm
  of `changed`.
- **What a change does is decided purely**, in `keeping(read, change)`:
  write, set the file aside then write, or refuse.
- **One lock, one way to write.** A process-wide lock is held across each
  read and each read, change and write. Writes go through
  `kept_file::text_written` (written beside, read back, renamed), so a
  write cut short leaves the old file whole.
- **A damaged file is set aside, never written over**, as
  `settings.damaged-<date>.json` (`-2` … `-99` when taken), with the
  naming the word-stress list uses (ADR 99), now in `kept_file`. SAW does
  it at launch, before anything else reads or writes the file, and holds
  one notice: SAW could not read its settings, started with the defaults,
  and where the old file is. The page asks for it once, after the reopen
  at launch, and shows it in the app's notice line after any notice the
  reopen gave. A file damaged later, by another program, is set aside
  before the next change is written, and that is logged only.
- **A file SAW cannot open is left alone**: every change is refused in
  words naming the file, and the settings read as the defaults.
- **No Claude version.** Nothing here is something the user does.

## Consequences

- A newer SAW's settings still read as now: unknown fields are passed
  over and dropped at the next write, as before.
- Should setting the file aside fail at launch, every change is refused
  until the file is moved or removed, and the notice says so.
- Ticket 07 (one set of reading rules for SAW's kept lists) can take
  `SettingsRead` and the set-aside over; the settings file has no header
  or size limit, so it fits as a list with no "newer" case.
