# 29. A placement plays its clip from an offset

For audio clips, ADR 52 holds the trimmed start in frames of the file
instead, and their placements keep an offset of 0.

## Context

Clips ticket 29: a clip moved over the start of another trims that
clip's start, and the notes it still plays must sound where they did.
Its notes are kept, the covered ones hidden, as a shortened clip keeps
the notes past its end (clips ticket 03). Trimming a clip's start by
hand (clips ticket 32) and splitting an audio clip (clips ticket 57)
need the same thing: a clip heard from part way in.

## Decision

- **The offset is on the placement.** `ClipPlacement` (ADR 7) holds
  `offset_ticks`, the clip tick it starts playing from, beside the
  timeline tick it starts at. The notes keep their clip ticks.
- **A clip's length stays how long it plays.** A placement plays the
  clip ticks `offset..offset + length` at the timeline ticks
  `start..start + length`. `ClipPlacement::clip_ticks` and
  `ClipPlacement::ticks_played` give these two ranges, and every caller
  asks them rather than counting from clip tick 0 or adding the length
  to the start itself. `to_timeline` and `to_clip` shift by the offset.
- **A trim changes the clip and its placement in one step.** The
  placement moves to where the moved clip ends and its offset grows by
  as much; the clip's length shrinks by the same. One `RestoreClips`
  carries both, so one undo puts both back.
- **Notes before the offset are hidden, as notes past the end are.** A
  note may not be added, moved or quantised into either part, but one
  already hidden may stay hidden, and undo may put one back there.
- **A start moved earlier than clip tick 0 shifts the notes, not the
  offset** (clips ticket 32). The offset never goes below 0: the notes'
  clip ticks move later by the difference and the offset becomes 0, so
  every note stays on its timeline tick and keeps its NoteId. A looped
  placement's `loop_ticks` changes with its start so the loop still
  ends where it did.
- **Saved within version 2.** A placement's `offset_ticks` is written
  only when it is not 0, so a file with no trimmed clip is saved byte
  for byte as before, and a version 2 file without it opens with every
  offset 0.

## Consequences

- A clip moved again keeps its offset, so it plays the same notes.
- A clip placed twice shares one length between its placements, so a
  trim of one placement shortens what the other plays. Only the core's
  own `Project::place_clip` places a clip twice today; a file that does
  is refused as damaged (bugs 42, 45, 46 and 48).
- A note hidden before the offset is never heard: `is_heard` checks the
  clip ticks first. `to_timeline` of such a tick gives a tick before
  the placement's start, floored at 0, and the callers that could meet
  one (quantising, and the check that an edit keeps a note inside the
  project) leave it where it is or compare it harmlessly.
