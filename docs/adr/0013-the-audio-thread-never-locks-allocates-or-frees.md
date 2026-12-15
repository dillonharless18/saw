# 13. The audio thread never locks, allocates or frees

## Context

`crates/saw-engine` renders every sample SAW plays. The audio driver
calls `AudioProcessor::process` once a block, on a thread of its own,
and wants the block back within a few milliseconds. A lock that the UI
side holds, a call into the allocator or a free can each take longer
than that now and then, and a late block is heard as a click or a gap.
The project model lives on the UI side and changes under the user's
edits.

## Decision

- **The audio thread never touches the project.** The UI side turns the
  project into a `Sequence` (notes in frames, sorted by start, each
  track's level, panning and send to the reverb, each heard track's volume, pan and send curves and the master volume curve with their points in frames, the reverb's size and mix, the cycle, the project's `FrameClock`) and hands it
  over. Nothing on the audio thread reads the project or a track. Its
  only musical-time maths asks that clock: `tick_at` to report the
  playhead in ticks, and `carried_to` to carry a position over to a new
  tempo (ADR 8). `tick_at` steps from one tick before its estimate to
  the first tick that starts after the frame, a few steps at any tempo
  and sample rate the app allows, on the stack, with no lock. A sequence
  whose clock has no frames (a sample rate of 0) keeps no clock. Each note also carries the frame until which it is
  heard: its end, or, on a sound that plays one note at a time, the
  start of the note that takes its track over if that comes first. On
  such a sound it also carries whether it glides in: whether the note it
  takes over is written to end after it starts, and how many frames the
  glide takes, from its track's glide time. The UI side works these
  out once, so starting part-way on such a track asks each note one
  comparison, a note on time asks one flag, and neither needs room per
  track. Beside the notes the sequence holds its audio regions, each in
  frames already: where it starts, where it stops (its clip's end or its
  audio's end, whichever is first), its track's level slot and the
  buffer it reads.
- **Everything is handed over through lock-free queues.** `EngineHandle`
  pushes commands (play, stop, load, seek, audition) on an `rtrb` ring
  buffer of 256; the processor applies all that are waiting at the
  start of each block. A full queue means the audio thread has stalled,
  and the command is dropped rather than block the UI. The playhead, in
  frames and in ticks, whether the audio thread is playing, and the
  number of the last play that ran to the project's end come back
  through atomics. Each play the handle sends carries its number, so
  toggle can tell that the play it asked for has stopped by itself.
  Live keys come on a ring of their own, of 1,024, which the thread
  reading the keyboard pushes to (ADR 23). A recording's
  finished notes and end-of-pass markers go back on a ring of 4,096; a
  full ring drops and counts rather than waits (ADR 27).
- **The audio thread does not free what it is handed.** A sequence that
  a load replaces goes back to the UI side on a second ring buffer of
  16, and the handle frees what is waiting there each time it sends,
  and whenever it is asked: the app's reporter thread asks it every
  33 ms, so a sequence is not kept waiting for the next edit. If that
  queue is full, the sequence is leaked (`std::mem::forget`): a leak is
  the lesser evil than freeing on the audio thread.
- **The audio thread never lets go of a sample buffer's last
  reference.** A buffer is shared (`SampleBuffer`, an `Arc`); a region
  and a voice reading it each hold a reference, and a voice drops its
  own on the audio thread when it ends. So the handle keeps a reference
  to every buffer it has loaded, for as long as it lives, and the
  audio thread's drop is never the one that frees. A buffer is known by
  its `Arc`, so whatever holds the decoded audio keeps one
  `SampleBuffer` per file and hands out clones of it: a fresh
  `SampleBuffer` for the same frames is another buffer, and a load
  restarts a region that reads it. That holder is the `AudioPool`: it
  keeps the first buffer read for each audio id for as long as it
  lives, and reading an id it holds hands back that buffer. A file is
  opened, decoded and resampled to the device rate on a thread of its
  own, holding no lock; the pool's own lock is taken only to look an
  id up and to put a buffer in. The app holds one pool for each project
  it has open, its ids the clips' `file` strings (the path inside the
  project folder, as saved), read from that path in the folder. Opening a project decodes all its audio into a new
  pool, and waits for it, before the session's lock is taken; the
  session then gets the pool with the project.
