# 59. A layout is kept with the project, saved layouts with SAW

## Context

Settings 05 lets the user save the view choices they make, under a name, and
apply them in any project. The user decided (2026-12-14, settings 02's
answers) that the current layout is kept per project and reopens with it, that
saved layouts can be applied in any project, and that a new project starts
with the layout last used. Until now the toolbar's hidden controls and the
Song map, Sound menus and Show other tracks switches were kept with the
project, but the track-head parts were kept for SAW as a whole (ADR 54).

## Decision

- A **layout** is one core value, `Layout`: the toolbar's hidden controls,
  the track-head parts shown, `others_shown`, `clips_shown` and
  `sound_menus`. The project holds every part, so the track-head parts move
  into the project file as `track_heads`, left out when every part shows.
- Applying a layout sets every part at once, marks the project Edited and is
  no undo step, as each part's own switch does.
- Saved layouts are a list in `settings.json`, `layouts`, each a name and a
  layout. The layout last used is kept in the same file, flattened, so its
  keys `toolbarHidden` and `trackHeads` are those an older SAW wrote. Every
  change of a part in the window, by hand or by Claude, and every project
  opened, keeps it; a new project takes the window's, and the launch project
  the one kept.
- A layout is read part by part: a part it does not name, or cannot read,
  takes its default, and a part or control a newer SAW names is passed over.
  A saved entry with no name is passed over.
- Names are trimmed, not empty and unique whatever their case. Saving,
  updating, deleting and finding are pure functions over the list
  (`saved_as`, `updated`, `deleted`, `named`); the menu, the file and the
  dialogs are the shell.
- View ▸ Layouts lists each saved layout (choosing one applies it), then
  Save Layout As…, and Update Layout and Delete Layout as submenus of the
  names, so no "current layout" needs tracking. Delete asks first. Apply and
  Save As go to the page, which applies and shows the result or asks for the
  name; Update and Delete change only SAW's list and are done in the shell.
- View ▸ Track Heads now ticks the project's parts: a choice there goes to
  the page, which flips the part in the project, and the page ticks the menu
  from whatever project it shows.
- Claude applies a saved layout by name with set_view's `layout`, applied
  before the other fields of the same call. With `layout_action` it also
  saves, updates or deletes one, as the user does in the menu (the working
  agreement: anything by hand, Claude too); those run after the call's other
  fields, so they keep the change just made. Claude's delete does not ask
  again: the user asked Claude for it.
- The project file keeps the track-head parts snake_case
  (`{"pan", "send", "notes_behind"}`), as the rest of that file;
  `settings.json` keeps them camelCase, as the rest of that file.

## Consequences

- ADR 54's "kept for SAW as a whole" no longer holds for the track-head
  parts; the rest of it does.
- A new part of the view a layout should hold is a field of `Layout` and of
  the project, with a default, and it is saved, applied and kept as last used
  with no further code in the shell.
- The arrangement view's choice joins the layout once it exists.
- The pane widths joined it so (ui-ux 43): `pane_widths`, the track list's
  and the chat's widths in pixels, each brought within its pane's least and
  most width as it is read or set, and left out of the project file at the
  widths as built.
- The song map's height joined it so (ui-ux 44): `song_map_height`, the most
  the map grows to in pixels, a field of its own beside `pane_widths` rather
  than in it, since it is a height; brought within its least and most as it is
  read or set, and left out of the project file at 132 px as built.
- Upgrading loses the track-head parts hidden for SAW as a whole once: a
  project saved before this has no `track_heads`, so it opens with every part
  shown, and opening it keeps that as the layout last used. Accepted, as the
  parts are one View ▸ Track Heads choice away, rather than reading an older
  file's missing parts from `settings.json`.
