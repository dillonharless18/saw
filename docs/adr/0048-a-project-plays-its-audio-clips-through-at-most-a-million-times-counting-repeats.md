# 48. A project plays its audio clips through at most a million times, counting repeats

## Context

ADR 35 bounds the notes a project plays, counting every repeat of a
looped clip. An audio clip holds no notes, so it counted nothing toward
that bound, yet each time an audio clip is heard through, its first time
and each repeat, the engine builds and keeps a region of its own, at
open, after every step and at export. A short looping audio clip repeats
until its loop or the project ends, on as many tracks as a project has.

## Decision

- **A second bound, `MAX_AUDIO_TIMES_THROUGH`, a million**, the note
  bound's number, kept apart from it. A time through is not a note, and
  the refusals say which of the two a project passed.
- **The measure is the engine's own count.**
  `Project::audio_times_through` sums, over every placed audio clip, its
  first time plus each repeat heard before its loop or the project ends,
  exactly the regions `audio_regions` builds; a test in the engine pins
  the two together.
- **Checked where the note bound is:** a file over it is damaged, and a
  step over it is rolled back with `CommandError::TooManyAudioTimesThrough`
  (`within_what_saves`), whoever takes the step.
- **The refusal says what to do:** shorten a loop or the project, or
  remove a looped audio clip (ADR 3).

## Consequences

- At the bound the engine holds about 300 MiB of regions while it
  builds its sequence, the same order as the note bound costs.
- No project anyone makes by hand comes near it: a 999-bar 4/4 song
  passes it only by looping a one-beat audio clip on more than 250
  tracks.