- **Every pool is fixed in size.** The synth has 16 voices and the kit
  16 hits. A note beyond them takes the voice that would be missed
  least, the quietest of those when several tie. A sound that plays one
  note at a time has a pool of its own, 64 voices, one for each level
  slot. A track keeps to the voice sounding its note, found by the
  track's id; a track with none takes an idle voice, and past 64
  sounding tracks the one missed least. A bass never takes a synth
  voice, and a chord never takes the bass's. A hit takes the place of
  the same pad on the same track if it still rings, else a silent place,
  else the hit that has rung longest. The sample player has 32 voices;
  a region beyond them takes the voice fading out with least left, else
  the first held one, whose last sound then fades out on the leftover
  path. Live keys have pools of their own of the same sizes: 16 chord
  voices, 64 one-note voices and a kit of 16 hits (ADR 23). There are
  64 level slots, and any track beyond shares the last one. A
  recording's held starts are a table of 128, one per pitch, and the
  stretches waiting to be heard a queue of 16 (ADR 27). Nothing on the audio thread grows a `Vec` or a
  map.
- **Starting, stopping and every change are eased.** A start or stop
  fades over 20 ms, a track's level glides to a new one over about
  10 ms, a hit whose place is taken fades out under the one that takes
  it, an audio region rises and falls over 3 ms at each of its edges and
  wherever it is started or stopped part-way, and a load releases what is
  no longer there instead of cutting it, so that none of them clicks. A
  load keeps an audio region that is still there reading on where it
  was, even at a new tempo: audio plays at its own speed. A seek or a
  wrap while nothing is heard (stopped, the fade done) silences every
  voice at once instead of releasing it, so nothing from where the
  playhead was waits to be heard on the next Play. None of this touches
  a live key's voice, which only its key-up or all-keys-up releases.

- **The mic's thread only copies.** A take opens the default input
  for its length (`DefaultMic`, behind the `VoiceInput` seam). Its
  callback mixes each frame to mono and writes it into a fixed `rtrb`
  ring of samples, then a stamp of the block's capture moment and how
  many samples it kept into a second ring. With no room it keeps what
  fits and counts the rest as dropped; with no room for a stamp it
  drops the whole block. It never waits.
- **The output says when each block is heard through atomics.** Once a
  block, after its commands, the processor publishes the moment its
  first frame will be heard and that frame (`WhenHeard`), as a seqlock
  over atomics: the audio thread writes without waiting, and a reader
  that catches a write half done reads again. A mic moment becomes the
  frame heard then by a pure step, on whatever thread reads it.

## Consequences

- An edit is heard from the next block, not at once: the processor
  takes a load up only when it next runs, so the playhead in ticks is the
  engine's own count, in the tempo it is playing (ADR 9).
- Many loads taken up in one block can leak sequences. It needs more
  than 16 loads between two blocks, which only a test does.
- `output.rs` and `mic.rs` open the real devices and are the parts with
  no automated test. Everything `output.rs` calls is behind
  `AudioProcessor`, which the tests drive block by block with no
  device; everything `mic.rs` calls is `Capture::take`, which a fake
  input drives the same way.
- A take's recorder must read the mic's ring before it fills (about 8
  seconds), or samples are dropped and counted.
- ADR 41 allows one bounded wait: a track played through a plugin in a
  helper process waits for the helper's answer up to a deadline, spinning
  on an atomic, with no lock and no allocation.
- A taught sound's clip played back (beatbox 05) is resampled and made a
  buffer on the handle's thread and sent as a command; the handle keeps a
  copy of each clip it sent and lets one go only when its count shows the
  audio thread holds it no more, so the audio thread never frees one.
