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
- Panes in a list down the left of the box (a tab row until ui-ux 56):
  **General** (Ask Before Discarding a Proposal, and
  Undo Claude's Mix Changes, moved from Claude in settings 07),
  **Sound** (the metronome's click: volume, pitch, length and Try, from
  recording 28), **Appearance** (the theme: System, Light or Dark, from
  ui-ux 19, ADR 55, headed Brightness since ui-ux 51; and the gallery
  of colour themes, from ui-ux 51, ADR 107), **Claude** (What Claude Has Cost first, then Model,
  Effort and Cheaper Model for Small Jobs), **Claude's Memory** (When a
  Project Reopens, Remember My Preferences and What Claude Remembers; a tab
  of the Claude pane from settings 07 until ui-ux 56) and **AI Apps** (the
  former Connect page, whole). Under them, past a line, the list ends in
  **Teach Your Sounds…**, which is no pane: it closes Settings and opens the
  Teach Your Sounds window (ADR 111). The taught sounds were a seventh pane,
  Beatbox, from beatbox 05 until ui-ux 59.
- The box is one size on every pane, 860 by 680, and shrinks only to fit a
  smaller window; no pane widens it (ui-ux 56; the user chose this shape
  from spike 54). The pane's name is the title. Only the pane scrolls,
  between the title and a footer holding Done, and a pane longer than the
  box shows it with a scroll bar SAW draws itself, because the Mac's own
  hides until the pane is scrolled. The room for that bar is kept on every
  pane, so a pane's words sit in the same place whether it scrolls or not.
- The list is a vertical tab list: Up and Down move through it and wrap,
  Home and End go to its ends, and Tab goes from the list into the pane. The
  keyboard starts on the chosen entry. The chosen entry has heavier words
  and an edge as well as its tint, so colour alone never says which pane is
  open. SAW ▸ Settings… opens on General. Tab goes from the list to
  Teach Your Sounds… and from there into the pane.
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

## Note, 2026-12-24 (ui-ux 60)

Settings no longer dims SAW behind it, so a colour theme tried on in the
gallery shows true on the real window. It still blocks the window until
Done: its cover stays over the window but paints nothing
(`.dialog-backdrop.leaves-the-window-true`). Every other dialog keeps
its dim. With no dim to set it apart, the box has an edge in `--border`,
which the contrast check (ADR 100) holds at 3 to 1 against every panel
colour in every theme, and a shadow in `--raised-shadow`, which suits
any colour theme and is on `SAME_IN_EVERY_THEME` (ADR 102).
