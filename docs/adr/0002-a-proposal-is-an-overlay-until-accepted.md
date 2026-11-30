# 2. A proposal is an overlay until it is accepted

## Context

The AI changes the music by proposing: it writes notes, copies bars or
transforms notes, and the user hears the result, compares it with what was
there, picks among alternatives and then accepts or rejects it. Until then
the music must stay as it was, the undo history must not move, and nothing
the user does by hand may be lost to a proposal or applied on top of a
stale one.

## Decision

`Session` in `crates/saw-core/src/session.rs` owns the project, its undo
history and at most one open `Proposal`, and hands the project out only as
`&Project`. Every change to the music goes through it.

A proposal is never applied to the project while it is open. It holds one
or more `Variation`s, one of them selected, each made of `Part`s: what it
would take away from and put on one track. A variation does not say who or
what made it: a write, a copy and a transform all make the same type, and a
plain write may join a transform's proposal.

What is heard is `Session::audible`: the project, or, while the user hears
the proposal side (`Hearing::Proposal`, the B of an A/B), the project with
the selected variation applied to a copy. The engine plays this, so an
audition goes the same way as any playback, through the same mute, solo
and volume. A variation is tried on a copy when it is proposed, so applying
it cannot fail later; should it fail anyway, the original is played.

Accepting applies the selected variation as one batch, so it is one undo
step, and only when the caller names the proposal it was shown. A hand
edit, undo or redo closes the proposal first, before the step is taken and
whether or not it then succeeds, since the proposal was written against
the notes as they were. The one exception is a step of one or more
commands that all leave the notes alone: it keeps the proposal, because
looping a few bars is how a proposal is auditioned, unless a new length
cuts it off. Renaming a track, duplicating one and changing its sound are
such commands too. A sound change to or from the drum kit on a track the
proposal writes to is not: the track holds no notes yet, or the change would
be refused, but the proposal's notes for it would then be pitches no pad
plays, which could not be accepted, or hits read as pitches, which would mean
something else. So that step closes the proposal. An empty step, and an undo or redo with nothing to take back
or put back, still close the proposal.

## Consequences

- An open proposal is not part of the project: it is not saved and does
  not make the project unsaved.
- Anything that adds a way to propose must build a `Variation` and go
  through `Session`, never edit the project directly.
- A new `Command` closes an open proposal unless
  `Command::leaves_the_notes_alone` lists it. A listed command that can
  still change what an open proposal's notes mean is caught as well, in
  `changes_what_its_notes_mean` in `session.rs`, which sees the project and
  the proposal.
