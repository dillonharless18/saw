# 115. A word is judged by the way chosen, and the dictionary's other ways are offered

## Context

Musician systems ticket 43, from spike 24. CMUdict lists more than one way to
say 8,447 words (`either(2)`, `record(2)`), and 3,058 of them differ in stress.
SAW kept only the first, so "record" sung as the noun, REK-erd, was judged as
the verb, rec-ORD, unless the user marked it.

## Decision

- **The dictionary keeps every way** in its order; the first still judges a
  word no one chose a way for.
- **A chosen way is kept as its sounds** (`word_ways` in the project, beside
  `stress_overrides` and `syllable_splits`, per language and word), set by one
  core command, `set_word_way`, that the Lyrics list and Claude's
  `mark_word_stress` `way` both call. Sounds, not a number, so the choice
  holds if the dictionary's order changes, and so Synthesizer V can be sent
  them later. The core checks only that they are Arpabet's 39 symbols, a
  stress digit on each vowel.
- **The order a word is judged by:** the user's stress mark, then the way they
  chose, then the dictionaries, then Claude.
- **A check names a word whose other ways would be judged differently on
  these notes**, in one line with its ways numbered, so Claude can ask. A word
  whose ways differ only on paper ("fire" on one note) is not named. Claude
  picks a way by its number.
- **Ways spelled and stressed alike are offered once** ("ear"). A one-syllable
  function word stays weak whichever way it is said; a stress mark makes it
  strong.
- **The readable spelling is SAW's own:** a syllable per vowel, each starting
  with the longest run of consonants that can start an English syllable, a
  stressed short vowel keeping one consonant; the strong syllable in capitals;
  the long i as "eye" starting a syllable and "y" after a consonant; a vowel
  before r spelled as it sounds there (TAIR, TEER). No book's or dictionary's
  respelling key is copied. Two ways that still spell alike carry their
  stresses in words.
- **Under Lyrics,** a word's entry shows a Said menu when it has more than one
  way: Not chosen, then each way. A word gets an entry when it is marked,
  typed, chosen, or named by a kept check as having a choice.

## Consequences

- A song that sings "record" both ways needs a stress mark at one place for
  the other (spike 24's draft A, ticket 44).
- About 8,400 words carry their ways in the dictionary's loaded map; the map
  holds the sounds as text, read when a word is asked for.
- Spanish has no ways: its stresses come from spelling rules.
