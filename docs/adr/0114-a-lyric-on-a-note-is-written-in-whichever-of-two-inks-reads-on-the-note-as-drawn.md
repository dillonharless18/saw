# 114. A lyric on a note is written in whichever of two inks reads on the note as drawn

## Context

Bugs ticket 438. A note is drawn fainter the quieter it is, over its row, the cycle's veil and, in the pad view, a step's cell. A lyric was written on it in one fixed colour, `--note-lyric`, so on quiet notes it fell under the 4.5:1 rule for words (ADR 100): down to 2.6:1 in Light and 3.9:1 in Dark at velocity 1. No one fixed colour can hold: a half-strength note on a white row is a mid-tone, where neither a fixed black nor a fixed white reaches 4.5:1 on every row.

## Decision

A theme now sets two lyric inks, `--lyric-dark` and `--lyric-light`, in place of `--note-lyric`, and the painter writes each word in whichever of the two has the higher contrast against the note as drawn on its row. The picture (`rollPicture.ts`) lists the layers under the word, bottom first; the pick (`pianoRoll/lyricInk.ts`) flattens them and compares; the contrast check (`themeContrast.ts`) measures a rule with an `otherInk` by the better of its two inks, with the same maths (`contrastMaths.ts`).

The two inks are black and white in every theme, and the check holds them at least 20.25:1 apart (4.5 squared): that is what guarantees one of them reaches 4.5:1 on any ground. Black and white give at least 4.58:1 (the square root of 21) on anything.

Considered and not taken: drawing a sung note at full strength (a quiet note would then look loud), and a plate behind the word (it hides the note and adds a shape).

## Consequences

- A quiet note looks exactly as quiet as before; only the word's colour changes. Within one phrase the words can change from dark to light as the notes get louder.
- The ground is read stretch by stretch: a note is split wherever the ground under it changes (the cycle's edge, a gap between clips, a pad step's cell), and each stretch of the word is written in the ink that reads there.
- A note a proposal would add follows the same rule (bug 439): while the proposal is heard its word is judged over the row and the proposal's fill at its strength; while the original is heard, over the row alone, as only its outline is drawn. `--note-proposed-lyric` is gone with it. The outline is drawn at full strength in both states, so it holds 3:1 on every row; the missing fill is what says the proposal is not the one heard.
- `coloursOf.ts` still asks a theme's note colour to carry its on-colour ink from velocity 80, which the lyric no longer needs but dropping would move gallery themes' note colours. Its proposal green is asked to carry black or white on each fill (`carriesALyric`), as the painter writes it (ADR 141).
- ADR 57's line that a lyric is drawn in `--note-lyric` is replaced by this one.
- A word's ground also counts the fills painted on its row before it (bug 565): a repeat under a note's word or a proposed note's word, and a live note under a proposed note's word. Thin lines are not counted: grid lines, other tracks' note outlines and check-mark rings. What is painted over a word is not counted either: the shade outside a proposal and live notes over the track's notes dim both the word and its ground, and through them no ink reaches 4.5:1 on a mid-tone note (at best 1.99:1 under Light's shade, 2.93:1 under Dark's, 2.28 to 2.66:1 under a loud live note). Whether those words must read is the user's (bug 577). The pencil's note and the selection box, drawn over words only while you drag, are left the same way.
