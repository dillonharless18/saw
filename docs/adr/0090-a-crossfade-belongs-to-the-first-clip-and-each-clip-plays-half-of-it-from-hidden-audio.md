# 90. A crossfade belongs to the first clip, and each clip plays half of it from hidden audio

## Context

Clips ticket 65 crossfades two audio clips that touch on a track. Clips on
one track never overlap (a clip that lands on another cuts it), so a
crossfade can't be made by overlapping them. It has to survive every clip
edit that keeps the join, go when the join goes, sound right after a seek,
and keep the sample player's voices bounded.

## Decision

- **Held on the first clip's sound**: `AudioSource.crossfade_frames`, its
  whole length in frames of that clip's file (as ADR 87 holds fades). One
  value, so there is no pair to keep in step; the second clip is the audio
  clip that starts where the first ends (its last repeat's end, if looped).
- **Centred on the join, played from hidden audio.** The first clip's last
  region plays on past its end by half the length, the second's first
  region starts that much early, each reading audio its trim hides. Setting
  it (`Command::CrossfadeClips`, undone by `RestoreClips` of both clips)
  takes off the fade out and fade in at that join; a fade set there later
  is refused.
- **How long:** each half no longer than the hidden audio on its side and
  than what the clip's other edge (its fade, or its other crossfade) leaves
  of one time through. The core refuses longer, saying which side limits
  it; with no hidden audio on a side it says so and offers nothing.
- **Kept only while the join is the same.** Every clip edit
  (`restore_clips`) keeps a crossfade only while the same second clip, there
  before the edit, still starts where the first ends; otherwise it goes in
  the same step, and neither clip's edge fade comes back. A kept one is
  fitted to what the edit leaves. Undo puts it back exactly. A split's
  second part keeps the crossfade at the clip's end.
- **The engine pairs and clamps.** `audio_regions` pairs each crossfaded
  placement with the next one on its track and clamps each half to the audio
  there and to what the clip's other crossfade leaves of it, so a track never
  has more than two readings at once, whatever a tempo change has done.
- **Two shapes.** Two different sounds cross with equal power (sin/cos), so
  the loudness of unrelated sounds stays even. Where both sides read the
  same file and the first runs on into exactly where the second starts (a
  split's two parts), they cross with equal gain (sin²/cos², summing to 1),
  so the take comes out as it was rather than 3 dB louder in the middle.
  The engine decides this from the audio as it plays.
- **Saved as version 18**: `crossfade_frames` on an audio clip when not 0.

## Consequences

- A crossfade's halves reach outside each clip's span on the timeline, so a
  seek starts both readings there, and a stem and the mix file hear it as
  playback does.
- After a tempo change a split's two parts no longer meet where the file
  runs on, so they cross with equal power, as two takes would.
