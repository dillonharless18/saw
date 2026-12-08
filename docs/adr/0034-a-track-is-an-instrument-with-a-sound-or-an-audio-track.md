# 34. A track is an instrument with a sound, or an audio track

## Context

Audio clips need a home: a track that holds recorded or imported audio
and no notes. Until now every track had a sound (ADR 14), and every
reader of a track took its sound for granted: the timeline notes, a
clip's sound, the engine's live keys, Claude's words, the saved file.
An audio track has no sound to give any of them, and any path that
made a clip of notes on one would put MIDI notes on an audio track.

## Decision

- **A track's kind is `TrackKind::Instrument(Sound)` or
  `TrackKind::Audio`.** The sound lives inside the instrument case, so
  no audio track can carry a sound, and `Track::sound()` is an
  `Option`. Every reader decides what an audio track means: it gives no
  timeline notes, no clip sound and no live sound, and Claude is told
  it is an audio track.
- **One guard refuses notes on an audio track:**
  `Track::sound_of_notes()`, which gives the sound a write needs or the
  refusal `NoNotesOnAudio`. `FillGaps`, `CreateClip` (through
  `making`) and `AddNote` call it, so a click, a paste, a duplicate,
  an accepted proposal and Claude's create stop at the same words.
  Claude's write_notes, copy_bars and transform_notes call it before
  anything is proposed; copy_bars over every track leaves audio tracks
  out.
- **An audio track starts with no clip,** where an instrument track
  gets one over the whole project.
- **On the wire the kind travels in the sound word.** The page's
  `TrackView.sound`, its add-track step, and Claude's change_track add
  take `"audio"` (`AUDIO_WORD`) beside the words in `SOUNDS`.
  `TrackKind::word()` and `TrackKind::called()` are the one mapping.
  `"audio"` is not a sound: it is not in `SOUNDS`, `SetTrackSound` takes
  only a sound, and setting a sound on an audio track, or "audio" on an
  instrument, is refused in words.
- **The saved file says the kind beside the sound.** A track gains
  `"kind": "audio"`; an instrument writes no kind, so files saved before
  are unchanged and still file version 2. An audio track has no
  `sound`. An audio track with a sound, or placing a clip of notes, is
  a damaged file.

## Consequences

- A new kind of track is a new `TrackKind` case; the compiler asks each
  match on the kind for it.
- The word `"audio"` can never be used as a sound's word.
- When audio clips come, an audio track's placements hold them; the
  load check refuses only clips of notes there.
- **A track's plugin instrument is a field beside the kind, not inside
  it** (file version 5, ADR 4). `TrackKind` stays a small `Copy` value
  that every reader matches on, and a plugin's saved state is a block of
  bytes. So `Track::instrument` could hold a plugin on an audio track:
  opening a file refuses one as damaged, as it refuses a sound there, and
  the command that sets a track's plugin must refuse it too. The track
  keeps its sound beside a plugin, and plays it while no plugin is set.
