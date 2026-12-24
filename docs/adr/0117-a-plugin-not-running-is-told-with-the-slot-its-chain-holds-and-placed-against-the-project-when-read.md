# 117. A plugin not running is told with the slot its chain holds, and placed against the project when it is read

## Context

The session keeps which plugins are not running (`PluginsNotRunning`),
told by the plugin watcher every 250 ms. It named an effect by strip and
place. A hand edit that removes or moves an effect changes the places of
the effects below it, and answers with a view built before the watcher
looks again, so a missing or stopped plugin's greyed lanes were gone
from that view (bug 474). ADR 108 fixed the same blink for a running
plugin's knobs by keeping what was read by the effect's slot.

## Decision

- **An effect not running is told with the slot its chain holds for
  it,** beside its strip and place. Missing, late and stopped effects
  come from kept chains, which hold their slots (ADR 108). An effect
  still starting comes from a chain waiting to start, which holds none,
  so it is told by place alone, as are instruments and the effects of a
  chain that forgot its slots for another project.
- **The list is placed against the project when it is read.**
  `placed_in` moves each effect told with a slot to where that slot
  stands now, on whatever strip, and leaves it out if the slot is gone.
  The lanes' list and Claude's words read the placed list
  (`Session::plugins_not_running_where_they_stand`).
- **The watcher compares the list as told.** Whether the session is told
  again, and whether the page hears of it, is unchanged.

## Consequences

- A missing or stopped plugin's lanes, and Claude's words about it, stay
  on it when an effect above it goes or moves.
- If the watcher looks while the strip's chain restarts, the plugin may
  be told as starting at its new place and list no lanes until the
  restart ends: a plugin still starting lists no lanes (mixer 62).
- An effect still starting is told by place, so after an edit it may
  stand over another effect until the watcher looks again, and hide
  that effect's lanes for that time.
- The mixer's greyed effect slots read the plugins view the watcher
  sends, by place, and still blink until its next look (bug 501).
