# 121. A stress mark can hold at one place: the word's first sung note

## Context

Musician systems ticket 44, from spike 24 (draft A, revisit item 6). A stress
mark held everywhere the word is sung (ADR 83). A songwriter sometimes sings a
word against its usual stress on purpose, or stresses it for meaning in one
line, and a song can sing "record" as the noun in one place and the verb in
another (ADR 115's consequence).

## Decision

- **A place is the word's first sung note**, named by its track, clip and note
  id. Moving the note keeps its id, so the mark follows; deleting the note
  drops the mark: it is not shown, not counted, and not saved. Undoing the
  delete while the project is open brings it back.
- **Kept in the project** beside the stress marks, as `place_stresses`, a list
  of track, clip, note, language, word and stresses, outside undo, leaving the
  project unsaved, like every word mark. The core refuses a note that is not
  on that track. Unreadable entries are dropped when a file opens.
- **One core command, `set_place_stress`,** for the roll's ⌥-click, the Lyrics
  list's Clear, and Claude's `mark_word_stress` with a `place`.
- **The order a word is judged by at a place:** the mark at that place, then
  the word's mark, then the way chosen, then the dictionaries, then Claude. A
  place mark holds only for the word it was made on, in its language: a lyric
  changed to another word leaves the mark unused.
- **By hand:** a plain click on a roll mark stays the whole-song step (ticket
  25); ⌥-click steps the stress at that place only. A place mark's glyph is
  framed, in the text's ink, which the contrast rules hold on every row of the
  roll in every theme; a word mark of yours is drawn in the accent, unframed.
  Its label says "marked here only".
- **Under Lyrics,** a word with place marks has an entry; under it, one line
  per place, "At bar 7 beat 1 on Vox Hook only: STRONG", each with its own
  Clear.
- **Claude names a place as the check's result does,** "bar 2 beat 1 on
  Synth": where the word starts, on a named track, since `mark_word_stress`
  has no track field of its own. SAW resolves it to the first note of the
  syllable starting there, and refuses a place where no syllable of that word
  starts.

## Consequences

- A check's result names the words judged by a place mark, with their bar and
  beat.
- The fixed text Claude is sent did not grow: `mark_word_stress`'s own words
  were trimmed to pay for `place`.
- A place mark on a note that sings several words at once is never used: the
  check does not judge such notes.
