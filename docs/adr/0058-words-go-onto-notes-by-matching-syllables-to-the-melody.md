# 58. Words go onto notes by matching syllables to the melody

## Context

Lyrics ticket 08 puts a lyrics card's words, or Claude's, on a track's
melody without the user placing each syllable by hand. Spike 01 showed
that words alone, with no timings, put the right syllable on 26 of 28
notes of the user's sung "Twinkle, Twinkle", using a few syllable rules
and dynamic programming (`local_documentation/lyrics/prototype-01/`).
A pronouncing dictionary would be a new dependency.

## Decision

- The core splits words into syllables by spike 01's rules (vowel
  groups, a silent final e, a consonant then -le, a short list of words
  said otherwise) and matches them onto the notes by its dynamic
  programming, with the spike's costs. A syllable takes one note, a run
  of up to four, or shares one note with up to two more; each line of
  the words ends best where the melody pauses (400 ms or more).
- The matching ends when either runs out: words past the last note are
  left over, at no cost at a line's end; notes past the last word keep
  the lyric they had, at a cost per note.
- A note gets its syllable; the later notes of a run get `-`, Vocaloid's
  sign for holding the vowel on; syllables sharing a note are joined,
  with a space between words. Text past a note's 31 bytes is cut between
  letters.
- Where notes start together, only the top one is matched. A looped
  clip's notes are matched once, on its first pass, which its repeats
  play.
- The result is a proposal by SAW's assistant, the same for the lyrics
  card's Put on notes and for Claude's `put_words_on_notes` tool: it
  changes only lyrics, so the card counts "with other words", and
  Accept, Reject, undo and bring-back work as for any proposal.

## Consequences

- No new dependency; English words with unusual spellings may split
  wrongly, accented vowels (é, ü) do not count as vowels, and words in
  scripts with no Latin vowels stay whole.
- The costs were tuned on one sung take; a second take would test them.
- Claude places words with the matcher, so it and the card agree; it
  still changes a single word with `write_notes`.
