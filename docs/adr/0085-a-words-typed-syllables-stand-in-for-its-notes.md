# 85. A word's typed syllables stand in for its notes, and the check says where they disagree

## Context

Musician systems ticket 21. ADR 83 gave a marked word as many syllables as the
notes it is sung on. The user chose to keep that as the default, with a switch
per word to syllables they type ("to-mor-row"), kept in the song like the
marks (2026-12-17).

## Decision

- **Kept apart from the marks.** saw-core keeps typed splits by language and
  word as hyphenated text (`syllable_splits`), beside `stress_overrides`, with
  the same rules: outside undo, unreadable entries dropped on open, 5,000 at
  most. A split must spell its word. A word can have a mark, a split, or both;
  changing one never touches the other.
- **The check uses the split in place of the note count.** A word whose split
  has as many syllables as the notes it is sung on is judged as before, by
  stresses of that many syllables. Where the counts differ, the word is not
  judged and the result says so in its own line ("typed to-mor-row, 3
  syllables, but sung on 2 notes"). Only the count is compared: how the notes'
  lyrics break the word is the singer's spelling. An answer whose syllables
  don't fit the split is "not lined up", named with the split (and as the
  user's mark, when it is theirs). A one-syllable split also stops a longer
  dictionary word being folded onto its one note: the user said how many
  syllables it has.
- **Switching back to the notes removes the split.** Every kept check runs
  again when the splits change, as for the marks (ADR 83).
- **Set from the word's entry under Lyrics, and by Claude** through
  `mark_word_stress`'s `split` and `from_notes` actions. The roll's mark is a
  one-click button with no menu, so it only says when a split doesn't match its
  notes, and can't be clicked then.

## Consequences

- A word reaches the list by a mark or by Claude; a split alone can be set only
  by Claude. (Since ADR 112 the user can type any word's split too.)
- `mark_word_stress` grows by one field and two actions, about 60 tokens.
