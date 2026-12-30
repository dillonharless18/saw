# 196. A track left out of a proposal is one more pick

## Context

locks-and-partial-accept ticket 03. A proposal's card has a row per track, each picking a variation (ADR 2, `picks.rs`). The user wants to take some tracks of a proposal and keep the others as they are, hearing exactly what Accept would do, without losing what was left out.

## Decision

- **Left out lives in `Picks`**, beside each track's variation (`Picks::left_out`), not in a second mechanism. Everything that carries picks carries it: set-aside, bring back, the saved set-aside file (`left_out`), a refused accept. The variation a left-out track had is kept, so taking it back in brings the same variation.
- **`Proposal::picked()` skips a left-out track.** `Session::audible` and `Session::accept` both read `picked()`, so what is heard is what Accept does. A property test over every pick and every left-out set of a three-variation, four-track proposal checks it.
- **Picking a variation is a pick too**: for one track it takes that track back in; for every track it takes every track back in, as it already replaces each track's own pick.
- **Only a proposal with more than one row** can leave a track out (`Proposal::can_leave_out`), and only a row's track. One track left out of a one-track proposal would be a reject.
- **With every row left out, Accept is refused** (`CommandError::EveryTrackLeftOut`), changing nothing, and the page does not offer it.
- **More written on a left-out track stays left out.** Left out is kept by track, and a write in the same proposal does not touch picks: the user switched the track off, and Claude adding to it should not switch it back on.
- **What was left out is set aside under the same number** when the rest is accepted (`WhySetAside::LeftOut`): each variation's parts on the left-out tracks, the picks as they were, every track taken in. So the card that was accepted offers Bring back for it, and bringing it back rebuilds it as ADR 19 says. The accepted card saves the names left out and, only then, its number, so it can say so and offer Bring back when the chat is reopened.
- **Claude** leaves a track out with `pick_variation` and the variation `"left out"`, and takes it back with `"taken in"`; a variation really labelled so is picked as a variation. This is said in the message's context while an open proposal has more than one row, not in the tool's description, so the fixed text sent with every request does not grow. The context names the tracks left out, and after an accept that left some out, which were taken, which were left out, and that the rest is set aside (`Became::Accepted { taken, left_out }`, also told to outside apps).

Considered and not taken:
- **Left out as a variation index past the last** (a "none" variation). It would lose the variation the track had, and every reader of a pick would have to know the index is not a variation.
- **Dropping what was left out.** Nothing but a successful accept drops a proposal (ADR 2), and what was left out was not accepted.

## Consequences

- Accepting only some bars (ticket 04) keeps the rest open rather than setting it aside; a left-out track is simply a part not taken in any of those accepts, and stays in the open rest.
- A new reader of "what the proposal would do" goes through `picked()`, as ADR 2 already asks, and so leaves left-out tracks alone.
