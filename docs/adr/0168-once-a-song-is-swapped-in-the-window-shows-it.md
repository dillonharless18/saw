# 168. Once a song is swapped in, the window shows it, and a notice names its song

## Context

Bugs 593 and 592.

Open, New, Revert and the reopen at launch could answer with an error after
the shell had already swapped the song in: the plugins' hand-over, and the
holding of a brought-back song's conversation, each took a lock after the
swap. The page then kept the old song while the shell held the new one, so
edits went to a song the user could not see. Each of those steps fails only on
a poisoned lock, which a build has only when it unwinds on a panic: the
installed SAW is a release build with `panic = "abort"`, so there it cannot
happen, but the dev app and the tests unwind.

The plugin watcher works out who stopped and tells the page afterwards; a swap
in between delivered a "plugin stopped" notice, and its Restart, about the old
song's track or strip onto the new song, where the same ids name other strips
(ADR 148).

## Decision

- **An error before the swap leaves the old song, in the shell and on the
  page. Once the swap took place, the answer is the song swapped in.**
  `replace_session_telling` answers `SwappedIn { view, notice }`. A hand-over
  that fails after the swap becomes a plain notice beside the new song, "The
  song's plugins could not be started: <why>.", joined with the open's own
  notices. New answers like Open, `{ project, name, notice }`.
- **The safety copy's own values are written and read whatever panicked**
  (`held_through_a_panic`): the brought-back conversation and where the song
  is saved are each one value replaced whole, so a panic cannot leave them
  half-written, and the conversation is kept for the safety copy rather than
  dropped. The engine's and the helpers' locks are not read through a panic:
  their state may be half-changed, so their failure is told.
- **A "plugin stopped" notice names its project** (`project`, read with who
  stopped under the plugins lock, as for the plugins view). The page shows it,
  and its Restart, only while it knows it shows that project; one told while
  the page asks after another project waits for the answer. A notice of any
  other project never shows.

## Consequences

- After any swap the page shows what SAW holds, so no edit from the page goes
  to a song it does not show. A song whose plugins could not be handed over
  shows with the notice; its plugins are then as the failure left them.
- A stopped notice of the song shown waits, at most, for the page's plugins
  ask after a swap, a few milliseconds.
- Amends ADR 148's last two consequences.
