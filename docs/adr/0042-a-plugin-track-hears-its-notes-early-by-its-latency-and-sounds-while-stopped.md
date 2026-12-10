# 42. A plugin track hears its notes early by its latency, and sounds while stopped

## Context

A plugin may report a latency: what it plays comes out that many frames
after the notes that made it (spike 09 measured AUPeakLimiter at its
reported 2 ms, then 10 ms after its attack changed). Played as it is,
such a plugin's notes sound late beside the built-in sounds. A host can
make up for it in two ways: delay everything else by the latency, or
send the plugin its notes early. Delaying everything else would delay
what is played live too, which the user asked to avoid (decision 32,
2026-12-08: "I don't want to affect my live playing if I can help it").
Live keys on a plugin track play the plugin (decision 10 of 2026-12-08),
so a plugin must also be heard while the transport is stopped.

## Decision

- **A plugin track's notes are sent early by the latency its plugin
  reports.** Each instrument the engine plays through keeps its own
  place in the sequence, ahead of the playhead by its latency, and is
  sent each note when its place reaches the note. What it plays then
  comes out on the frame a built-in sound would, in playback and in an
  offline render alike. The latency is read when the plugin's helper
  starts.
- **Ahead stops at a cycle's last frame.** A note past the cycle's end
  is never sent early, so the plugin never sounds a note the cycle will
  not reach. The cost: a note within the latency of where playback
  starts, or of a cycle's start on its repeat, sounds late by up to the
  latency.
- **Live keys cannot be sent early.** A key played live on a plugin
  track sounds late by the plugin's latency, as in any host that does
  not delay live input.
- **An instrument renders whether or not the transport plays,** and its
  sound is not put through the transport's fade, which exists to hide
  the built-in voices being cut. Stop, and a rewind or seek while
  stopped, let go of the sequence's notes on the plugin instead of
  resetting it, so its release rings out and a key held live is not
  cut.

## Consequences

- No added delay anywhere; plugins with no latency play exactly as
  before.
- A plugin whose latency changes after it starts (a parameter or state
  change, spike 09) is followed only once SAW reads the latency again;
  ticket 14 brings those changes and the reading.
- Every plugin track is asked for sound every slice, playing or not, so
  an idle plugin costs a helper round trip a slice.
