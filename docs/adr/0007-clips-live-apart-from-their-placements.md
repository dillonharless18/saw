# 7. Clips live apart from their placements

## Context

A clip's notes could be stored on the track, at timeline ticks. But one
clip can be placed more than once, and a clip launcher, planned for
later, would play clips that are on no timeline at all.

## Decision

A `Clip` (`crates/saw-core/src/lib.rs`) is held by the project in its own
list, keyed by `ClipId`, and its notes' ticks count from the clip's start.
A track holds `ClipPlacement`s: a clip and the timeline tick it starts at.
Every conversion between clip ticks and timeline ticks goes through
`ClipPlacement::to_timeline` and `ClipPlacement::to_clip`. A clip holds
MIDI notes for now; audio clips will be another `ClipContent` variant.

## Consequences

- A clip placed twice plays its notes at both places, and an edit to it
  is heard at both.
- A clip can exist with no placement, so a future clip launcher can refer
  to it.
- Code that needs a note's timeline position asks for the timeline notes
  or a placement, never adds ticks itself.
