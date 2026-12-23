# 98. While a project opens, the shell holds what was let go, and Quit asks only about the rest

## Context

Quit asks the page whenever the shell holds unsaved work (ADR 10). While
File ▸ Open runs, the shell holds two sessions in turn: the project
being left, until the opened one is swapped in, then the opened one
while its plugins start. The loading screen covers the window through
both. After Don't Save the project left is still unsaved, so a quit
asked about work the user had already dropped, and the page drew its
prompt inside the part of the window the loading screen makes inert
(bugs 388). The opened project can be unsaved too: one brought back
from its safety copy, or from a backup, is marked unsaved (ADR 79, 82).

The user's decision (2026-12-22): quit at once when the only unsaved
work is the project already let go with Don't Save; anything else asks
where it can be seen.

## Decision

- **The page says the work was let go.** Only the page sees the click on
  Don't Save, so `open_saved_project` takes `unsaved_let_go`. The leave
  prompt's go-ahead carries `unsavedLetGo`, true only after Don't
  Save.
- **The shell holds what that was, for the length of the open.** When
  the command starts, before the folder panel, the shell reads what it
  holds as a value (`let_go::Work`): how many sessions have been swapped
  in, the music's change point, and whether a conversation waits for a
  first save. From the folder being chosen until the open returns,
  `LetGo` holds that value; it is cleared however the open ends, a panic
  included.
- **Quit asks nothing only on an exact match.** A quit goes ahead
  without asking when there is unsaved work and it is exactly the value
  held. A session swapped in, a change made after Don't Save, a
  conversation that starts waiting, an open that has ended, or work the
  page never asked about all differ, so they ask.
- **A quit that does ask is answered over the loading screen.** The
  leave prompt is drawn after the loading screen, outside the inert
  part of the window, and above it. While the loading screen shows it
  names the project opening. Its Escape still cancels; every other key
  stays kept from the project behind.

## Consequences

- A quit while Open's folder panel is up asks as before: nothing is
  held until a folder is chosen.
- Revert needs no flag. Its loading screen first shows after the swap,
  when the song brought back is the one held, and that one asks.
- Save from the prompt over the loading screen is refused until the
  open ends ("Another save or open has not finished yet"): a project
  half opened cannot be written.
- If the shell asks about the project left rather than the one opening
  (it changed after Don't Save), the prompt still names the one opening.
  The page cannot tell the two apart, and the open drops that work
  either way (bugs 411).
- A fader drag still held through Don't Save is not part of the change
  point, so dragging on after it would not be seen as a change.
- When the cover lifts, the keyboard goes back to where it was before
  the cover came, unless something has it then: it is never taken from
  a prompt still up, and a prompt cancelled after the cover has gone
  puts it nowhere, as any other prompt does.
