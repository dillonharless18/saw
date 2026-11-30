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
- **A part that would change nothing is dropped.** That is one whose bars
  now hold exactly the notes it adds, nothing included. The rest of the
  proposal still comes back. When every part of every variation is
  dropped, it is refused: "it would change nothing now". A variation left
  with no part stays, so every variation comes back with the same one
  selected.
- **Whole or nothing.** It is refused, changing nothing, when a part's
  track is gone, when a part reaches past the end of the project, or when
  a rebuilt variation no longer applies (`tried` fails, as after a sound
  change to the drum kit). Each refusal is worded in the core (ADR 3), from
  one `BringBackError` in one function, in two ways that differ only in how
  a name is said. Claude's words (`Display`) quote a track or variation
  name with `quoted_name`, as its context does, so a name can never pass
  for the app's own words. The card's words (`shown`) put the plain name in
  “ ”. The shell sends both, and the tool reads one and the notice the
  other. Both start "Can't bring back: ". A track is named as it was when
  the part was proposed: each `Part` keeps its `track_name`, because the
  user knew it by that name.
- **A transform's part is not brought back yet.** `Takes::Notes` is refused
  and its card offers no Bring back, until the rule for it (keep each
  pair whose note still exists) is built.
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
  project alone, so the same functions can say ahead of a press whether a
  proposal can come back.
- Claude's context says nothing about set-aside proposals. Claude asks for
  the list with `set_aside_proposals`, whose words are the core's.
