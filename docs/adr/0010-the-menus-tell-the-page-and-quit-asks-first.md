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
- Closing the only window quits at once when nothing would be lost.
  Otherwise the shell emits `quit-requested`, keeps the app open, and the
  page calls the `quit` command once the user has answered its prompt
  with Don't Save. After Save it calls `quit_if_saved` instead, which runs
  the same check again and quits only if nothing is unsaved, so an edit
  that landed after the save (an outside app's, or a tool call in flight)
  keeps the prompt up rather than being lost (bugs 35). If
  that event cannot be sent, no one could answer the prompt, so the shell
  quits at once, unsaved work and all.
- The app menu keeps the stock Quit (⌘Q), which sends `terminate:`. It
  and macOS's own quit requests (the Dock's Quit, and logging out,
  restarting or shutting down, which arrive as the quit Apple event) all
  go through the same check and the same `quit-requested`, by
  `applicationShouldTerminate:` added to tao's app delegate class, which
  answers `NSTerminateLater` while the prompt is up. SAW must never call
  `terminate:` from inside a Tauri callback: Tauri's event proxy, and
  with it the save panel, stalls until it returns (seen in ticket 08's
  spike).
- The page tells the shell its prompt is on screen (`quit_prompt_shown`,
  sent once the prompt has been drawn: two animation frames after React
  puts it on the page, because a frame's callback runs before that frame
  is painted). If it has not within five seconds
  (`PAGE_MUST_SHOW_THE_PROMPT_WITHIN`), the page is taken to be blank,
  crashed or hung, and the shell asks in its place with a native warning,
  "SAW's window is not responding", whose Quit Anyway and Don't Quit are
  the same answers as the page's (ticket bugs 89). Only the prompt's
  showing has a time limit: the user may take as long as they like to
  answer it. The page's answer, even a late one, closes the alert's
  turn: the alert, which cannot be taken down, then does nothing, and an
  alert from an earlier quit never answers a later one. The page's
  prompt, if it shows after the alert was answered, is the user's choice
  again: its Don't Save quits. WebKit runs animation frames from its
  rendering updates, so a page whose script runs but which has stopped
  drawing never tells the shell, and the native warning shows (bugs 91).
  WebKit also pauses them while the window is hidden or fully covered:
  the shell brings the window forward before asking, but if it still
  does not reach the screen within the limit (another app's full-screen
  Space, for one), a healthy page gets the native warning too, and its
  own prompt shows once the window does. A page whose frames run but
  whose drawing never reaches the screen (a compositor fault) is still
  not caught (bugs 90, 91). A recovery copy saved by the shell was the other way considered; SAW has none, and
  choosing where it goes and how it is offered back is a feature of its
  own.
- Before that check, a take still recording is ended and kept, as Stop
  keeps it (recording 17): the shell stops the engine and waits, five
  milliseconds at a time and at most a second, until the take has joined
  the project, so the prompt counts it. New and Open do the same through
  `settle_before_leaving` when the page sees a take underway. If the
  audio thread does not answer within the second, the check goes on
  without the take.
- If macOS gives up waiting during a log-out, SAW is not told. It keeps
  the prompt up and loses nothing, and the late answer is still its one
  reply. That macOS then calls the log-out off, and that a late yes still
  quits SAW, is how AppKit's `NSTerminateLater` is meant to work; it is
  not yet seen, and the ticket's hand checks confirm it.
- Nothing in SAW opts into sudden or automatic termination, which would
  let macOS end it at log-out without asking. A test pins SAW's own
  `Info.plist` to that; the bundler's defaults and runtime calls are not
  covered by it.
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
  Superseded by ADR 53, which moves the switch out of the Edit menu into
  the Settings window's General pane; the file and the event stay.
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
- Off macOS there is no `applicationShouldTerminate:`, so the stock Quit
  there quits without asking; only closing the window asks.
