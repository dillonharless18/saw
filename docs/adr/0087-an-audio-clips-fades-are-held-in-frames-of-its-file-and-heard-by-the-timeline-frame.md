# 87. An audio clip's fades are held in frames of its file and heard by the timeline frame

## Context

Clips ticket 64 gives an audio clip a fade in and a fade out. A clip's
edges already get a 3 ms edge fade against clicks, and a looped clip's
repeats run straight on into each other on one voice with no fade at the
seams. A fade must sound the same after a seek part way into it, after a
tempo change, and in the export.

## Decision

- **Fades belong to the sound.** `AudioSource` holds `fades`
  (`in_frames`, `out_frames`) at the file's own rate, as ADR 52 holds the
  trim, so a tempo change does not alter how long a fade lasts.
- **One rule fits them to the clip**, applied by every clip edit as it is
  made (`restore_clips`) at today's tempo, but never by its undo, which
  puts the clips back exactly as they were, even when a tempo change since
  means they no longer fit:
  the fade in up to the clip's length, the fade out up to what the fade in
  leaves. A split clears the fade out of the first part and the fade in of
  the second. Setting fades (`Command::FadeClip`) is refused when the two
  come to more than the clip, and on a clip of notes; its undo
  (`RestoreFades`) is never refused. The engine fits them
  again by the same rule when it plays, for a clip a faster tempo has made
  shorter than its fades.
- **The engine hears them by the timeline frame.** Every region of a
  placement carries the placement's whole span (first time through to the
  loop's end) and the fade lengths in device frames; each `SequenceRegion`
  turns that into a `FadeWindow` in timeline frames, and a reading
  multiplies each sample by the window's gain at the frame it is at. So a
  seek lands at the right level, and a loop's repeats share one window: the
  fade in only at the very start, the fade out only at the very end.
  Playback, stems and the mix file all build their regions this way.
- **A fade out ends where the sound stops** (clips 64 part 2): the earliest
  of the clip's (or its loop's) end, its file's end and the project's end.
  The engine ends a placement's window at the last frame its regions sound;
  the core's room for both fades is one time through as it sounds, the
  clip's length or what is left of its file, whichever is shorter.
- **One shape:** equal power, gain = sin(π/2 · t), so half way through a
  fade is 3 dB down and a fade sounds even rather than sudden at its end.
- **Saved as version 17.** An audio clip writes `fade_in_frames` and
  `fade_out_frames` when not 0. A file from before opens with none; a fade
  longer than any clip can last is damaged; a build from before refuses a
  version 17 file rather than drop its fades.

## Consequences

- The fades multiply with the edge fade and with a track's volume curve;
  none replaces another.
- Crossfades (clips 65) can reuse the window: a fade out and the next
  clip's fade in overlapping where two clips meet.
