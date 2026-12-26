# 104. The shell asks first before a swap drops unsaved work no one was asked about

## Context

Leaving a project for another one asked about unsaved work once, in the
page: before the folder panel for File ▸ Open, before the dialog for
New. The shell then swapped the new session in with no check of its
own. Between the page's check and the swap, the folder panel or the New
dialog can stay up for any length of time, the other song's safety copy
can be offered, and its file and audio are read. A change that reached
the shell in that time was dropped without a word: an outside AI app's
edit, a knob turned in a plugin's own window, or a change the page had
not seen when it checked (bugs 411). Quit already had a check in the
shell for the last of these (ADR 10).

The shell knows what the page let go with Don't Save, as a value
(`let_go::Work`, ADR 98).

## Decision

- **The swap itself asks.** `replace_session_telling` takes a `leave`
  check and calls it under the session and where-saved locks, before
  anything is stopped or replaced, with what the shell holds then
  (`let_go::Standing`: the work, and whether it is unsaved). Nothing
  can change the session between that check and the swap.
- **The rule is one pure function.** A swap goes ahead when nothing is
  unsaved, or when what is unsaved is exactly the work the page let go.
  Anything else answers "ask first" (`LetGoByThePage::or_ask_first`).
- **Open and New ask; the others leave whatever stands.** The check's
  error type is the caller's, so the reopen at launch, Revert and the
  tests pass `whatever_stands` and keep plain errors, and only Open and
  New can be told to ask first.
- **An earlier check, once things are settled.** When the folder is
  chosen, or Create is pressed, the shell first keeps a running take
  and counts what plugin windows changed (the step Quit and the page's
  own check use), then asks the same rule. So the usual late change is
  asked about before the other song is read, its safety copy offered,
  or the loading screen shown.
- **The page asks, with the question it already asks.** The command
  answers `{ askFirst: <the song as it stands> }` in place of the
  opened project. The page shows that song and puts up the unsaved
  prompt, unchanged.
- **What was chosen is carried through the question.** The shell keeps
  the folder it asked about and `open_chosen_project` opens it with no
  second folder panel; the page keeps the New dialog's choice and makes
  it again. Each go-ahead runs under the same checks, so a further
  change asks again.
- **New's let-go is noted before its dialog.** The dialog sits between
  Don't Save and the swap, so the page tells the shell when it goes
  ahead to the dialog (`leaving_for_new`), every time, and the shell
  holds what was let go then.

## Consequences

- A quit asked while a song is opening, about a song that changed after
  Don't Save (ADR 98), no longer loses that work when the open ends:
  the swap is refused, the loading screen lifts and the prompt then
  names the song still open. A quit's prompt stays up in place of the
  open's; cancelling it leaves the open not done.
- `new_project` and `new_from_demo` run off the main thread, because
  keeping a take can wait up to a second.
- A knob turned in a plugin's own window after the settle, and not yet
  picked up when the swap happens, is still dropped: settling takes the
  session lock, so it cannot run under it. The watcher looks every
  quarter second, so that is the most that can be lost (bugs 459).
  Amended by ADR 164: the swap takes the window edits that reached SAW
  before it checks; only a turn still in an open step is dropped.
- What was let go is read when the command reaches the shell, not when
  the page drew its prompt, so a change landing in the milliseconds
  between counts as let go (as in ADR 98).
- An open refused at the swap has already forgotten the safety copy of
  the song left (it must go before the other song's is offered); the
  watcher writes it again after its usual pause. If the other song's
  safety copy was offered and taken with Use It, it is offered again
  when the folder is opened after the answer; turned down, it is gone
  and is not offered again.
- Cancel at New's question goes back to the New dialog, drawn afresh
  with its usual meter.
- Revert asks in its own alert and the reopen at launch asks nothing;
  both still leave whatever stands at the swap (bugs 457, 458). Amended by ADR
  133: Revert now checks at the swap and asks its own alert again; only
  the reopen at launch still leaves whatever stands (bug 458).
