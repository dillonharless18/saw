# 130. You choose the strip's icons and their order, kept for SAW as a whole

## Context

The strip on the right edge (ADR 125) starts with Chat, Lyrics, Lens and
Teach Your Sounds at the top and Settings at the foot. The user asked to
choose what lives there (ui-ux 61), the way SAW's toolbar is already
chosen: right-click it, Customize Toolbar…, a sheet of checkboxes with
Restore Defaults and Done (also View ▸ Customize Toolbar…). Logic Pro's
control bar works the same way (Control-click, a dialog of checkboxes,
"Apply Defaults"; Apple's Logic Pro User Guide, "Customize the control bar").
The strip also needs an order, which the toolbar does not.

## Decision

- **The same gesture and words as the toolbar.** Right-clicking the strip
  opens a one-item menu, Customize Strip…, also in View beside Customize
  Toolbar…. The sheet lists the icons at the Top and at the Foot, each with
  a checkbox, the other ways it opens, and Move Up and Move Down buttons,
  which work by pointer and by keyboard; Restore Defaults puts the starting
  set back in one step and Done closes. Each change is kept at once.
- **Kept for SAW as a whole**, in SAW's settings file under `strip`, as a
  list of icons each shown or off, in order. Not with the project: the
  strip is part of SAW, not of a song.
- **Nothing becomes unreachable.** ⌥⌘1 to ⌥⌘4 belong to the pane or window,
  not to a place on the strip: ⌥⌘2 opens Lyrics wherever its icon sits and
  whether it is on the strip or not, as a hidden toolbar control's key still
  works. Teach Your Sounds is also in View, Settings is ⌘, and in the SAW
  menu. The sheet says each icon's other way in.
- **Taking off the open pane's icon leaves the pane open**, with no icon
  shown chosen. The Lyrics and Lens lists keep their Back to chat.
- **A later SAW's new icon shows**, placed after the icon before it in the
  starting set, so the user sees it and can take it off. An icon the kept
  list names that this SAW does not know is passed over; Top and Foot stay
  apart whatever order was kept.
- **Every icon can come off**, the gear too. With none on, the strip keeps
  its width so its right-click still opens the menu.
- **Claude's version** is `set_view`'s `strip`: the icons to show, in
  order; the rest come off. Claude is told the strip in `<project_context>`
  when it is not the starting set. The words were paid for by dropping the
  per-field "Set it only when the user asks" from `set_view`, which now says
  once that each field is changed only when the user asks.

## Consequences

- The icon names live twice, in `ui/strip/stripEntries.ts` and in
  saw-core's `STRIP_ICONS`; a shared tool-input case names all five so the
  two are checked against each other.
- The strip's choice is not part of a saved layout (View ▸ Layouts); a
  layout is the project's, the strip is SAW's.
