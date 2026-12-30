# 198. Accepting some bars cuts each part note by note, and the rest stays open

## Context

locks-and-partial-accept ticket 04. The user wants to mark a stretch of bars on an open proposal and accept just those, keep the rest open to take more or reject, with each accept one undo step. A proposal's parts (ADR 2) take notes away (`removed`) and put notes on (`added`); a transform's part also pairs each old note with its proposed self (`paired`, ADR 19). A note can ring past a bar line, and a transform can move a note across one. Whatever order the pieces are taken in, no note may be doubled or lost, and what is heard must be what Accept does.

## Decision

- **The bars are one more pick.** `Picks::bars` holds the stretch marked, beside each track's variation and left out (ADR 196). `Proposal::taken` cuts each taken-in track's picked part to it, and `Session::audible`, `Session::accept` and the page's view of the parts all read `taken`, so what is heard is what Accept does.
- **A note goes with the bar it starts in.** A note taken away goes with the bar where it starts now (where it is first heard on the part's track); a note put on, with the bar where it starts. A long note is not cut.
- **A changed or moved note is two halves.** When a pair's old note and its proposed self start in different bars, taking the old note's bar takes it away and taking the new one's bar puts it on. So accepting bars 5–8 leaves bars 5–8 exactly as heard and changes nothing outside them. Each half is in exactly one piece, so nothing is doubled or lost. A pair whose two halves fall in one piece goes with it whole. In the rest, a pair whose new note was already put on stays a pair with that note missing from `added`: it still says which old note to take away, also when the rest is brought back. A pair whose old note was already taken away is dropped, its new note kept on its own in `added`.
- **The rest stays open under the same number.** After a piece, every variation's part on a taken-in track loses the bars taken, whichever variation was picked there, even one that leaves the track as it is, since those bars of that track are settled, as a whole accept settles every bar; a left-out track keeps every bar. A part with nothing left to take away or put on is dropped. While a taken-in track still has a row, the rest stays open, heard, with no bars marked; otherwise the proposal closes as a whole accept does, and what was left out is set aside (ADR 196). `Session::bars_accepted` remembers the bars taken from the open proposal, for the card and for Claude's context.
- **The rest stays valid** because nothing else changes the music under an open proposal: a hand edit, an undo or a redo closes it (ADR 2), except the undo and redo of a piece (ADR 204). A piece takes away and puts on only halves the rest no longer holds. Bring back (ADR 19) rebuilds a part that takes notes from its pairs and puts on every note in `added`, which for a part straight from a transform are the pairs' new notes, as before.
- **An undo of a piece** undoes that piece alone, since each is its own step, and puts the proposal back as it was before that piece (ADR 204). Until ADR 204 it set the open rest aside, as any undo does.
- **Marked bars are a choice for now**: they are cleared when a proposal is set aside, and the saved set-aside file does not keep them.
- **Bars that change nothing** are refused (`CommandError::NothingInTheBars`), and the proposal stays as it was.
- **Nothing in a proposal cannot be split by bars.** A proposal holds only notes and the clips made to hold them; a tempo, a sound or an effect is never in one. A piece makes clips only in its own bars, so pieces may leave a clip cut where a whole accept would make one clip; the notes heard are the same.
- **Claude** marks bars with `pick_variation`, no track, and the variation "only bars 5 to 8" or "only bar 5", and clears them with "every bar"; a variation really labelled so is picked as a variation. This is said in the message's context while the open proposal reaches over more than one bar, as leaving out is (ADR 196), so the fixed text does not grow. The context says which bars are marked and which have been accepted.

Considered and not taken:
- **A pair goes whole with the bar its new note starts in.** Simpler to store, but accepting bars 5–8 would then empty a bar outside them, or leave a note in them that was not heard there.
- **Accept some bars without marking them first.** One step less, but what is heard would not be what Accept does.
- **Undo of a piece puts its bars back into the open proposal.** Not taken at first, since no undo reopened a proposal; the user asked for it on trying it, and ADR 204 makes it the rule for a piece only.

## Consequences

- A property test (`tests/all/some_bars.rs`) takes every way of cutting an eight-bar proposal into at most four stretches, in every order, for writes and copies in variations and for transforms joined with writes, with a track left out, and checks each against the whole accept, and each piece against what was heard.
- A new reader of "what the proposal would do" goes through `Proposal::taken`.
