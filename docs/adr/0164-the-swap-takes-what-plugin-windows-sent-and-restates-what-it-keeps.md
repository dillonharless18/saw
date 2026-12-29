# 164. The swap takes what plugin windows sent, and gives the helpers it keeps the new song's state

## Context

Bugs 459 and 634. Open, New and Revert settle the plugin windows once before they swap (ADR 104). A knob turned after that settle sat in the helper's channel of edits, which SAW's reader thread fills as the helper writes them. At the swap:

- a helper the swap stopped took its edits with it, so the turn was dropped without a question (459);
- a helper the swap kept (the same plugin on a track of the same id in both songs: track ids are per-file numbers) kept its edits, and the watcher's next look wrote them onto the new song's track, marking it unsaved with the old song's sound (634);
- a helper out on loan was stopped, and its edits went with it.

Settling again at the swap would close open steps, but settling asks each helper and waits up to 500 ms, and the swap holds the session lock (ADR 9).

## Decision

- **The swap takes what has reached SAW.** `replace_session_telling` takes the helpers' lock right after where the project is saved (the ADR 9 order), takes every window edit that has reached SAW (`PluginHelpers::edits_before_another_song`) into the song being left, and then runs the leave check. So a late turn is unsaved work in that song, asked about like any other. Taking them drains channels and never asks a helper. If the check refuses, the session is played again before the answer, as for any change.
- **Helpers on loan too.** A helper's channel of edits is shared (`saw_plugin_host::link::EditsHeard`): a loan keeps a handle, so the swap drains a lent helper's edits as well. The handle's lock is held only to drain the channel. A loan heading for a state a play gives (an undo, a refused set put back, bug 618) is passed by until that state is given: edits made before it are overtaken (ADR 43). Once the plugin has taken it, the loan's edits are the song's now open and are taken like any other (bug 718): the loan marks its state given after it drops the edits written ahead of its reply, so the swap that sees the mark finds only later ones in the channel. A loan giving an effect its state back where a curve let go of a knob is not marked so; its edits are taken and asked about, which can ask once more than needed.
- **A helper the swap keeps whose window was opened is given the new song's state,** even when that state matches what SAW last heard. Its plugin may have changed since its last edit (an open step, or a change the plugin never told of), so its state is in doubt. The state is given through the restate loan (bug 618), with no lock held. The edits it wrote before taking the new state belong to the old song: they are drained and dropped both before the state is given and after its reply, since a helper writes each edit ahead of its reply. Edits after the reply are the new song's. Until it is given that state, or restarted in its place (a turn that changed its latency restarts it), the edits it writes are dropped as they come in.

## Consequences

- A turn still in an open step at the swap (the knob still held, or moved under 500 ms ago with no end) is not yet an edit, and learning it would mean asking the helper. It is dropped without a question, and it never reaches the new song: the state given overtakes it. The same holds for a helper stopped at the swap, a loan included.
- A turn made in the new song while its state is being given is overtaken by that state.
- A kept plugin whose window was opened takes the new song's state on every Open, New or Revert, even an unchanged one; for a sampler that is a reload. Plugins whose window was never opened make no edits (ADR 43) and are not given it.
- Taking the edits that came in is checked by the property test (ADR 157), which looks once more after the swap; the state given to a kept helper is checked with the fake helper in `tests/all/plugin_windows_at_a_swap.rs`.
