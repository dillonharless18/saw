# 112. Any word's syllables are typed in one field over the list of marks

## Context

Musician systems ticket 42. ADR 85 let the user type a word's syllables only in
that word's entry under Lyrics, and a word had an entry only once it had a
stress mark, while Claude's `mark_word_stress` could split any word. The user
asked why Claude could and they couldn't (2026-12-18).

SAW knows which words a song sings only after a check: the notes hold
syllables, and it takes the words Claude passes to `check_lyric_stress` to
group them. So a list of "every sung word" would be empty before a check, and a
menu on the roll's marks would need a check's marks to hang from.

## Decision

- **One field at the head of Your stress marks**, there with or without
  entries: a word typed split by hyphens ("to-mor-row"), its language, Set. The
  word is what the split spells, so it is not typed twice.
- **It calls the command Claude's `split` calls** (`set_syllable_split`), with
  the same rules: one word, its letters, up to sixteen syllables. Nothing in
  the core changes and Claude gets no new tool or words.
- **Any word can be typed, sung yet or not**, as with Claude. A split for a
  word no note sings waits until one does.
- **The language starts on the one every entry shares, else English**, and
  stays as picked while Lyrics is open.
- **The field empties when the split is kept and keeps the keyboard**; a
  refusal is said under it and what was typed stays. The entry's own field
  follows the same rule.

## Consequences

- This replaces ADR 85's consequence that a split alone can be set only by
  Claude.
- A mistyped word ("to-mor-ow") is kept as its own word. It shows in the list
  at once, where From the notes removes it.
