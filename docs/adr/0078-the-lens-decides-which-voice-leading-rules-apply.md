# 78. The lens decides which voice-leading rules apply

## Context

Musician systems ticket 03, the voice-leading checker. The ticket asks for
rule sets as data ("strict", "common-practice", "loose"). Grilling 01
(decision 7) settled that the genre is the project's lens and that a rule
that doesn't fit the song's genre is never applied or flagged: no
parallel-fifths flags in rock.

## Decision

- **Rules and rule sets are data.** `ui/model/counterpoint/rules.ts` lists
  each rule and, per rule set, which rules apply and to which voices (every
  voice or pair, or the outer voices only), plus the leap size that needs a
  step back. The checker reads only that data, so a rule set changes with no
  change to the checker.
- **Each lens names a default rule set and the rules it sets aside.** Claude
  may ask for any rule set, or "" for the lens's. A rule the lens sets aside
  is removed from whatever rule set applies, and the result says which rules
  were set aside, so Claude can explain it and the user can change the lens.
  With no lens, the default is common practice.
- **Voices come from tracks, not from the user marking them.** Each track
  gives as many voices as its largest chord of notes struck together; new
  notes take the free voices nearest their last notes, in pitch order. All
  voices are ordered top to bottom by average pitch, which decides the outer
  voices.
- **Findings go through ADR 75's seam,** one finding per track a finding
  touches, so the marks show on whichever of its tracks is shown.

## Consequences

- A user who wants a strict check of a rock song must change or remove the
  lens first.
- Singer ranges apply only to four voices (soprano, alto, tenor, bass); with
  fewer or more, each voice's range is listed but not judged.
