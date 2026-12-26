# 157. Leaving a song is checked by a property test against a plain model

## Context

Guardrails 06, from spike 04 (Draft A). Leaving a song (Open, New, Revert, Quit) has had eight holes, each an order of steps nobody thought to try: a change made while a panel or alert was up, as the song settled, or just before the swap. Each fix added a test for its one order. The user approved `proptest` 1.12.0 as a test-only dependency on 2026-12-25.

## Decision

`src-tauri/src/files/leaving_never_drops_a_change.rs` draws random lists of up to 20 steps and runs each list on the real shell and on a plain model, `src-tauri/src/let_go/reference.rs`. The model holds sets of change numbers: made, in the session, held in plugin windows, saved, let go. The rule: once a song is left, every change made was saved or let go; it is asserted at every leave and quit. After every step the test also compares what the shell did (left, asked first, quit, asked before quitting, unsaved, and the session's tempo, since every change sets a tempo of its own) with the model.

- **Steps:** an outside app's edit, a knob turned in a plugin's window, one look by the plugin watcher, save, quit, leaving for Open, New or Revert with or without Don't Save, the choice (folder chosen, Create or Revert pressed), and the end of the other song's read. Steps drawn while a panel, dialog or alert is up, or while the other song is read, run inside the shell's own closures (`LetGo::through_an_open`, `through_a_new`, `reverted`). A step that cannot happen then does nothing. A case ends when the song is left or SAW quits.
- **The checks are the commands' own.** The parts of Open, New and Quit that need no `AppHandle` are functions the commands and the test both call: `LetGo::opening_once_settled` and `making_new_once_settled` (settle, then the page's let-go checked at the settle and at the swap) and `quit::quitting_needs_the_page_to_ask`. Breaking the check in any of them, or the settle before it, fails the test; that was tried for Open's and New's swap, Open's settle, Quit's settle, Quit's let-go and Revert's check (bug 457).
- **A plugin's window is a stand-in.** The fake helper is a real process that turns its one knob a while after its window opens, and only integration tests can find its program, while the shell's leaving code is crate-private. So the test builds `PluginHelpers` with `with_windows_beside`, giving it `FakeWindows`, the receiving end of a channel the test turns knobs into; `window_edits` hands over what came down it, through the same `WindowsBesideTheHelpers` seam the app's `PluginHelpers::new` fills with none. A swap leaves them there, as it leaves a helper the new song still plays (bug 634); every case ends at the swap that leaves, so the test never looks at them after it. The look, the settles, the save and the swap above it are the real shell. The watcher's one look is `plugin_tracks::window_edits_looked_at`, which the watcher thread calls.
- **The cases share one scratch song folder,** saved into by earlier cases; what is on disk does not change the rule, and Revert takes the newest backup.
- **Each run draws its seed** and prints it on a failure with the shortest list; `SAW_LEAVING_SEED=<n>` runs that list again. No regression file is written (`failure_persistence: None`).
- **A known bug is a separate test.** Bug 459 (the swap does not take what the plugin windows hold): in the main test, at a swap with knob turns still in the windows, the model checks as today's shell does, without taking them, and only those knob turns are excused from the rule; the swap still runs and is compared. `known_bug_459_…` runs without that stop and must find a list that drops only knob turns, once over every way to leave and once over Open and New alone. Fixing 459 makes it fail on purpose.
- The reopen at launch is not a step: what launch should do with an edit made before it finishes is the user's to decide (bug 458).

Considered and not taken:
- **A fixed seed.** Repeatable without printing, but the same 256 lists every run; a drawn seed covers more over time and prints what repeats it.
- **The fake helper process in an integration test.** Its knob turns once and in its own time, and the swap, the checks and `LetGo` are not public.
- **Quint** (spike 04, Draft B): optional, not approved; the model here is Rust beside the code it describes.

## Consequences

- 256 lists of up to 20 steps in about 1 to 1.6 s alone and about 3 s inside the Rust suite; the known-bug test well under that, as it stops at its first find (measured on this Mac, 2026-12-26).
- A new way into the swap needs a step here, or the test cannot see it. A model is as good as its list of steps.
- With Revert's check undone (bug 457) the main test fails every run, with `[Leaving Revert, OutsideAppEdits, Chosen]` or as short.
