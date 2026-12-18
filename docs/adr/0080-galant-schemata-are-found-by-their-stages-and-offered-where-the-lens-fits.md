# 80. Galant schemata are found by their stages and offered where the lens fits

## Context

Musician systems ticket 06. Gjerdingen's galant schemata are a melody over a
bass in scale degrees. A schema must be found in the user's music whatever its
key and rhythm, and written in as notes in key and in the chosen tracks'
range. Grilling 01 settled that schemata are offered only where the project's
lens fits, and that findings go through ADR 75's seam.

## Decision

- **Schemata are data** (`ui/model/galant/schemata.ts`): each stage a bass
  degree, a melody degree and its typical harmony, written in our own words.
  Degrees are relative to the key's own scale; Monte, Fonte and Quiescenza,
  whose altered degrees are spelled for major, are for major keys only.
- **Found by stages, not by rhythm.** The melody line (the top note sounding)
  and the bass line (the lowest) give a moment wherever either changes. A
  schema's stages must arrive in order, each within two bars of the last;
  between stages the bass may only hold its stage's note, move to the next
  stage's, or rest, while the melody may ornament. Every key is tried, the
  project's first. In a minor key, the 7th is heard as either form.
- **Written by nearest steps, then placed.** Each line moves to the nearest
  pitch of its next degree, is moved by octaves to sit in its track's range
  (the notes already on it, widened to an octave), and any note still outside
  is folded in by an octave. When melody and bass share one track, its range
  is widened to two octaves and split: the bass takes the lower half, the
  melody the upper, so the lines never cross. In minor, the 7th is raised unless it steps down
  to the 6th.
- **The lens decides whether they are offered.** Classical, Pop and no lens
  offer them; under any other lens both tools do nothing and say so.

## Consequences

- A schema whose bass wanders to other notes between stages is not found,
  which keeps false finds down but misses freely elaborated basses.
- A user who wants schemata under, say, the Rock lens must change or remove it.
