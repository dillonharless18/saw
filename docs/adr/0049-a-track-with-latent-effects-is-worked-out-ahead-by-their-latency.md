# 49. A track with latent effects is worked out ahead by their latency

## Context

Many effects report a latency: what comes out is that many frames
behind what went in (spike 09: AUPeakLimiter 2 ms, then 10 ms after its
attack changed). ADR 46 put a track's effects before its fader and,
on the user's decision A (2026-12-10), made up for none of it, so a track
through a latent effect sounded late. The user then chose B ("Okay A now
and B next"): line the track up again without delaying anything else,
since delaying every other track would delay live playing too
(decision 32, "I don't want to affect my live playing if I can help it").
ADR 42 already does this for a plugin instrument by sending its notes
early, but a track's built-in sound and its audio clips are made frame by
frame at the playhead, by sources shared with every other track.

## Decision

- **An effect reports its latency** (`Effect::latency_frames`), and a
  chain's latency is the sum of its effects'. An effect plugin's is read
  when its helper starts, as an instrument's is.
- **A latent chain works its track out ahead.** A chain whose latency is
  above 0 is built, on the handle's side, with its own set of the
  sequence's sources (`Sources`: the synths, drum kit, audio-clip player
  and their places in the sequence). While playing, that set plays only
  its track's notes and audio clips, at the playhead plus the latency, and
  its sound goes into the track's strip, which the chain takes, so the
  effects' delay brings it back to the playhead. The shared sources skip
  that track. A chain with no latency carries no such set, so a project
  without latent effects plays exactly as before.
- **A plugin instrument on such a track** is sent its notes early by its
  own latency plus its chain's.
- **The same cycle rule as ADR 42:** ahead stops at a cycle's last frame,
  so a note within the latency of where playback starts, or of a cycle's
  start on its repeat, sounds late by up to the latency. After a start, a
  seek or a wrap, the track's own set catches up from the playhead: each
  note and drum hit it has passed is started at once, late, never dropped.
  A load while playing keeps the set where it had reached, so nothing is
  struck twice.
- **Live keys cannot be worked ahead.** A key played on that track goes
  through its effects and sounds late by their latency. No other track
  and no live input is delayed.
- **A latency that changes is followed once SAW reads it again:** when a
  change in an effect's window, or a state given back (undo), reports a
  new latency, the track's chain is started again whole and works ahead
  by the new one.

## Consequences

- One more set of sources per latent chain (its synths and players),
  allocated off the audio thread; the audio thread still neither
  allocates nor frees (ADR 13).
- The worked-ahead sources take the transport's fade of the moment they
  are worked, so a latent track fades in and out its latency later; at a
  20 ms fade this is not heard.
- Starting a chain again (a new latency, an effect added or removed)
  sounds the track's notes under the playhead afresh from their start, as
  putting a chain on always has. While playing, a track that becomes
  latent keeps its notes already sounding in the shared sources until they
  end, beside the same notes started in its own set; a latent chain taken
  off takes its set's sounding notes with it, cut.
- A drum hit struck again while it rings fades its old sound out beside
  the track's strip, so that short tail skips the effects and, with a
  latent chain, comes out early (bug 96).
