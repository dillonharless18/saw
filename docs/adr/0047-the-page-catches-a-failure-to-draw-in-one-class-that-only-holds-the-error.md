# 47. The page catches a failure to draw in one class that only holds the error

## Context

Bugs ticket 90. An error thrown while React draws SAW's page unmounted the
whole tree and left the window blank. SAW's code builds behaviour by
composition and never extends classes, but React catches such errors only
in a class component (`getDerivedStateFromError`); it has no hook for it.
`react-error-boundary` would wrap the same class as a new dependency.

## Decision

- **`CatchPageFailure` (`ui/PageFailed.tsx`) is the one class the page
  extends,** around `<App>` in `ui/main.tsx`. It holds only what it caught
  and chooses between its children and the message; a function component
  draws the message. Nothing extends it.
- **The way on is Reload,** a fresh page. The music is held by the shell
  and comes back as at startup; the conversation since it was last saved is
  held only by the page and is lost, and the message says so.
- **It catches what unmounts the tree:** errors while drawing, in lifecycle
  methods and in effects. Errors in event handlers, promises and timers
  never blanked the window and still go to the notice as before.

## Consequences

- With `<App>` gone, nothing answers the shell's `quit-requested`, so Quit
  falls to the native alert of ADR 10 after five seconds. If the page fails
  while its own quit prompt is already on screen, it has already told the
  shell the prompt is up, and no native alert follows for that quit (the
  gap ADR 10 records).
- A page whose script runs but which has stopped painting throws nothing
  and is not caught here (bugs ticket 91).
- Another class component needs its own ADR.
