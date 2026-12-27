# 11. A transform proposes every note it was asked about

## Context

Claude can change notes that exist without writing them out again: move
their pitch (transpose), their start (quantise, move), their length (set,
scale, change by an amount, snap the end to the grid) or how hard they are
played (set, scale or change the velocity by an amount). It names the
notes either as a selection (`TransformTarget::Notes`) or as the notes of
one track that start in some bars (`TransformTarget::Bars`). Some of those notes may already be as the
transform would leave them, a note may sit in a clip that plays in several
places, and a drum track's notes are hits on pads, not pitches.

## Decision

`Project::transformed` in `crates/saw-core/src/transform.rs` works the
transform out as a `Variation`, which `Session::transform_notes` proposes
like a write or a copy (ADR 2). It opens a proposal of its own, in place
of any proposal that is open, with the plain label, so a plain write may
join it afterwards.
Amended by ADR 179: SAW's assistant's transform joins the open proposal
as a write does, and one transform carries several operations.

- **Every note asked about is in the proposal.** Each one is taken away and
  its transformed self put back, the ones the transform leaves as they are
  included. What is proposed, and what accepting hands back to be
  selected, is the whole of what was asked about, so a further request
  about "these notes" still means all of them. Notes that were not asked
  about take no part. When no note would change at all, nothing is
  proposed (`NothingToChange`).
- **A note is transformed once.** A note in a clip that plays in several
  places is one note, taken where it is first heard among those named. A
  quantise moves it by the shift its clip's note gets, the same in every
  place the clip plays, by the rule of `Command::QuantiseNotes`.
- **A move stays inside the note's own clip,** as a note moved by hand
  must, and so moves it in every place the clip plays. It may not go
  before the start of the project or to or past its end.
- **A transform never makes a note silent.** A set or scaled velocity is 1
  to 127; a note at velocity 0, written as `v0` or read from a file, is not
  scaled and stays silent. A length is never made shorter than one tick. Scaling
  rounds to the nearest whole value, halves upward.
- **On a drum track,** a transpose is refused (a hit is a pad, not a
  pitch) and so is any change of length (the pad sounds the same however
  long the note). Moves, quantising and velocity are allowed, and so is
  `ShiftPad`, which moves each hit a number of pads along the kit's list of
  pads, never by pitch, and is refused for a hit it would take past the top
  or bottom pad. On a track of pitches `ShiftPad` is refused (its notes are
  on no pads).
- `ChangeLength` is what dragging a note's end does: each note longer or
  shorter by the same number of ticks.
- `SnapEnds` moves each note's end, from its own end, to the nearest line
  of the step, by the rule quantise uses for a start
  (`nearest_step_within`), the range being after the note's start; the
  start stays. An end whose nearest line is on or before the start goes to
  the first line after the start, so no note loses its length. The range
  has no end: unlike a quantised start, an end may land past its clip or
  the project, as `ChangeLength` and a drag may take it. The line is found
  where the note is first heard among those named, as a drag works from
  the end the user grabbed, not from the clip's first placement as
  quantise does; in a meter whose bar is not a whole number of steps, a
  clip played in two places gets the length its named hearing needs.
  Dragging an end by hand lands the grabbed end on the nearest line and
  moves every selected end by that amount; `SnapEnds` works each note out
  on its own.
- `ChangeVelocity` is what Option-Up and Option-Down do (`louder()` in
  `ui/pianoRoll/editing.ts`, of which the core keeps its own copy): each
  note louder or quieter by the same amount, stopping at 1 or 127. A note
  already beyond a limit, a velocity 0 from a file, is not pulled back by
  a step the other way: quieter leaves it silent, louder makes it sound.
- What is wrong with the request itself (a step, velocity, length or
  percent of nothing) is said before anything about the notes, even where
  there are none.

## Consequences

- The refusals are worded for Claude (ADR 3) and pinned word for word in
  `tests/all/transform.rs`.
- A transform's part spans whole bars, from the bar of the earliest start
  to the bar of the latest, before or after the change.
- A transform never adds notes, so it can never be refused for gaining
  too many.
- An outside app's transform joins the app's open proposal when the app
  has not finished it (mcp-native 05). It is worked out on the music as
  proposed (the open plain variation applied), and what it leaves in the
  whole bars it touched on that track is proposed as a rewrite of those
  bars, merged as a later write would be. Such a joined transform keeps
  no pairing of each note with its transformed self, so the card counts
  it as notes taken away and put back. A note in a clip that plays in
  several places changes in every place, as a write does; merging with
  earlier writes to another place of that clip doubles notes today (bug
  56). A proposal offering labelled variations can't be joined by a
  transform (`TransformError::AmongVariations`). SAW's assistant's
  transform still opens a proposal of its own.
  Amended by ADR 179: a joined transform pairs each note with what it
  finally becomes, so the card counts it once, and SAW's assistant's
  transform joins too.
