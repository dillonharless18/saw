# 53. App settings live in a Settings window inside SAW's window

## Context

Three app-wide switches sat in the Edit menu: Ask Before Discarding a
Proposal, Undo Claude's Mix Changes, and Let AI Apps Connect behind
Edit ▸ Connect an AI App…. The Edit menu is for editing, and more app
settings are coming (the click, the theme, dictation). The user chose a
Settings window for settings that belong to SAW as a whole, with project
settings staying in the toolbar (settings 01, questions 1 and 3). This
supersedes the Edit-menu parts of ADR 10 (Ask Before Discarding a
Proposal) and ADR 38 (the Connect an AI App page).

## Decision

- **SAW ▸ Settings…** (⌘,), after About in the app menu, emits
  `open-settings`. The page shows one Settings dialog inside SAW's own
  window, as the sound settings window does (ADR 51): no second webview,
  one bridge, and it cannot fall behind SAW. Choosing it while it is open
  focuses it and opens no second one.
- Panes along a tab row: **General** (Ask Before Discarding a Proposal, and
  Undo Claude's Mix Changes, moved from Claude in settings 07),
  **Sound** (the metronome's click: volume, pitch, length and Try, from
  recording 28), **Appearance** (the theme: System, Light or Dark, from
  ui-ux 19, ADR 55), **Beatbox** (the taught sounds, beatbox 05, shown as a drum track, a kit and
  stacks since beatbox 07, kept as ADR 61 says, through `taught_sounds`,
  `start_teaching`, `stop_teaching`, `cancel_teaching`, `move_taught_sound`,
  `rename_taught_sound`, `delete_taught_sound`, `split_taught_hit`,
  `play_taught_sound`, `play_taught_hit` and `play_taught_pad`; the window
  widens while it shows), **Claude** (a second, quieter tab row since
  settings 07: **Model** holds Model, Effort, Cheaper Model for Small Jobs and
  What Claude Has Cost; **Memory** holds When a Project Reopens, Remember My
  Preferences and What Claude Remembers; it opens on Model), **AI Apps** (the
  former Connect page, whole). Only the pane scrolls, between the tab row and
  a footer holding Done. Arrow keys move between tabs; Tab goes from the tab row
  into the pane. SAW ▸ Settings… opens on General; the line after a beatbox
  take with unclear hits opens it on Beatbox.
- The Edit menu holds none of them, and no menu item carries a tick: each
  setting lives only in `settings.json`. The page reads and sets each one
  by command (`asking_before_discarding`, `undoing_claudes_mix_changes`,
  `ai_apps` and their setters). `set_asking_before_discarding` emits
  `asking-before-discarding`, so the discard prompt's Don't ask again and
  the General pane stay in step.
- A setting that cannot be written to `settings.json` is refused: the
  command returns why, the pane shows it, and the switch stays as it was.
- The core of the settings file is pure: `changed(AppSettings,
  SettingChange) -> AppSettings`. `change_settings_in` reads, applies it
  and writes.
- Text that names where a switch lives says Settings: the helper's
  `UNREACHABLE`, the allow question, mix_track's description and the
  project context's undo line.

## Consequences

- A new app setting is a field, a `SettingChange` variant, a pane row
  and a command pair.
- The window is modal: while it is open, the song's keys do nothing, as
  with the Connect page before it.
