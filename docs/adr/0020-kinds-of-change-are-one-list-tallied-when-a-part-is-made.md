# 20. Kinds of change are one list, tallied when a part is made

## Context

A proposal card says how many notes change, and on which tracks, and how
they change: new, moved, transposed and so on. A proposal keeps only
references to the notes it removes, not the notes themselves, so how a
note changed can only be worked out while its old self is at hand. The
card, the saved chat and Claude's tool results must all say the same.

## Decision

- **`KINDS_OF_CHANGE` in `crates/saw-core/src/change.rs` is the one list.**
  Each row is a name (what the chat file saves), a test on one note's
  change, and the card's wording. The shell sends the list to the page on
  the project, as it does the sounds, and the card looks a kind's wording
  up by its name. A new kind is one row. A name, once saved, never
  changes; a name the card does not know is shown as it is.
- **A part is tallied when it is made** (`Part::changed`), and again
  wherever its notes are set anew: a later write that joins it
  (`Project::with_bars_rewritten`) and Bring back's rebuild
  (`bring_back.rs`). Each is a struct update of an older part, so each
  ends in `Part::retallied`, the one place a tally is made, rather than
  carry the old one over.
- **A transform pairs notes; a write or a copy does not.** A part keeps
  its transform's pairs (`Part::paired`, an old note's ref and its new
  self), and a pair is compared note against note, so a note left as it
  is has no kind. The pairs outlive a later write that joins the part,
  for the notes that write leaves alone, and Bring back. Every other
  note is unpaired: a new note the same as one it replaces cancels it
  out, and the rest are new or removed.
- **A note is counted once in its part's total,** even when it is under
  two kinds. A track whose part changes no note has no row; the part is
  still in the proposal.
- **Kit or pitched is read from the old note's sound,** so a new pitch on
  a kit is "on another pad" and elsewhere "transposed".

## Consequences

- Rows for a brought-back or discarded card are the ones last seen in
  the session; the chat file keeps rows only for accepted cards (ADR 5).
- "removed" is a kind, beside the spec's list, so a write that only
  clears notes still shows what it changes.
- Claude is told the same rows, in words from the same list, after a
  write, a copy, a transform and a Bring back, and in the list of
  proposals set aside.
