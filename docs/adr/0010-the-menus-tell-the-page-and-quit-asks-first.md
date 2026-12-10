# 10. The menus tell the page, and Quit asks first

## Context

The macOS menu bar belongs to the shell, but whether a File command can
run now (a dialog is up, Claude is answering, there are unsaved changes)
is known only to the page. The stock Quit item, the Dock's Quit, and
logging out, restarting or shutting down all reach macOS's `terminate:`,
which quits past the unsaved-changes prompt unless the app's delegate
answers `applicationShouldTerminate:`. Panels to choose files could be
opened from either side.

## Decision

- The File menu's New, Open, Save and Save As are the shell's own items
  (`FILE_MENU_ITEMS`), put at the top of the stock File menu, or in a File
  menu of their own straight after the app menu, with no separator at its
  foot. Choosing one only emits `file-menu` with the item's id, the
  `FileMenuItem` of `ui/bridge.ts`. The page does the work, as it does for
  the same shortcuts.
- The stock Quit, the app menu's last item, is replaced by one of the
  shell's own (`quit`, "Quit SAW", ⌘Q). Choosing it, or closing the only
  window, quits at once when nothing would be lost. Otherwise the shell
  emits `quit-requested`, keeps the app open, and the page calls the
  `quit` command once the user has answered its prompt. If that event
  cannot be sent, no one could answer the prompt, so the shell quits at
  once, unsaved work and all.
- macOS's own quit requests (the Dock's Quit, and logging out,
  restarting or shutting down, which arrive as the quit Apple event) go
  through the same check. The shell adds `applicationShouldTerminate:` to
  tao's app delegate class. With nothing unsaved it answers
  `NSTerminateNow`. Otherwise it emits `quit-requested`, brings the window
  forward, answers `NSTerminateLater`, and replies once the page calls
  `quit` (yes) or `call_off_quit` (no). A request that arrives while one
  waits asks nothing new and only brings the window forward again. SAW
  must never call `terminate:` from inside a Tauri callback: Tauri's
  event proxy, and with it the save panel, stalls until it returns.
- If macOS gives up waiting during a log-out, restart or shut-down, it
  calls that off and says SAW stopped it. SAW keeps the prompt up and
  loses nothing; the late answer is still its one reply, so Save or
  Don't Save then quits SAW and Cancel keeps it open. Nothing in SAW opts
  into sudden or automatic termination, which would let macOS end it at
  log-out without asking; a test pins `Info.plist` to that.
- The Edit menu ends with the shell's checkable **Ask Before Discarding a
  Proposal** (`askBeforeDiscardingAProposal`), after a separator, or sits
  in an Edit menu of its own after File. It is app-wide, not per project,
  and kept in `settings.json` in the app's config folder, beside the
  last-project marker; a missing or unreadable file means on. Its tick is
  the setting for a launch: choosing it writes the file and emits
  `asking-before-discarding` with the new value, and the page reads the
  tick at start (`asking_before_discarding`) and turns it off from the
  prompt's Don't ask again (`set_asking_before_discarding`). Claude has no
  way to change it (the user, Q16), an exemption from Claude's version.
- If the stock menu does not have the shape expected (a Tauri upgrade can
  change it), the shell prints a warning at launch, because a missed
  replacement would only show as lost work.
- File panels are opened by the shell only. The web side is granted none
  of the dialog plugin's commands (`capabilities/default.json` has
  `core:default` alone), and the page asks for a save or an open through
  the shell's commands.
- The save panel starts in `~/Music/SAW`, made on the first save; if it
  cannot be made the panel starts wherever macOS puts it. The panel adds
  the `.saw` ending itself; when it has not, the shell adds it, and
  refuses a folder already there by that name, since the panel asked
  about replacing the name as typed, not that one.

## Consequences

- A menu item and its shortcut always do the same thing, decided in one
  place, the page.
- The menu ids and event names are part of the bridge and are pinned by
  the shell's tests.
