# 144. The page finds an effect not running by the slot it is told with

## Context

ADR 117 told each missing, late or stopped effect with the slot its chain
holds, and placed the list against the project when the session reads it.
The page's plugins view still named an effect by strip and place, and
only the plugin watcher sends that view. An edit that removes or moves an
effect answers with a new project view at once, so until the watcher's
next look the page matched the old places against the new chains: the
greyed slot left a missing effect, and could land on the effect that took
its place (bug 501).

## Decision

- **The plugins view sends each effect's slot when it was told with one**
  (`NotRunningView::slot`, from `PluginsNotRunning::states_with_slots`).
  Where a place is told more than one state, the slot is the one told
  with the state the page is shown.
- **The project view gives each strip's effect slots, in place order**:
  `effectSlots` on each track and bus, `masterEffectSlots` for the master.
- **The page matches an effect told with a slot by that slot alone**, on
  any strip (`effectStateAt`). One told without a slot, an effect still
  starting, is matched by strip and place as before.

## Consequences

- A missing or late effect's greyed slot stays on it when an effect above
  it goes or moves, or it moves to another strip, whichever of the two
  views reaches the page first. An effect whose slot is gone greys nothing.
- An effect still starting is still matched by place, so for a moment
  after an edit it may grey the effect that took its place (ADR 117).
- An effect found by its slot is found before one still starting is found
  by place, so the two never stand on the same effect.
- Right after another project is opened, the page still holds the closed
  project's plugins view until the watcher looks; slot ids repeat across
  projects, so an effect may be greyed for that moment, as places were
  before (bug 580).
- A stopped effect is not in the plugins view; the page shows it by the
  strip's stopped notice, as before.
- The stand-in bridge's strips carry no slots, and its plugins views none,
  so it matches by place.
