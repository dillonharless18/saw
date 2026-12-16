# 27. A recorded key is stamped with the tick heard, and a pass ends when its wrap is heard

## Context

Recording ticket 14 makes the engine record a track's live keys. The
user plays along with what they hear, and what they hear was rendered a
few milliseconds earlier: the output's latency. Stamping a key with the
playhead the processor is rendering puts every note late by that much.
Near the cycle's end it is worse: the processor has already wrapped to
the cycle's start while the user still hears the last beat of the pass,
so the note would land at the start of the next pass. The audio thread
never allocates (ADR 13), so held keys and whatever comes back must fit
in fixed room, and a load (an edit, a reload after a pass) must not lose
a held key's start.

## Decision

- **The latency is cpal's two moments apart.** Each output callback
  gives the moment it runs and the moment its block will be heard
  (`OutputTimestamp`). Their gap, in frames, is the latency, taken again
  each block. The processor counts every frame it renders; the frame
  heard now is the one rendered that many frames ago.
- **A latent master effect is more output latency** (bug 140, 2026-12-15).
  The master chain delays the whole mix alike, so its latency is added to
  the block's heard moment before the latency and the published
  `WhenHeard` are worked out.
- **Where the heard frame is comes from stretches.** A pure
  `HeardPlayhead` (`crates/saw-engine/src/recording.rs`) keeps the
  stretch being heard and those rendered but not yet heard, each the
  count it was rendered at and the frame it began on. Recording begins
  one; each wrap, seek and load that moves the playhead begins another.
  The frame heard at a count is the newest stretch begun by then, run
  on. A key is stamped, at its block's start, with the tick of that
  frame. A key pressed before anything recorded is heard is stamped
  where recording began.
- **A pass ends when its wrap is heard.** A wrap's stretch carries the
  tick of the cycle's end, worked out when it is rendered. When it is
  heard, at a block's start before the keys, every held note ends at
  that tick and an end-of-pass marker follows. Stop ends every held note
  at the tick heard then and sends an end-of-take marker in place of the
  end-of-pass one, so whoever drains the ring knows where a take ends
  from the ring itself, in order, and the next take's notes cannot be
  mistaken for it (ticket 15); a wrap rendered and not
  yet heard is dropped. A note held over a wrap does not start again in
  the next pass.
- **With the cycle off, the project's end ends the take** (ticket 16,
  2026-12-08). When the engine reaches the end it stops itself, ends
  every held note at the end's tick, not at the tick heard then, and
  sends the end-of-take marker. The end is rendered one output latency
  before it is heard, so the tick heard would cut a note held to the end
  short by the latency; keys pressed in that last latency are not kept.
  A hum with the cycle off is placed where it was heard, never wrapped
  into the cycle's bars.
- **The playhead drawn is the one heard too** (bug 165, 2026-12-16).
  The published `playhead_tick` is the tick of the frame heard now, not
  the one rendered. A second pure tracker, `RenderedPositions`
  (`crates/saw-engine/src/rendered_positions.rs`), keeps it, apart from
  `HeardPlayhead` because it runs whether or not anything is recorded,
  holds still while stopped, and needs no pass ends: it is fed the
  position at every frame rendered and begins a stretch only where the
  last one fails to predict it, so a seek, wrap, Stop's rewind, play or
  load needs no call of its own. It is read at each callback's end, so
  the drawn playhead can lead the sound by up to one callback, never by
  the latency. Its 64 stretches, past which the oldest goes, are forgotten
  as they are heard.
- **Held starts are a table of 128, one per pitch,** in the processor
  and not the sequence, holding each held key's start tick and velocity.
  Ticks do not change at a load, so a held start needs nothing then; the
  stretches' frames are carried to a new tempo as the playhead is.
- **Finished notes and markers go back on a ring of 4,096**
  (`RecordedNotes`, handed out once, like the live keys). A note needs
  two free places and a marker one, so a full ring drops notes before
  it drops a marker. Every drop is counted and the count is read beside
  the ring.

## Consequences

- A take lines up with what was heard, by the output's own account of
  its latency. Input latency (the keyboard and its driver) is not
  counted; it is small for MIDI and no timestamp for it is used.
- Keys are stamped to the block, a few milliseconds.
- A load at a new tempo while frames rendered at the old one are still
  unheard reads those frames at the new tempo: an error of the latency
  times the change in tempo.
- At most 16 stretches wait to be heard. Past that, which needs more
  wraps, seeks or tempo changes within one latency than any real cycle
  gives, a new stretch takes the newest place and keeps its pass end.
- A seek while recording keeps held starts and sends no marker; whether
  a seek may happen while recording is for the recording UI to settle.
