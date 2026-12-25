# 138. A dialog drawn deep in the page reports itself up, and Escape answers a question safely

## Context

ADR 134 made the enlarged chat picture a dialog: it reports itself up to
`App`, which counts it in `aDialogIsUp`, and it is drawn into
`document.body`. A clip's Fades dialog, drawn inside the clip strip, was
still left out, so the strip's keys, ⌘K, ⌘S, the File menu and the
window behind all answered while it was up (bugs 550). Escape did
nothing in "Save the project first?" and "Include silent tracks?"
(bugs 552).

## Decision

- **One way for a dialog drawn deep in the page.**
  `useDrawnOverTheWindow` (`ui/drawnOverTheWindow.tsx`) draws a dialog
  into `document.body` and counts it up, in one step: no other module
  draws over the window (a test holds it). The dialog is counted from an
  effect and let go once, from its close in the same event or when it
  goes, whichever comes first, so its close must take it away. `App`
  owns the count (`useDeepDialogCount`) and gives it to every dialog
  through `DialogsOverTheWindow`, which also says whether a question is
  asked over them (ADR 142). The picture and Fades both use it.
  `WindowsUp` sees them as one field, `deepDialogUp`: a dialog, not a
  sheet; the File menu stays quiet under it.
- **The keyboard goes back once the page is drawn again.** Closing Fades
  from the keyboard gives the keys back to its clip in an effect
  (`useKeysBackOnceDrawn`), after the render that lifts `inert`;
  `useKeysBackToOpener` is built on the same hook.
- **Escape answers a question with its safe answer, through the key
  rules.** With a dialog up, `anyOtherDialogOwnsKeys` turns Escape into
  `cancelQuestion`, and the shell answers no to whichever of the two
  questions is asked: Cancel for Save first, Leave Out for the silent
  tracks. Leave Out writes nothing: the folder panel comes next. A
  dialog that handles its own Escape (the picture, Fades) stops it or
  closes first, so the rule changes nothing for them.

## Consequences

- The question SAW asks before leaving was already drawn over an
  enlarged picture (layer 101 over 30, since bugs 388); a test now holds
  the order (bugs 551).
- A Tab from the leaving question can still reach a dialog under it, as
  it can reach a sheet's controls.
- "Save the project first?" asked for Claude can still come up under the
  picture or Fades (bugs 562).
- A new dialog drawn deep in the page needs no edit to `App` or
  `WindowsUp`, as long as it has the same rules as the picture and
  Fades. One under which the File menu answers would need a field of
  its own, as Save first has.
