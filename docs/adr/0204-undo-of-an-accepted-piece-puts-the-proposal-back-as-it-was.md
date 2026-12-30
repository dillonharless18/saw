# 204. Undo of an accepted piece puts the proposal back as it was

Amends ADR 198.

## Context

locks-and-partial-accept ticket 06. ADR 198 let the user accept some bars of a proposal as one undo step, the rest staying open; an Undo of that piece, as any undo, set the rest aside, and Bring back rebuilt it without the undone bars. On trying it the user agreed (2026-12-30) that Undo should return them to the open proposal as it was before they accepted. Every other undo with a proposal open is unchanged.

## Decision

- **A piece is remembered with its undo step.** When an accept takes some bars, `Session` keeps a `Piece` (`pieces.rs`): the proposal just before it (its variations, picks and bars marked), whether it was heard, the bars accepted from it so far, the bars it took, the rest it left, the tracks it took and the next proposal number then.
- **Undo of a piece puts the proposal back.** When the step Undo would take back is a piece's, and the rest is still as that piece left it, the undo takes the piece out and opens the proposal as it was just before it: the same number, the same picks and bars marked, the same bars accepted, heard as it was. "As the piece left it" means the rest is open with the same number and the same variations, or it is not open, no proposal has opened since, and whatever is set aside under that number is the rest itself or the tracks it left out, unchanged (so not a rest Claude joined before it was set aside). So it holds after the last piece closed the proposal, after the rest was rejected, and after a hand edit set it aside and that edit was undone. A set-aside entry under that number (the left-out rest of a last piece, or the rest set aside since) leaves the list, since the proposal reopened holds it. Claude's record of its last proposal says it is still open.
- **Redo takes the piece again.** When the step Redo would put back is a piece's, and the open proposal is the one it was taken from (the same number and variations), the redo does just what the accept did: the rest opens, or, when nothing taken in is left, the proposal closes as an accept and what was left out is set aside (ADR 196). Picks changed between the Undo and the Redo are not kept: Redo returns to the moment after the piece. If the reopened proposal was rejected or set aside before the Redo, and nothing has opened since, the Redo still takes the piece, and the set-aside entry becomes what the piece left (the rest, or the tracks left out, or nothing), keeping why and when it was set aside: as if it had been rejected after the piece. Otherwise Bring back would hold the piece's bars a second time, and a transform's note would be put on twice.
- **Several pieces undo one at a time, newest first**, each back to the proposal before it, because each is its own step.
- **An edit between is undone first, as always.** A hand edit after a piece sets the rest aside (ADR 2); its Undo is an ordinary undo, then the piece's Undo reopens the proposal. A step that keeps the proposal open (a tempo change) is undone first and keeps it open.
- **Otherwise undo is as before.** A whole accept's undo opens nothing. A rest Claude joined since, or any newer proposal, makes the piece's undo an ordinary one: the rest is set aside by it as ADR 2 says. No guess is made about merging what was joined into the earlier proposal.
- **Ask Before Discarding does not ask** for such an undo or redo: `would_set_aside` says no, since nothing is set aside.
- **Why it stays valid.** Notes change only through undo steps, so when the piece's step is the next to undo, every later step has been undone and the music is as it was when the piece was taken: the proposal before it applies as it did then.
- **What Claude is told.** Nothing about the undo itself, and Claude's earlier reply in the chat stays as it was written, as it does after any undo: the message's context describes the open proposal as it now is, which already says which bars are marked and which were accepted. The card and the bar over the roll read the same `barsAccepted`, so "Bars 3–4 accepted · the rest stays open" goes with the piece; neither gains words.

Considered and not taken:
- **Keep the bars accepted and the pieces inside the proposal.** The proposal is what is heard and saved; the pieces belong to the undo history, so they sit on `Session` beside it, keyed by step.
- **Reopen whatever is in the way.** Setting aside a newer proposal, or folding a join into the earlier one, to reopen the old one is a guess the user did not ask for.

## Consequences

- A property test (`tests/all/some_bars.rs`) takes every way of cutting the eight bars into at most three pieces, in every order, for writes and copies and for transforms, with a track left out and variations picked, and walks Undo and Redo back and forth: after each Undo the session equals the moment before that piece (the song, what is heard, the open proposal, what Accept would write, the bars accepted, the set-aside list), after each Redo the moment after it, and every piece undone then accepted whole equals the whole accept.
- Tests pin the cases where nothing is open: a rest Claude joined and the user rejected, or set aside by an earlier piece's ordinary undo, stays set aside; Undo, Reject, Redo and Bring back is still the whole accept.
- The stand-in engine (`ui/testing/fakeBridge.ts`) follows the rule, for the preview.
