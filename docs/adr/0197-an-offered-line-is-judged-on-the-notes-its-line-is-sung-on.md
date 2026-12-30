# 197. An offered line is judged on the notes its line is sung on

## Context

Lyrics 19 has Claude offer two or three other lines for one line of a lyrics card, each put in the card by one click. The user asked that SAW's own stress check judge every offered line before it is offered, not Claude's word. That check (`lyricStressCheck`) judges syllables on notes: where each starts in the bar and how long it is held. A card's line is words, not notes, and an offered line has never been put on any.

## Decision

- **SAW finds every place the card's line is sung,** on any track, as a run of sung syllables that spells the line's words, the way `check_lyric_stress` lines words up.
- **An offered line is laid on those same notes, one syllable to each sung syllable,** counting its words' syllables from the same stress source (and the user's typed splits), and checked there with `lyricStressCheck`. A line with a different syllable count does not fit the notes; a word SAW cannot say, or a line not sung anywhere yet, is not checked. Only a line that passes in every place it is sung is shown as fitting.
- **The offer is not kept in the chat file.** It is written into its reply's saved steps as text, so the earlier conversation and Claude see what was offered. The line the user takes is in the card, and the line it replaced in the card's versions.

## Consequences

- No Rust and no chat file version change. Reopening a song shows what was offered as a step, without the buttons.
- Laying one syllable on each sung syllable is stricter than Put on notes, which may hold a syllable over several notes or put several on one long note: a line that would sing well with a different split is shown as not fitting. Claude is told why, so it can offer one that fits.
