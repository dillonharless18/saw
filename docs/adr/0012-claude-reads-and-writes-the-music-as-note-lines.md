# 12. Claude reads and writes the music as note lines

## Context

Claude works on the music through text: it is told what is in the
project, reads the bars it asks for, and writes notes back. It cannot see
the piano roll, and a long project read in full costs it time and
attention. A drum track's notes are hits on pads, which the user sees as
rows at pitches but which mean nothing to Claude as pitches. Whatever
Claude writes may be wrong in many small ways at once.

## Decision

`crates/saw-core/src/notation.rs` is the one place the music is put into
words for Claude and read back from them.

- **One note per line,** `bar.beat.tick pitch length velocity`, as in
  `5.1.000 C3 1/8 v96`, with the `LEGEND` above every listing. Bars and
  beats count from 1, the tick is ticks into the beat, padded to three
  digits. A length is named as a note value from 1/1 to 1/64, dotted or
  triplet, when it is one, and otherwise as ticks (`420tk`).
- **A sung note ends its line with its lyric in double quotes,** as in
  `5.1.000 C3 1/8 v96 "star"`, a `"` or `\` inside escaped with `\` as
  in JSON (ADR 57). A line with no quotes, or `""`, has no lyric, and
  what Claude writes is what the note gets, so leaving the quotes off
  clears a lyric. The lyric rides inside the notes text, so no tool
  gains a field.
- **On a drum kit's track the pad stands in place of the pitch,** as one
  word (`closed-hat`), read back in any case and with its words joined by
  `-`, `_` or a space. A hit on no pad, which the commands and the file
  reader both refuse, would be listed by its pitch. The user, who sees pitches, is told the
  pads with their pitches (`pads_with_pitches`); Claude, who writes them,
  is told their words (`pad_words`).
- **Every listing starts with what holds for the whole project:** tempo,
  time signature (and what a beat is when it is not a quarter note), cycle,
  the bars notes sound in (a note ringing past the end stops there),
  length and key.
- **The chat context sums every track up in one line,** with how many
  notes start in each bar and runs of bars with the same count said once
  (`1-8:4`), so Claude can find its way without reading every bar, and so
  a long, even track is a short line. Before the counts come the track's
  clips, each by its name and the bars it covers (`2 clips, "Verse" bars
  3-4, "Chorus" bars 7-8`, or `one clip, "Synth" every bar` for one over
  the whole project), since notes go only where a clip is; `read_region`
  names each track's clips that reach into its bars, given whole. Clip
  names may repeat, so Claude is told to pick a clip by track and bar. A
  track's mix and display settings are said only where they are not as a
  track starts, including that a solo silences every track not soloed, so
  that silence is not a puzzle.
- **Reading note text reports every bad line at once,** each with its
  number counted from 1 with blank lines included, the line as written
  and what is wrong with it in Claude's terms, so all of them can be
  fixed in one go. Nothing is written while any line is bad. A value out
  of range, such as an absurd octave, is an error, never an overflow.

## Consequences

- These words are Claude's tool answers and context, so they are
  behaviour: tests pin them (`tests/all/notation.rs`, `notation.rs`'s own
  tests, and the context tests in `tests/all/sounds.rs` and `tests/all/mix.rs`).
- What the formatter writes parses back to the same notes, and a test
  keeps it so.
- The system prompt in `ui/chat/systemPrompt.ts` describes the same
  format, and must change with it.
