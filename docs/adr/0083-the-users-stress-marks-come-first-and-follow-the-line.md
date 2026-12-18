# 83. The user's stress marks come first, are kept in the song, and the line follows them

## Context

Musician systems ticket 11. The user can override any word's stress by hand.
The marks are the user's own, kept with the project; CMUdict's file and the
Spanish rules are never changed (feature plan, 2026-12-16). Without the words
Claude gave a check, SAW cannot tell where one sung word ends and the next
begins.

## Decision

This adds a source to ADR 75's port, before ADR 81's.

- **Marks are a source like any other, first in every chain.** `overridesOf`
  answers from the project's marks; the app's chain and Claude's chain both ask
  it first, so a marked word never reaches a dictionary or Claude.
- **Kept in the project file, outside undo.** saw-core keeps them by language
  and word as stress digits (`stress_overrides`), apart from Claude's kept
  answers. A mark changes no music, like the lens: it leaves the project
  unsaved and is taken back by clearing it, not by undo. 5,000 at most.
- **The view carries the marks**, so the piano roll, the list under Lyrics and
  the re-check read them with no extra call.
- **Marks are drawn on a check's syllables.** Each check Claude runs is kept
  per track (its words, how they lined up, its answers). Whenever the
  project's marks change, by a click, a Clear or Claude's tool, each kept check
  runs again on the current notes: marks first, then that check's own earlier
  answers (Claude's included, not old marks), then the dictionaries. Its
  findings replace the old ones. Nothing is asked of Claude.
- **A word marked has as many syllables as notes it is sung on**, so a mark
  also settles a word the dictionary syllabifies differently, unless the user
  typed its syllables (ADR 85).

## Consequences

- No marks show before Claude has checked a line.
- A mark is per project and per language; the same word in another song is
  judged by the dictionaries again.
- Claude gets one more tool, `mark_word_stress`, sent with every request,
  about 270 tokens. It is not strict (ADR 31): it changes no music.
