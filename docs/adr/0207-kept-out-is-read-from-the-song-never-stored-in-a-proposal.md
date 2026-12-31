# 207. Kept out is read from the song, never stored in a proposal

Amends ADR 202.

## Context

ADR 202 kept a track's part out of an open proposal with `Picks::kept_out`, a copy of the song's Keep AI Out switches that the session refreshed after every step. The copy was refreshed by hand in three places (a step, the undo of an accepted piece, its redo), and a proposal opened any other way carried a stale or empty copy: one brought back after AI was let in still kept the track out (bug 759), and one Claude proposed again with a part the open proposal already held kept nothing out (bug 760). The plugin-control check tested `Track::locked` by hand, outside both funnels. Locks 02 (kept-out bars) would have had to extend each of those places.

## Decision

- **One question answers what AI is kept out of:** `Locks`, read from the song by `Project::locks` (`locks.rs`), and `Project::kept_out_among`, which names the kept-out tracks of a list as the `KeptOut` reason. `Project::locked_tracks`, which the funnels' checks (`kept_out_changed`, `kept_out_proposed`) read, goes through `Locks`; plugin controls asked by AI and taking a track back into a proposal ask `kept_out_among`.
- **A proposal stores no lock state.** `Picks` holds only what the user picked and left out. Whatever reads a proposal and depends on the switches takes `Locks`: its rows (a row is out when the user left it out or the song keeps AI out of its track), what Accept takes, the refusal of an Accept, the rest set aside, a piece undone or redone, and the words told to Claude and outside apps. The open proposal is read with the song's `Locks`.
- **A set-aside card is read with no locks** (`Locks::none`). The card shows every part it would bring back, and Bring back is what refuses it while its track is kept out (ADR 202).

## Consequences

- What changes for the user: bugs 759 and 760 are fixed. Claude's list of set-aside proposals now names the part on a kept-out track of a proposal rejected or replaced while that track was kept out, as its card already showed it, beside the reason it can't be brought back; before, the list left that part out.
- Locks 02 adds bars to `Locks` and to the two checks in `locks.rs`; nothing else keeps a copy to refresh.
- What a proposal shows, takes and says takes `Locks`, so the compiler names every such reader. `Proposal::picked_ignoring_locks` and `Picks::leaves_out` answer for the user's picks alone, and say so.
