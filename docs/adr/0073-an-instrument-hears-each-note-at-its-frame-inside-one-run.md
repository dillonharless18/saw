# 73. An instrument hears each note at its frame inside one run

## Context

An instrument heard a note only at the start of a run, so each
instrument's run ended at every note start or end. Since ADR 71 the
engine's run ends where the first instrument run begun in it ends, so
plugin instruments whose notes start on different frames cut a callback
into about as many engine runs, and every plugin effect was told and
asked once each: a fixed round trip to its helper per engine run
(bug 185). The helper's link, the plugin host and Audio Units already
take each note at a frame within the block (`NoteAt.frame`,
`MusicDeviceMIDIEvent`'s offset); only the engine dropped it.

Measured with 20 fake-plugin instruments in helpers, each starting its
notes a tick (25 frames) after the last one's, beside one track through
a `fake:slow-through` effect, 512-frame callbacks at 48 kHz, 40 callbacks:
the median callback went from 5.70 ms to 4.8 ms (no track silent either
way on this machine). In-process, eight such instruments asked an effect
on another track 2,004 times in 40 callbacks before, and 40 after.

## Decision

- **`Instrument::hear(at, event)`**: an event is heard `at` frames into
  the run the instrument is next asked to process. The plugin wrapper
  passes it on as the note's frame; every instrument plays up to it.
- **An instrument's run goes to the callback's end, the most frames a
  block holds, or the loop's end, whichever comes first**
  (`PlayedThrough::play_a_run_of`). Each note start and end inside it is
  heard at its frame, in the same order as before: at each frame, the
  notes ended let go, then the notes started.
- **Events heard while a run is unrendered** (a live key, an edit, a
  stop or rewind) are still held and heard at the start of the next run
  (ADR 71).

## Consequences

- With up to eight plugin instruments, a callback without a loop wrap is
  one engine run, whatever the notes: each plugin effect is asked once.
  Past eight, the owed buffer still cuts it every `8 * 512 / instruments`
  frames (bug 292). Since ADR 92 the buffer grows with the instruments
  played through, so this holds up to 64.
- A plugin is asked for fewer, longer runs, each holding the run's notes
  at their frames, as a DAW asks it.
- An instrument's route is its track's strip for the whole run, taken
  from the run's notes; before, frames before its first note ever went
  to the leftover strip, and they are silent either way.
