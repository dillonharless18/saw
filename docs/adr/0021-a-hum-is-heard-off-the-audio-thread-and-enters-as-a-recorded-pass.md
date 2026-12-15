# 21. A hum is heard off the audio thread and enters as a recorded pass

## Context

R with Voice records a hum: the user sings a melody, one note at a time,
over the count-in, the click and the other tracks, and at the end of
each pass the hum becomes notes on the track being recorded. The raw hum
is not kept. Three rules stand in the way of the obvious build. The
audio thread never locks, allocates or frees (ADR 13), and hearing a
voice does all three and takes far longer than a block. The core has no
audio code (ADR 6), and hearing is audio code. Only the project turns
frames into ticks (ADR 8). The keyboard take, planned in recording
tickets 13 to 23 and not yet built, settles count-in, cycle passes, undo
and snapping, and a hum should behave the same.

## Decision

The mic, the two pure steps and the moments they use are built. The
shell's side (R with Voice, the recorder thread, the toolbar's readout)
is decided here and not yet built.

- **The mic has its own stream, opened per take.** R with Voice opens
  the default input (`DefaultMic`, behind the `VoiceInput` seam) and
  stop closes it. Its callback only copies into a fixed lock-free ring
  (ADR 13 says how). It is not folded into the output stream: the mic
  and the speakers can be different devices, at different rates, on
  different clocks. Opening it only for a take keeps the mic light off
  the rest of the time, and makes macOS ask for the mic at the first R
  with Voice, never at launch.
- **Timing comes from moments, not sample counts.** Each mic block
  carries the moment it was captured, and the output publishes the
  moment its block will be heard and that block's first frame
  (`WhenHeard`). A sung sample's place is the frame heard at the moment
  it was captured (`WhenHeard::frame_at`), a pure step on whatever
  thread reads it. Counting mic samples from R would drift whenever the
  two clocks or rates differ and would ignore the output's latency. A
  moment does neither, so a note lands where the user heard the music
  they sang over.
- **Two pure steps, one in each crate.** Hearing, mono samples and
  their rate in and sung notes out (`saw_engine::hear`, a hand-written
  YIN), lives in `saw-engine`, because it is audio code and ADR 6 keeps
  that out of the core. Turning sung notes placed in project frames into
  project notes (`saw_core::hummed_pass`: tuning offset, semitone or
  key rounding, octave move into the track's home range, velocity from
  loudness, ticks through `Project`) lives in `saw-core`, because it is
  the project's rules and needs ticks (ADR 8). Each takes values and
  returns values, and is tested on plain values.
- **Hearing runs on the recorder thread, once per pass.** The shell's
  recorder thread drains the mic ring as the take runs. At each end of
  a pass it runs the hearing step on that whole pass. Nothing is heard
  on the audio thread, and notes land when a pass ends (at stop, or at
  each wrap with the cycle on), never while the user sings. The
  toolbar's readout hears only the last fraction of a second
  (`hear_latest`), also off the audio thread.
- **A hum enters as a recorded pass.** It runs on recording ticket 15's
  R flow and joins the track through recording ticket 13's pass, one
  undo step a pass, with ticket 14's end-of-pass markers, the count-in,
  the cycle's passes and ticket 23's Snap applying unchanged. Only ticket
  14's key stamping is skipped: during a Voice take the keys still sound
  and are not recorded, and ticket 18's "No MIDI keyboard" refusal
  applies only when R records keys.

## As built (plugins-and-voice 04, 2026-12-01)

- **A pass is found from moments, and heard at stop.** While a Voice
  take runs, the recorder gathers the mic's blocks and, each interval,
  the latest `WhenHeard` the engine published while recording. At the
  take's end (`EndOfTake`) each block is placed at the frame heard at
  its capture moment, from the latest anchor at or before it, folded
  back into the cycle when that line runs past the cycle's end. Where a
  block lands behind the one before it (a wrap or a seek), a new pass
  begins; each pass is heard and turned into notes on its own
  (`saw_engine::sung_in_frames`, then `hummed_pass` per pass), so one
  pass's notes never cut another's, and its tuning, octave and
  velocities are its own.
  The end-of-pass markers are not needed to split the hum, since the
  anchors already say where every pass began.
- **One undo step a pass, as a keyboard take (recording 20,
  2026-12-01).** A hummed pass joins as its own step once two things
  are true: the engine has sent the pass's end-of-pass marker, and the
  mic has delivered blocks placed in the next pass. The marker alone is
  too early, since the mic and the output's latency lag it and the end
  of the pass may not be captured yet; the mic's crossing alone could
  split at a seek before the cycle went round. Placing the blocks into
  passes (`saw_engine::passes_sung`) is cheap and is redone each report
  interval while a pass waits; hearing (`SungPass::heard`) runs once a
  pass, outside the voice lock. Stop joins every pass not yet joined.
