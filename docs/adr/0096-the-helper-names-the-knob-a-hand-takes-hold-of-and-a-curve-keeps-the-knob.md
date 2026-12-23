# 96. The helper names the knob a hand takes hold of, and a curve keeps the knob

## Context

A plugin draws its own window, so SAW cannot grey a knob that follows a
curve, as it does in the windows it draws itself (mixer 58). The user
decided (spike 52, 2026-12-23) that the curve wins over a hand on such
a knob, and that SAW says so when the knob is grabbed.

The helper already listens to the plugin's own gesture events to close
a window step (ADR 43): Apple's `kAudioUnitEvent_BeginParameterChangeGesture`
carries the parameter's id (AudioUnitUtilities.h, macOS SDK 27.3), and
the helper threw the id away. Mixer 61 turns a curved knob on the
song's 64-frame grid (ADR 97), so a hand's turn is already overwritten
within a step; nothing told the user why the knob sprang back.

SAW and its helper are two programs from one build. ADR 95 gave the
shared region a layout number, said in the helper's `ready` line, so
two builds that disagree refuse each other at start.

## Decision

- **A gesture's start names its knob.** The helper turns the start of a
  gesture into two things: the window step's beginning, as before, and
  an unasked line `grabbed <knob id>`. A gesture is what a plugin's
  window announces for a hand; SAW setting a knob, or a curve turning
  it, announces none. That holds for the fake plugin the tests use; no
  real plugin was tried.
- **SAW decides what a grab means.** The watcher that already reads
  what each helper says takes the grabs, and for one on an effect's
  knob whose curve has a point it tells the page one line: the knob's
  name, that it follows its curve, and to edit or clear the curve to
  change it. A grab of any other knob says nothing. The rule is a pure
  function of the session and the grab; the helper knows nothing of
  curves.
- **The curve keeps the knob.** SAW does not pause a curve while a hand
  holds its knob, and takes no value from the hand: the next step turns
  the knob back. The window step the hand's gesture opened closes as
  any other.
- **The layout number covers the lines too.** An older SAW reads a line
  it doesn't know as the reply to its last request and falls out of
  step with its helper. So the number goes from 2 to 3 with this line,
  though the region's bytes are unchanged, and from here on it counts
  any change to what the two programs say to each other.

## Consequences

- The note needs the plugin to announce its gestures. A plugin that
  changes a knob without a gesture, or one whose window is drawn by
  something that never tells the host, raises no note; its knob still
  springs back to the curve.
- The note is raised once for each look the watcher takes (every
  quarter second) in which the knob was grabbed, however many times.
- An instrument plugin's grabs are read and dropped: an instrument's
  knobs take no curves.
- Installing a build with this change needs a full quit and restart,
  as every change to the helper does: SAW and a helper of the other
  build refuse each other with the notice ADR 95 wrote.
