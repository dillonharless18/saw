# 75. Word stress comes through a port, and checkers give findings

## Context

Musician systems ticket 02, the lyric stress checker. It needs each sung
syllable's natural stress. The user, 2026-12-16, approved CMUdict for English
but wanted it behind "a solid port and adapter", because SAW may later make
its own source or find a better one. Spanish comes from spelling rules, and
later tickets add a Claude adapter for unknown words (10) and the user's hand
overrides (11). Grilling 01 settled that a checker returns plain findings,
that one marks layer in the piano roll draws any checker's findings, and that
Claude reads the same findings.

## Decision

- **A port: a word, in a language, gives each syllable's stress, or unknown.**
  `StressSource` in `ui/model/wordStress/port.ts` is async, so a Claude adapter
  fits without changing it. The checker sees only answers, never a source.
- **A chain asks sources in order and the first that knows answers.** A word
  no source knows is unknown and is reported, never guessed. Today's chain is
  CMUdict, then Spanish rules. Overrides (11) go first and Claude (10) last.
  The overrides stay in the project and are never written into a dictionary.
- **CMUdict ships whole and unchanged, with CMU's licence beside it.** The
  file and `LICENSE` sit in `ui/model/wordStress/cmudict/` and load lazily, in
  their own chunk. `bundledCmudict.notice()` reads the notice, which keeps it
  in the built chunk. A credits screen can show it later.
- **Spanish is SAW's own spelling rules, not the `syllabize-es` crate.** The
  user asked for the crate first (MIT, per its Cargo.toml and README). Every
  published version, 0.4.5 to 0.5.3, and its main branch begin with
  `#![feature(test)]`, which builds only on nightly Rust, and SAW builds on
  stable. So the adapter is a pure TypeScript function over accents and word
  endings. The port lets a better source replace it.
- **A checker is a pure function returning findings.** A `Finding` (in
  `ui/model/findings.ts`) gives the checker, the track, the notes as checked,
  the bar and beat, what is found and why. The piano roll is given only the
  notes to mark, so it draws any checker's findings and knows none. A finding
  whose notes have changed since the check is dropped, so a mark never
  outlives an edit.
- **Word starts come from the words as written.** A note holds a syllable,
  and SAW keeps no word starts once words are on notes. So the check takes the
  words, and lines them up with the syllables letter by letter. Joining the
  syllables by dictionary was tried and dropped: it crossed real word
  boundaries ("in to" read as "into") and invented findings.
