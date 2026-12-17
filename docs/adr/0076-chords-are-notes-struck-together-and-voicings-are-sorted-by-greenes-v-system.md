# 76. Chords are notes struck together, and voicings are sorted by Greene's V-System

## Context

Musician systems ticket 04 builds Ted Greene's ideas into Claude's tools:
voicing groups, smooth voice-leading, chord families and substitutions. SAW
keeps no chord track or chord symbols; tracks hold notes. Grilling 01 (the
user, 2026-12-16) settled that Greene's ideas work on the notes of any track,
not on guitar fingerings, and that every change Claude suggests is a proposal
card.

## Decision

- **A chord is three or more different notes struck at the same tick.** The
  voicing tools read chords that way from any track and name them from their
  pitch classes, the lowest note taken as the root first. A list of chord
  symbols is the other way in. Notes that aren't chords are left as they are.
- **Voicings are four voices.** A triad doubles its root; a bigger chord leaves
  out its 5th, then its root, as Greene's own 1973 handout says players do.
- **The voicing group is Method 1 of the V-System**, as James Hober wrote it up
  for the Ted Greene archive, with Greene's formula table: the voices met in
  rising chromatic order give a formula that names V-1, 2, 3, 4, 5 or 8, and a
  gap of more than an octave between neighbouring voices moves it to one of the
  others. Only four different notes have a group; the system says so.
- **Voice-leading is greedy, chord to chord.** Each next voicing is the one with
  no voice moving more than a whole step if any such voicing exists, then the
  least total motion, the smallest single move, and the most notes held. The
  same input always gives the same voicings, and Claude can say why.
- **Instruments are filters on one search.** `any` limits only the range;
  `keyboard` needs two hands of an octave; `guitar` needs a shape in standard
  tuning with one note per string and the fretted notes within four frets.
- **Substitutions are data with reasons**, in SAW's own words, from Greene's
  1973 handout. `suggest_substitutions` only lists them; trying one goes
  through `voice_chords`, which proposes, so every change is a card.

## Consequences

- A strummed or arpeggiated chord whose notes start at different ticks isn't
  read as a chord. A later ticket could group notes that overlap in time.
- Chord symbols spell roots the way charts usually do (B♭7 as Bb7, D♭ as Db),
  while note names keep the piano roll's sharps, so a line can read
  "Db7: C#4 F4 …". Both name the same pitches.
- No book text is in SAW: the data and descriptions are SAW's own.