- **The keys are recorded by the engine and dropped.** A Voice take
  starts the transport recording exactly as a keyboard take does, so
  the playhead, Stop and the end-of-take marker are shared. The
  keyboard's stamped notes are thrown away when the take ends, which is
  what makes them sound and not be recorded.
- **A refused mic stops the take.** When the first half-second is
  exact silence, the recorder stops the transport, the take ends with
  nothing added, and the page is told (`mic-refused`).
- Key snap (ticket 06) is passed as off; the count-in (ticket 17) is
  not built. (Superseded: see "As built (plugins-and-voice 17)".)

## As built (plugins-and-voice 05, 2026-12-01)

- **The readout rides the recorder's interval.** Each time the recorder
  gathers the mic's blocks (every 33 ms), it hears the last tenth of a
  second (`saw_engine::heard_lately`, over `hear_latest`) and names the
  note with `saw_core::heard_note`: the take's rounding, with the same
  key snap setting the take gets (off until ticket 06), but no tuning
  offset and no octave move. It sends `mic-heard` (`{ level, pitch }`,
  the pitch as a MIDI number) only while a hum runs and the transport
  is recording, so none is sent from the tick that stops the take. The voice lock is let go before
  the session lock is taken for the key (ADR 9).
- The page names the pitch with the piano roll's `pitchName`, listens
  only while the transport is recording, and hides the readout and
  forgets it when recording stops. (Plugins-and-voice 17 widens both
  to the count-in as well; see below.)

## As built (plugins-and-voice 06, 2026-12-01)

- **Key snap is a project setting read at stop and on each readout.**
  `Project::key_snap` is saved (left out of the file when off, so
  older files open off) and is not an undo step. Each pass reads it
  when that pass is heard and joined (recording 20), so the switch in
  force then is the one used, and the readout reads it on each tick,
  so the two never disagree. Keyboard takes never
  read it.

## As built (plugins-and-voice 17, 2026-12-10)

- **A hum counts in as keys do.** R with Voice asks the engine for the
  same one-bar count-in (recording 22), or none when the switch is off
  (recording 25). The mic opens at R, so a refused mic is spotted and
  the readout runs during the count-in; the page shows the readout
  while a take is underway, count-in included.
- **The count-in bar is left out before hearing.** While the engine
  counts in, the transport is held, so its `when_heard` names the frame
  the take will start from; the recorder keeps that frame
  (`Transport::CountingIn`). At hearing, `saw_engine::after_the_count_in`
  drops the blocks the first anchor of the take places before it, so
  nothing hummed during the count-in lands, and what follows lands from
  where recording began. So the count-in's click, if the mic picks it
  up from the speakers, is dropped with the rest of that bar.

## As built (beatbox 04, 2026-12-15)

- **A beatbox is a voice take on a drum track.** R with Voice on a drum
  track opens the same take as a hum (`Voice`, `Hum`), with what it
  listens for decided at R: `Listens::Hum` or `Listens::Beatbox`, which
  holds the taught sounds read from SAW's folder (ADR 61) before any
  lock is taken. Placing, passes, the count-in and the refusal are the
  hum's. Only the last step differs: a pass's hits
  (`SungPass::hits_heard`) become drum notes on the matched pads in the
  core (`beatboxed_pass`), then join through `record_pass` like any pass,
  so Snap applies.
- **Counts travel with the notes.** The take adds up its hits and those
  not clearly matched as passes join (`HitsCounted`); each `recorded`
  event carries the take's counts so far, and Claude's context keeps the
  last beatbox take's counts until the next voice take or another project.
- The shell's `Hum` and `SungPass` names now cover a beatbox too; a
  neutral name is left to a tidy.

## Consequences

- A hum needs nothing new from the undo history, the cycle or the
  count-in. A change to how a keyboard pass is kept changes a hummed one
  too.
- A long cycle pass is heard all at once at its end. The hearing step's
  cost grows with the pass's length, on the recorder thread, not the
  audio thread.
- Hearing is tested on sine tones, a synthetic phrase and the user's
  recorded hum with a tolerance. Telling a refused mic by its exact
  silence is tested; the system's own refusal is checked by hand.
- This changes if:
  - **spike 07 leads to live notes.** If the user takes notes appearing
    as they sing, hearing runs continuously on the recorder thread and
    the pass is built from notes already found. The end of a pass would
    no longer be when hearing happens.
  - **the voice is kept as audio** (v3's audio recording). The take
    would then also keep its samples as an audio clip, and the mic might
    be shared with that recorder rather than opened for a hum alone.
  - **the user can choose the mic.** A picker would replace the default
    input, but not the stream per take.
  - **beatbox to drums is built.** It would likely add a second hearing
    step that ends in pads; its own plan decides how it enters.
