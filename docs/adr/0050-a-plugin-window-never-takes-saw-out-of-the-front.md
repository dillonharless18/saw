# 50. A plugin window never takes SAW out of the front

## Context

A plugin's window belongs to its plugin helper, a separate process that
launches as an accessory app (bug 93). Opening the window activated the
helper. An accessory app has no menu bar (Apple, `NSApplication.ActivationPolicy.accessory`),
so while a plugin window was in front SAW's menu could not be used, and
every key went to the helper, so Space no longer played (bug 101).

## Decision

- **The window is a non-activating panel.** It is an `NSPanel` with the
  `nonactivatingPanel` style, which can become the key window without
  activating its app. The helper never activates itself, so SAW stays
  the active app and its menu bar stays clickable.
- **The helper hands SAW the keys it wants.** Keys still go to the key
  window, the plugin's. Before the plugin sees a key-down, the helper
  sends SAW Space (when the plugin is not taking text) and every ⌘ chord
  (except ⌘C, ⌘V, ⌘X, ⌘A and ⌘Z while it is), as a `pressed` line on its
  channel. The plugin never gets those.
- **The page decides what a key does.** SAW passes each press to the page,
  which runs it through the same rules as a key typed in SAW
  (`keyOutcome`), with the target counted as text entry when the plugin
  was taking text.
- **Taking text means the window's first responder is an `NSText`**: a
  Cocoa text view, or the field editor of a text field.

## Consequences

- A plugin that draws its own text box in a single custom view is not
  seen as taking text, so Space plays instead of typing there.
- Menu shortcuts the page does not handle (⌘Q, ⌘H, ⌘M, ⌘W) do nothing
  from a plugin window; the menu itself works by clicking.
- A plugin that activates its own process (some do, for a file dialog)
  takes the menu bar for as long as it stays active.
- A ⌘ chord on a key the page names differently from AppKit (an arrow,
  Delete, Return, Escape) stays with the plugin.
- The helper keeps the key-down it sends SAW, but the plugin still sees
  its key-up, a release with no press; plugins ignore that.
- Keys are polled from the helpers every 10 ms on their own thread, apart
  from the quarter-second watcher for window edits, so Space plays
  without a noticeable lag.
- Posting keys into SAW's process as events was ruled out: it needs
  macOS's Accessibility permission.
