# 141. Bar lines and the proposal's green are held over gaps between clips, and SAW's own colours keep apart

## Context

Bugs 445, 505, 511 and 554. Where a track has no clip the roll shades the rows (`--clip-gap`). The contrast check (ADR 100) held a bar line, a proposed note's edge and the ring on a note a proposal removes on the rows only, so over that shade they fell short in Light: a bar line 1.71:1 (rule 2:1), 1.25:1 from a beat line beside it (rule 1.4:1), the proposal's green 2.74:1 (rule 3:1). The engine's checks of colours kept apart (`KEPT_APART`, for colour-blind eyes too) ran on gallery and made themes but never on SAW's own stylesheet (ADR 102), where Light's chosen note and proposed note were 0.058 apart and a waiting card and a set-aside one 0.026 (yardstick 0.07). A stress mark you made had no rule at all.

## Decision

- The bar line's two rules, a proposed note's edge and the removed note's ring are measured on the rows **and** over every gap between clips. A stress mark you made has its own rule, the accent at 3:1 on every row. A test runs `KEPT_APART` on SAW's own Dark and Light.
- SAW's Light moves three colours: the bar line `#888b95` to `#757881`, the proposal's green `#007b28` to `#007023` (a little darker), and the set-aside amber `#a86400` to `#bb7622` (a little lighter). The gap's shade stays. Dark passed every rule and is unchanged.
- The engine (`coloursOf.ts`) holds a theme's bar line and proposal green over its gaps at the rule's ratio, as it already held the playhead there.
- The engine's hold that the proposal green carries a word (`carriesALyric`) asks, for each fill, that black or white reads on it, as the painter writes it (ADR 114), not that one ink reads on every fill.

Considered and not taken:
- **A lighter gap instead.** The bar line reaches 2:1 over a gap only at a share of 0.05 (from 0.14), where a gap hardly shows; the bar line beside a beat line never reaches 1.4:1 at any share; and 554 needs the green moved anyway.
- **The green alone for 554.** Keeping it apart from the set-aside amber needs it at Oklab lightness 0.413 from 0.508, a heavy change to every proposal; splitting the move with the amber, which only edges set-aside cards, was the least change found.
- **Keeping the one-ink lyric hold.** With the gap rule it pushed eight gallery light themes' greens to lightness 0.33 or so, where only white reads on every fill, and moved their accents and notes with them.

## Consequences

- In SAW's Light the bar lines are a little stronger everywhere (2.89:1 on rows, from 2.23:1), proposals a shade darker green and set-aside cards a lighter amber. Pictures: `local_documentation/bugs/445-shots/`.
- Every gallery theme's light side moves its bar line about 0.065 darker in lightness. The proposal green moves about 0.025 darker in most; in Midnight, Synthwave, Sunset, Ember and Ink, whose greens the one-ink hold had made very dark, it comes about 0.12 lighter, back toward the anchor. Where the green moved, the set-aside amber, and in some themes the accent and the note colour, move to stay apart from it, as the engine always does. No dark side moves.
- 511 needed no colour: the grey cycle (bug 553) had already lifted the one failing ground; the rule keeps it so in every theme.
