# 32. A loop's repeats are heard, never written

## Context

Clips ticket 40: a clip can loop, and its repeats play the clip's
notes again and cannot be written into (the clips plan, decision 3 of the second breakdown). A
repeat plays the clip's own notes again, so it shares their `NoteRef`s.
Every path that edits notes, or makes a clip where a track has none,
works from note references and from where clips lie. If repeats reached
those paths as notes, an edit could name one note twice, or a write
could make a clip over bars that are already heard.

## Decision

- **The loop is on the placement.** `ClipPlacement` (ADRs 7 and 29)
  holds `loop_ticks`, the span the loop covers from the placement's
  start, its first time through included; 0 means it does not loop.
  The span is relative, so a moved clip takes its loop with it.
- **Two lists of notes.** `Project::timeline_notes` gives each clip's
  notes once, as before, and stays what everything that edits, reads or
  describes notes works from. `Project::heard_notes` gives every time
  through, each repeat marked, and serves only what is heard: the
  engine's `Sequence` and the page's separate `repeats` list. A repeat
  never reaches the page as a note view, since the page keys a note by
  its clip and note ids.
- **Repeats cover their bars.** `clip_spans` counts what a placement
  covers, repeats included, so `FillGaps` makes no clip over them and a
  gap's words stop where they end. `clip_at` refuses a tick inside
  repeats with `CommandError::InRepeats`, so a click, a paste,
  `write_notes` and `copy_bars` there are refused and make no clip.
- **The file stores the span, within version 2.** A placement's
  `loop_ticks` is written only when it is not 0. A file whose loop runs
  over another clip, or whose looping clip is shorter than a beat, is
  damaged.

## Consequences

- The engine needs nothing new: a repeat has its own `NoteKey` (track,
  pitch and start tick).
- Since clips ticket 43, a clip change that leaves a loop's repeats
  reaching into another clip on its track cuts that loop short, to end
  where the first such clip starts (with no repeats left, the clip no
  longer loops). This is the one way clips cut a loop: a clip moved,
  drawn, duplicated or lengthened onto repeats, and a looped clip moved
  or copied so its repeats would reach another. The cut is applied right
  after the change, to the tracks it restored, so the change's undo
  holds the placements from before and puts the old loop end back
  exactly. The shorter loop is stored, not worked out each time: moving
  the cutting clip away again does not regrow it.
- A split of a looped clip, in its repeats or its first time through, is
  refused (`CommandError::SplitsALoop`), saying "unloop first": a split
  of the first time through would otherwise end the loop unasked.
- Claude reads and writes only each clip's notes once. Its words around
  repeats come in clips ticket 41; until then the refusal is generic.
