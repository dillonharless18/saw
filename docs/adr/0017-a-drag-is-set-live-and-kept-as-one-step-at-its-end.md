# 17. A drag is set live and kept as one step at its end

## Context

The mixer's master volume, pan, sends and reverb are undo steps (mixer
plan, 2026-11-26), and they are moved with sliders. A slider sends a
value on every move. If each value were an undo step, one drag would
fill the history, and Cmd-Z would walk back through it a pixel at a
time. The value must still be heard at once while dragging. The ruler's
cycle drag commits once on release, but it is not heard until then, so
it is no model here.

## Decision

- **Only a setting made to be dragged can be set live.**
  `Session::drag` takes a `LiveSetting` (`crates/saw-core/src/drag.rs`),
  not any `Command`, so a drag can never touch the notes, the tracks or
  the length, and the proposal rules of ADR 2 cannot be bypassed. The
  tempo is the first, as the test seam; each mixer setting adds its
  own.
- **Live changes go outside the history.** `Session::drag` applies the
  setting to the project at once, with no undo step and no move of the
  save point. The first live change of a drag keeps its inverse: the
  way back to where the drag started.
- **The end keeps the whole drag as one step.** `Session::end_drag()`
  records a step whose undo is that first inverse
  (`History::record`). Its redo comes from inverting it, as for any
  step, so it returns to where the drag ended. If the first inverse
  changes nothing on the project as it stands, the drag ended where it
  started: no step is recorded and nothing is unsaved.
- **One drag moves one control.** Each live change restates the whole
  of what the control sets, so only the first inverse and the latest
  change matter. A live change of another control (another setting, or
  the same setting on another track) ends the drag first and starts a
  new one. Which control a `LiveSetting` moves is an exhaustive match
  with no catch-all, so a new setting cannot be added without saying.
- **Any other change ends an open drag first.** Every `Session` entry
  point that changes the project, the history or the proposal keeps the
  drag as a step before it acts, so an undo mid-drag undoes the drag,
  and an edit mid-drag is a step after it.
- **A drag leaves an open proposal alone.**
- **Saving keeps an open drag first.** `Session::save_point` ends the
  drag, so the point saved and the project written agree.
- **An open drag that stands away from its start is unsaved**, so quit
  asks before losing it.
- Rejected: folding a run of steps into one. Every move would be a full
  step for a moment, clearing redo and moving the save point, and the
  history would need to know which steps may fold.

## Consequences

- Mute, solo and volume are unchanged: they stay outside the history
  and do not use this.
- `save_point` takes `&mut self`.
- The shell must call `end_drag` when the pointer is released or the
  slider goes away (mixer ticket 08 reports both); a drag that is never
  ended is kept by the next change.
