# 95. A plugin's knobs turn inside a run through the shared region, and never become its window's steps

## Context

A curve on a plugin's knob (mixer 56, 61) needs the knob to change at
frames inside a run. Setting a knob today is a socket request answered
on the helper's main thread, followed by a full state read (ADR 43): not
real time. The run itself already goes through a shared-memory region
the audio thread fills and the helper answers (ADRs 41, 67, 70). The
helper also turns any change it sees in the plugin's state into a
window undo step and sends that state back to be saved.

Apple's `AudioUnitScheduleParameters` (AUComponent.h, macOS SDK 27.3;
developer.apple.com/documentation/audiotoolbox/audiounitscheduleparameters(_:_:_:))
takes events that apply only to the next `AudioUnitRender`, an immediate
event at a buffer offset, or a ramp that must be scheduled again on
every render it spans. `kAudioUnitParameterFlag_CanRamp` says a
parameter can be ramped; Apple's pages say nothing of what a ramp on
any other parameter does. `auval` showed AULowpass's Cutoff and
Resonance without it (spike 52).

## Decision

- **The region carries a run's knob turns beside its notes**: a count
  and up to 1024 (frame, knob id, value), the value in the knob's own
  units. The asker keeps turns as it keeps notes; a run asked in pieces
  sends each piece the turns that fall in it and moves the rest earlier.
- **The helper puts them in frame order** (stable, so of two turns on
  one frame the later given wins) and hands them to the plugin just
  before rendering. An Audio Unit gets them through one
  `AudioUnitScheduleParameters` call, each as an immediate event, never
  a ramp: a knob that can't ramp is never refused, and the helper keeps
  no ramp state across runs. `Parameter` says whether a knob is
  logarithmic (display type DisplayLogarithmic) and whether it can ramp,
  for SAW to choose how densely to turn it.
- **Turns are never a step in the plugin's window.** The renderer notes,
  with an atomic flag and no lock, that it has scheduled turns. A step
  closed with no edit heard from the plugin or the hand (a Settle, a
  window opening, a hand-set control) while turns were scheduled takes
  the plugin's new state as known and sends nothing. A step with a hand
  edit heard is sent as before, its state holding whatever value a
  curve last set.
- **The region names its layout.** Its first word is a layout number
  SAW writes on making it; the helper refuses any other before reading
  anything else, and says `ready <layout>`, which SAW requires. So a
  SAW and a helper of different builds (for a moment after an update)
  refuse each other at start, and the plugin is reported as not
  started, never misread. The same check covers the wire's control
  fields.

## Consequences

- No extra round trip for a curve; the region grows by about 12 KiB.
- Nothing in the helper ramps; a later ticket can add ramps where
  `can_ramp` holds, rescheduling them each run as Apple asks.
- A plugin that reports no edits of its own, edited by hand while a
  curve plays on it, loses that edit's undo step.
- A plugin that tells its listeners of scheduled changes would still
  raise steps; Apple documents no such notice. A hand check with
  AULowpass covers it.
