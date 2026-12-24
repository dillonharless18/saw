# 100. Every theme is held to one contrast check, on colours as they are drawn

## Context

Bugs ticket 423, widened to the second UI/UX review's draft ticket L
(rule 10: "every colour is checked in both themes"). Light's notes,
playhead and proposed notes were under 3:1 against the rows, and several
words were under 4.5:1 in one theme or both. `ui/theme.test.ts` tested
pairs of tokens one by one, as flat colours, so it could not see a note
drawn at 83% strength over a row under the cycle's tint. ui-ux 50 is
building an engine that makes whole themes and needs the same rules.

## Decision

- **One check, given any set of colours.** `ui/themeContrast.ts` holds the
  rules as data (`CONTRAST_RULES`) and `contrastFailures(colours)` returns
  each rule a theme breaks, with what it is on and the ratio. It reads no
  stylesheet and no page: a theme is a map from token name to a colour
  written as `#rrggbb` or `rgb()`. SAW's own Dark and Light are run
  through it by `ui/themeContrast.test.ts`; a generated theme is run
  through it the same way.
- **The ratio is WCAG's**, as SAW already measured:
  <https://www.w3.org/TR/WCAG22/#dfn-contrast-ratio>, on the relative
  luminance of <https://www.w3.org/TR/WCAG22/#dfn-relative-luminance>.
  Words 4.5:1, what must be seen 3:1 (WCAG 2.2, 1.4.3 and 1.4.11).
- **A colour is measured as it is drawn.** A rule is an ink over a stack
  of grounds, each with its strength. The strengths come from the
  painter's own functions (`velocityAlpha`, `proposedVelocityAlpha`,
  `BEAT_LINE_ALPHA`), and the mixes written in the stylesheet (the lit
  fill, the proposal bar's band) are tested to be the ones the check
  assumes. A row is checked bare, under the cycle's tint and under the
  grey of a cycle that is off; the playhead also over a gap between clips.
- **A note is held at velocity 80 and up.** SAW shows loudness by drawing
  a quiet note fainter, so no colour is 3:1 at every loudness without
  being near black at full strength. 80 is the strength the review's
  scenes drew. Dark holds there untouched and not below (a chosen note at
  velocity 64 is 2.87:1), so a lower floor would have changed Dark where
  the review found it sound.
- **A proposed note is held by its edge.** While the proposal is heard
  its edge is drawn at full strength; its fill is see-through on purpose.
  No green makes the fill 3:1 from the rows and keeps a lyric on it at
  4.5:1 at every loudness.
- **Bar lines** stay 2:1 from every row (now the veiled rows too) and are
  1.4:1 from a beat line on the same row. 1.4 is SAW's own yardstick.
- **A colour exists for words alone.** (There were two; the other,
  `--note-proposed-lyric`, went when ADR 114 put a proposed note's lyric
  on the two lyric inks.) `--accent-as-words`: the accent where it is small
  words on a panel ("Recommended"); Dark's is the accent itself, Light's
  is darker, because Light's accent is 3.9:1 there.

## Consequences

- A new theme, hand-made or generated, passes `contrastFailures` before it
  is offered. A token the check reads that a theme lacks, or writes in a
  form the check cannot read, is an error with words, not a pass.
- A new thing drawn in the editors gets a rule in `CONTRAST_RULES`.
- Not held: notes quieter than velocity 80 (bug 444), and what is dimmed
  on purpose (other tracks' notes, a dragged note's ghost, repeats, notes
  outside a proposal). A lyric on a quiet note (bug 438) and a proposed
  note's lyric and its edge at 70% while the original is heard (bug 439)
  are pinned as known bugs. A bar line over a gap between clips (bug 445)
  and the dashed ring on a note a proposal removes (bug 442) have no rule
  yet.
- In Light, holding a note to 3:1 cost the lyric on notes quieter than
  velocity 79, which read before: one fixed lyric colour cannot hold on a
  see-through note at every loudness (bug 438).
- The checks that compare two colours for being apart (as colour-blind
  eyes see them) are not here; they belong to the theme engine.
