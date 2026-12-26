# 133. Revert asks its own alert again when the song changed while it asked

## Context

File ▸ Revert To asks in a macOS alert of its own, which says "Changes
you have not saved yet will be lost." only when there are some. The
shell read that once, before the alert, and then swapped the backup in
with `whatever_stands` (ADR 104). A change that reached the shell while
the alert was up, or while the backup's audio was read, was dropped
without a word: an outside AI app's edit, a knob in a plugin's own
window (bugs 457).

## Decision

- **The alert notes what it asked about.** Just before the alert, the
  shell holds the work as it stands (`let_go::AskedInItsOwnAlert`, a
  `Standing`), and the alert's words come from it.
- **The swap checks against it, under its locks** (ADR 104's `leave`
  check). The rule is the one Open and New use: the swap goes ahead
  when nothing is unsaved, or when what is unsaved is exactly the work
  the alert said would be lost.
- **A refusal shows the same alert again**, noted afresh, so it now
  says the changes will be lost. No new words. Revert goes ahead;
  Cancel leaves the song as it stands.

## Consequences

- The backup's audio is read again after a refusal.
- A refused swap has forgotten the song's safety copy, as for Open
  (ADR 104); the watcher writes it again after its usual pause.
- Revert still does not keep a running take or count plugin windows
  before it asks; a plugin-window knob in the last quarter second
  before the swap is still dropped (bugs 459). Amended by ADR 164: the
  swap takes what plugin windows sent before it checks.
- Only the reopen at launch still swaps with `whatever_stands`
  (bugs 458).
