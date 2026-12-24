# 134. An enlarged chat picture is a dialog, drawn over the whole window

## Context

A picture in the chat enlarges over the whole window: a picture the user
sent, or the one behind "Claude looked at the window" (ADR 129). It is a
modal dialog, but the app did not count it in `aDialogIsUp`, so the
strip's keys switched the right-hand pane behind it, Space, ⌘Z and the
rest reached the project, and the window behind was not `inert`
(bugs 532). Since ADR 129 the look picture stays up over Lyrics or Lens,
and Escape then gave the keys to a line that was hidden.

The same line of the keys' state left out the Save-first and the
Export-silent questions: `aDialogIsUp` counted them, but `keyOutcome`
heard only the sheets, so the project's keys worked behind them too.

## Decision

- **The picture reports itself up to the app.** The chat panel takes
  `onPictureUp` and hands it down by context (`PictureUpReport`), so a
  picture deep in an earlier entry reports the same way as the look.
  `App` counts it as `enlargingAPicture` in `WindowsUp`: a dialog, not a
  sheet. The File menu stays quiet under it, as under a sheet.
- **It is drawn into `document.body`** with a portal. The chat panel is
  inside the workspace that goes `inert` while a dialog is up; drawn
  there, the picture would go inert with it.
- **It reports "up" from an effect and "down" from its close as well.**
  The effect covers every way it goes (Clear chat, the panel drawn
  anew). The close reports "down" in the same event as it closes, so the
  workspace stops being inert in the same render; otherwise the keys
  given back to the line would land on an inert element and go nowhere.
- **Every dialog in `aDialogIsUp` keeps the app's keys** (`dialogUp` in
  `KeyState`, rule `anyOtherDialogOwnsKeys`, after the sheets' rule): no
  key reaches the project or the strip; ⌘. still stops Claude, who
  writes on behind it. The picture's own Escape closes it.
- **A sent picture gives the keys back to its thumbnail** by ADR 110's
  rule, as the look picture does to its line. This replaces ADR 129's
  consequence that closing a sent picture takes the keyboard nowhere.

## Consequences

- File ▸ Open does nothing while a picture is up, so a project cannot
  open behind it.
- A clip's Fades dialog is still left out of `aDialogIsUp` (bugs 550).
