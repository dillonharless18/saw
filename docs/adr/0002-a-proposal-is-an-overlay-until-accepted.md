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
or more `Variation`s, each made of `Part`s: what it would take away from and
put on one track. Each track the proposal writes to takes its part from one
variation, picked for that track (`Proposal::picks`, in `picks.rs`): the
first variation until the user picks another, on a track's row of the card
or for every track at once. A track picked from a variation that has no part
for it is left as it is, and so is a track the user leaves out (ADR 196). `Proposal::picked` is the part each track takes, and
`Proposal::taken` that part cut to the bars marked, if any (ADR 198); every use
of "what the proposal would do" goes through them. A variation does not say who or
what made it: a write, a copy and a transform all make the same type, and a
plain write may join a transform's proposal.

What is heard is `Session::audible`: the project, or, while the user hears
the proposal side (`Hearing::Proposal`, the B of an A/B), the project with
each track's picked part applied to a copy. The engine plays this, so an
audition goes the same way as any playback, through the same mute, solo
and volume. A variation is tried on a copy when it is proposed, so applying
it cannot fail later; parts on different tracks take and add different
notes, so a mix of parts picked from several variations applies as each did
in its own. Should it fail anyway, the original is played.

Accepting applies each track's picked part as one batch, so it is one undo
step, and only when the caller names the proposal it was shown. It applies
first and closes the proposal only once the batch has gone in. If the batch
is refused, the proposal stays open and unchanged, nothing is set aside, and
the refusal is returned, so the page can say why it could not be applied.
`Session::not_applied` keeps that reason while the same proposal stays open
with every track picked from the variation it was tried with, so its card and
Claude's context can say so; picking another variation for any track, or a
write that changes a picked part, ends it, since what would be applied has
not been tried. A failed apply
can't be brought about from the app, so for a hand check a debug build
started with `SAW_REFUSE_ONE_ACCEPT` refuses one accept through
`Session::refuse_accept`, which records it just as a failed apply does;
release builds have neither. A hand
edit, undo or redo closes the proposal first, before the step is taken and
whether or not it then succeeds, since the proposal was written against
the notes as they were. The one exception is a step of one or more
commands that all leave the notes alone: it keeps the proposal, because
looping a few bars is how a proposal is auditioned, unless a new length
cuts it off. Renaming a track or a clip, duplicating a track and changing its
sound are such commands too, and so are moving, duplicating, splitting and
deleting an audio clip and the undo of each, which touch only audio tracks and audio clips. A sound change to or from the drum kit on a track the
proposal writes to is not: the track holds no notes yet, or the change would
be refused, but the proposal's notes for it would then be pitches no pad
plays, which could not be accepted, or hits read as pitches, which would mean
something else. So that step closes the proposal. An empty step, and an undo or redo with nothing to take back
or put back, still close the proposal. The undo or redo of an accepted piece of the proposal does not close it either: it puts the proposal back as it was before that piece, or after it (ADR 204).

A proposal that closes in any other way than an accept is set aside, not
dropped: rejected, closed by a hand edit, an undo or a redo, replaced by a
new proposal that does not join it, closed by Claude's track change, or cut
off by a new length. `Session::set_aside()` keeps each one with why and when
it was set aside, newest first. At most `MAX_SET_ASIDE` (10) are kept, and
at most `MAX_SET_ASIDE_NOTES` (20,000) notes across them, counting each
part's added notes and removed refs over every variation; the oldest go
first. A single proposal over the note budget is kept alone and marked too
big to save. Only a successful accept drops a proposal. Setting one aside
changes nothing about what is heard once it has closed, nor the undo
history, nor whether the project has unsaved changes.

Each `Part` says how it takes notes: `Takes::Bars` for a write or a copy,
which replaces whatever starts in its bars, and `Takes::Notes` for a
transform, which replaces exactly the notes it names. A write merged into a
transform's part on the same track rewrites whole bars, so the merged part
is `Takes::Bars`. A part of joined writes or copies on one track spans from
the first bar any of them took to the last, and keeps in `bars_taken` the
bars each of them took, so the bars between them stay the user's.

## Consequences

- An open proposal is not part of the project: it is not saved and does
  not make the project unsaved. Nor is a set-aside one.
- A new way of closing a proposal passes `close_proposal` its why. Nothing
  drops a proposal but a successful accept.
- A set-aside proposal can be brought back, rebuilt against the music as it
  is now and opened under a new id (ADR 19).
- Anything that adds a way to propose must build a `Variation` and go
  through `Session`, never edit the project directly.
- A new `Command` closes an open proposal unless
  `Command::leaves_the_notes_alone` lists it. That function is a match that
  names every command, with no catch-all, so a new command must say whether
  it leaves the notes alone; a test fails on an arm that names none. It
  sees the project, so a clip command can answer by the kind of clip or
  track it touches: a move, duplicate, split, resize or delete of an audio clip, and a restore of
  clips on audio tracks alone, leave the notes alone. A
  listed command that can still change what an open proposal's notes mean
  is caught as well, in `changes_what_its_notes_mean` in `session.rs`,
  which sees the project and the proposal.
- Whether a hand step would set the open proposal aside is answered by
  `Session::would_set_aside`, by the same rule the step then follows, a
  length that cuts the proposal off worked out on a copy. The page asks it
  before each hand step while a proposal is open and asking is on (ADR
  10), and asks the user first when the answer is yes. Claude's steps never ask.
- A proposal records its proposer (`Proposal::by`): SAW's assistant or an
  outside app. A write joins the open proposal only when that proposal is by
  the same proposer, so a proposal from anyone else takes over and sets the
  open one aside. SAW's assistant names the proposal to join per chat turn,
  as before. An outside app's writes go through `OutsideAgent`, which joins
  its open proposal until the app finishes it. A proposal brought back opens
  finished. The session keeps each proposer's last proposal and what became
  of it; that is not saved.
