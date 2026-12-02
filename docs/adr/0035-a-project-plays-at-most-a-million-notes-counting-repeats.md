# 35. A project plays at most a million notes, counting repeats

## Context

A loop's repeats are heard, never written (ADR 32): `Project::heard_notes`
gives every time through, and the engine's `Sequence` and the page's
`repeats` list are built from it after every step. A file holds each
clip's notes once, so its size bounds the notes written but not the
notes heard: a short looping clip repeats until its loop or the project
ends. The file cap (64 MiB) and `MAX_TRACKS` bound what is written; until
now nothing bounded what is heard.

## Decision

- **One bound, `MAX_HEARD_NOTES`, a million.** A project file at the
  64 MiB read cap holds about a million notes with no loop at all, so
  the bound keeps loops from asking for more than a file already can.
- **One measure, worked out without playing anything.**
  `Project::notes_heard_at_most` sums, over every placement, the clip's
  notes times the times it plays through before its loop or the project
  ends. It is never below `heard_notes().len()`, and it does not move
  when notes are dragged within a clip.
- **Checked wherever a project is made or changed:**
  - a file over it is damaged;
  - a step over it (an edit, undo, redo, drag or recorded pass, through
    `apply_all_or_nothing`, and the copy `change_clip` and track
    changes check first) is rolled back with
    `CommandError::TooManyNotesHeard`;
  - a proposal over it is not proposed, and an open one that would pass
    it, once the project has changed, is not heard: the original plays.
- **The refusal says what to do:** remove notes from a looped clip, or
  shorten a loop or the project (ADR 3).

## Consequences

- No project anyone makes by hand comes near the bound; a project file
  over it, once readable, now opens as damaged.
- At the bound the sequence, the view and a cycle's wrap cost what a
  file of a million unlooped notes costs. Playing repeats lazily, and
  sending one repeat record per placement rather than per note, would
  lower that further, and are left for later.
