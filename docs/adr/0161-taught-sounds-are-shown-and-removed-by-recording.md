# 161. Taught sounds are shown and removed by recording

## Context

Every hit SAW was taught keeps which recording ("phrase") it came from
(ADR 64), but Teach Your Sounds drew all recordings end to end on one
strip, so a new recording landed out of sight and nothing said that it
only adds. The user could not tell "where my notes go and what happens to
the ones that exist already" (ui-ux 63). A recording keeps no time of its
own, only a number; hits taught before recordings were kept apart, and
hits taught one at a time from a take, have none.

## Decision

- **The Track view shows the newest recording by itself**, and each
  earlier one folded under it, named by its place in order (Recording 1,
  2, …) and its hit count. The numbers follow the order, so they close up
  after a removal. Hits with no recording are one group, "Taught from a take, or
  before SAW kept recordings apart", listed first. No time is shown, and none is
  added to the saved file to show one.
- **After Stop, one line says where each hit went**: how many joined
  which sound, which sounds are new, and that nothing taught before
  changed. It is worked out in the page from the taught sounds before and
  after.
- **A recording is removed whole.** `TaughtSounds::without_recording`
  takes out that recording's hits and nothing else; a sound left with no
  hits goes, and every other sound keeps its id, name, colour, drum and
  hits in order. The page asks first, naming any sound that goes.
- **The file is written before any clip is removed**
  (`keep_recording_removed`). A file SAW cannot read or write leaves the
  file and every clip as they were. A clip that cannot be removed after
  the write is said in words; that sound's clips are then out of step and
  play as such sounds already do (ADR 62), and the page reads the taught
  sounds again so it shows what was kept. A sound whose clips were out of
  step before keeps them all.
- Removing a recording is a change to what was taught, so closing with a
  take showing asks about the take (ADR 111). Claude gets no tool for it
  (beatbox B11).
