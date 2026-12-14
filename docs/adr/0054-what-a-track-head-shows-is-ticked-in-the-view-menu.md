# 54. What a track head shows is ticked in the View menu

## Context

Ticket ui-ux 06 lets the user hide a track head's pan knob, reverb send
knob and notes-behind switches, so more tracks fit in the column. The
user chose a View ▸ Track Heads submenu for this, kept for SAW as a
whole (2026-12-14), and Claude can set the same parts through
`set_view`. ADR 53 says no menu item carries a tick and that every app
setting is a row in the Settings window. These are view choices, made
while looking at the tracks, not settings visited once.

## Decision

- `settings.json` holds `trackHeads` (`pan`, `send`, `notesBehind`, each
  shown unless set to false). A file from before, or one that cannot be
  read, shows every part.
- **View ▸ Track Heads** holds one ticked item per part. A choice there
  flips that part, writes it, ticks the item and emits `track-heads`.
  The page reads them with `track_heads` and sets them with
  `set_track_heads`, which ticks the menu too, so Claude's changes and
  the menu stay in step.
- They have no row in the Settings window. ADR 53 still holds for every
  other app setting: a view choice that lives in the View menu is the
  one exception, and it may carry a tick.
- Flipping and choosing are pure (`flipped`, `part_chosen_by`,
  `changed`); the menu, the file and the event are the shell.

## Consequences

- A new part a track head may hide is a field of `TrackHeads`, a `Part`,
  a row of `PARTS`, a `set_view` field and its place in `TrackToolsLine`.
- The clips strip keeps its own project-level Show clips switch and is
  not in this menu. It has since left the track heads for the song map
  (ADR 56), which that switch, now named Song map, shows.

## Amended 2026-12-14 (ui-ux 33)

The notes-behind switches have left the head for the track's own menu,
opened by a right-click, Control-click or Shift-F10 on the head. The
`notesBehind` part, its View ▸ Track Heads item and Claude's
`notes_behind_switches` now decide whether that menu offers the two
switches. The Pan and Send parts still show or hide their knobs on the
head's tools line, which is drawn only when one of them is shown, so a
new part a head may hide takes its place in `TrackToolsLine` or in
`TrackMenu`.

## Amended 2026-12-14 (ui-ux 35)

The user wanted the two notes-behind switches one click away again:
"I liked how easily accessible the buttons were, they just looked funny
and weren't placed well." They are back on the head, on a line of their
own after the knobs' line, captioned Notes and worded "On others" and
"Others here". The `notesBehind` part, its View ▸ Track Heads item and
Claude's `notes_behind_switches` once more show or hide them on the
head. The track's menu offers them whenever there are other tracks,
whatever the part says, so hiding them from the head never takes them
away. The menu no longer depends on any part: a new part a head may
hide takes its place on the head, in `TrackToolsLine` or on a line of
its own like `BehindSwitches`.

## Amended 2026-12-14 (settings 05)

The track-head parts are kept with the project, as part of its layout
(ADR 59), not for SAW as a whole. `settings.json`'s `trackHeads` now holds
the parts of the layout last used, for a new project. A View ▸ Track Heads
choice goes to the page, which flips the part in the project and ticks the
menu from the project it shows; the `track_heads` command and the
`track-heads` event are gone.
