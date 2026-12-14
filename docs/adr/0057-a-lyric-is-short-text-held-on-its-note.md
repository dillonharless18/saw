# 57. A lyric is short text held on its note

## Context

Lyrics ticket 06 puts words on notes so a melody can be sung (Route B of
the lyrics spike 05, the user's choice of 2026-12-14). A note usually
sings one syllable, but a whole word or several syllables may share a
note. `Note` is a small `Copy` value that the core, every proposal and
the engine copy freely, and proposals are a set of notes deleted and
added rather than notes changed in place.

## Decision

- A `Lyric` is a field of `Note`: free text, trimmed, one line, at most
  31 bytes of UTF-8 (31 Latin letters, 10 kana), held inline so `Note`
  stays `Copy`, `Eq` and `Hash` and never allocates. Empty is no lyric.
  Text past the cap is refused, not cut; the page's box stops typing at
  the cap.
- `TimelineNote` carries it too, so a note a proposal moves, transposes,
  quantises or copies keeps its words. `AddNote` takes one, so a paste
  and a proposal's added notes keep theirs.
- `SetLyrics` sets, changes or clears the lyrics of the notes given; its
  inverse is `SetLyrics` with what each had (ADR 1).
- The project file (version 10) and the chat file (version 5, for
  proposals set aside) write `lyric` on a note only when it has one
  (ADR 4).
- The piano roll paints a lyric inside its note's bar, from the bar's
  left, clipped to the bar, in `--note-lyric`, as large as the row
  allows up to 12 px; a row under 9 px or a bar too narrow shows none.
  The drum step grid opens no box.
- A lyric is typed in a box laid over its note, opened by
  double-clicking the note or by L with notes chosen (the earliest).
  Enter sets and closes, Escape closes unchanged, Tab sets and moves to
  the next note of the track in time (higher first where notes start
  together), Shift-Tab to the one before; past either end the box
  closes. A move off screen brings the note's bar into view. Each set
  is one `setLyrics` edit and one undo step.

## Consequences

- A lyric longer than 31 bytes cannot be held. Raising the cap widens
  every note and every timeline note the engine holds.
- Claude's note lines do not show lyrics yet; Claude reading and writing
  them is lyrics ticket 07. When Claude rewrites bars through note lines,
  a note written again exactly as it was keeps its lyric; a note it
  changes comes back with none.
- A lyric on a note too short to fit it is clipped in the roll; the box
  shows it whole.
