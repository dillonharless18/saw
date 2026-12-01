# 19. A set-aside proposal is rebuilt whole, under a new id

## Context

A proposal that closes in any way but a successful accept is set aside
(ADR 2). The user can bring one back from its card, and Claude can with
`set_aside_proposals`. By then the music may have changed: notes added or
deleted by hand, a track renamed or deleted, the project made shorter or
a track's sound changed. A part's `removed` refs name the notes that were
there when it was proposed, and some of them may be gone, while notes added
since are named by nothing.

## Decision

`Session::bring_back(id)` rebuilds the kept proposal against the project as
it is now, with the pure functions in `crates/saw-core/src/bring_back.rs`.

- **A part that takes bars is rebuilt over its bars.** For
  `Takes::Bars` (a write or a copy) the part keeps its range and its
  `added` notes, and `removed` becomes the notes that start in that range
  on that track now, hand edits included. So it comes back as the same
  notes over the same bars, taking the place of whatever is there now.
  A part made of joined writes or copies keeps the bars each of them took
  (`Part::bars_taken`), and is rebuilt over those bars alone, not over the
  bars between them, which none of them took.
- **A part that takes notes is rebuilt by its pairs.** For `Takes::Notes`
  (a transform) `removed[i]` and `added[i]` are a note and its proposed
  self. The part keeps each pair whose note still exists, in order, and
  drops the rest. A note deleted since is left out. A note added since is
  named by no pair, so it is left alone. A note moved or changed by hand
  keeps its ref, so it is taken where it is now and replaced by its
  proposed self. A note in a clip that plays in several places is taken,
  as the transform took it (ADR 11), where it is first heard on the part's
  track within the part's bars, or else where it is first heard on that
  track. The part's range becomes the whole bars holding the kept
  notes' starts now and their proposed starts, as the transform worked it
  out. So the rebuilt pairs are the notes as they are now beside what the
  change makes of them, and anything read from the part (its counts, its
  kinds of change) reads what the rebuilt change would do. When no part of
  the proposal has anything left (every part takes notes and none of its
  notes is there), it is refused: "the notes it changed are no longer
  there". A transform with a write joined on another track comes back
  with each part rebuilt by its own rule, so with its notes gone it comes
  back as the write alone.
- **A part that would change nothing is dropped.** That is one whose
  notes taken, as they are now, are exactly the notes it adds: a write's
  bars that hold just what it writes, or a transform's notes that are each
  already their proposed selves. The rest of the proposal still comes
  back. When every part of every variation is dropped, it is refused: "it
  would change nothing now". A variation left with no part stays, so every
  variation comes back, and every track takes the variation it was picked
  from before (`Proposal::picks`).
- **Whole or nothing.** It is refused, changing nothing, when a part's
  track is gone, when a part reaches past the end of the project (checked
  on the part as kept, so a transform cut off by a shorter project says
  so rather than that its notes are gone),
  or when a rebuilt variation no longer applies (`tried` fails, as after a sound
  change to the drum kit). Each refusal is worded in the core (ADR 3), from
  one `BringBackError` in one function, in two ways that differ only in how
  a name is said. Claude's words (`Display`) quote a track or variation
  name with `quoted_name`, as its context does, so a name can never pass
  for the app's own words. The card's words (`shown`) put the plain name in
  “ ”. The shell sends both, and the tool reads one and the notice the
  other. Both start "Can't bring back: ". A track is named as it was when
  the part was proposed: each `Part` keeps its `track_name`, because the
  user knew it by that name.
- **A new id.** The rebuilt proposal opens under the next proposal id, in
  place of any open proposal, which is set aside as `Replaced`. The kept
  entry leaves the list, and the proposal is heard, as any new one is.
  Set aside again, it goes in under its new id as the newest. The old
  card keeps the old id and reads "Brought back below".

## Consequences

- A brought-back proposal is a proposal like any other: it joins, A/Bs,
  accepts and is set aside as usual.
- Its card is a new card: at the foot of the chat under a notice when the
  user brings it back, or under Claude's reply when Claude does.
- What the rebuild refuses is worked out from the kept proposal and the
  project alone, so the same functions say ahead of a press whether a
  proposal can come back. `Session::set_aside_now()` runs the rebuild that
  `bring_back` runs for each kept proposal and keeps only its answer. The
  shell puts the card's words for a refusal in every project view, so a
  card's Bring back is disabled with its reason while the music stays as it
  is, and comes back on when it changes. `list` ends each line with "can be
  brought back" or "can't be brought back: <reason>", in Claude's words.
  The rebuild runs for every view, which the caps of ADR 2 (10 proposals,
  20,000 notes) keep small.
- Claude's context says nothing about set-aside proposals. Claude asks for
  the list with `set_aside_proposals`, whose words are the core's.
