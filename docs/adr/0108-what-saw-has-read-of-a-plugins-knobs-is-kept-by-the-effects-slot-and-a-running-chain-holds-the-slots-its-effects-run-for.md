# 108. What SAW has read of a plugin's knobs is kept by the effect's slot, and a running chain holds the slots its effects run for

## Context

The session keeps what the shell has read of each running plugin's
knobs: their names, ranges and values. The lanes' list, Claude's
`plugin_controls` and Claude's knob curves all look a plugin's knobs up
there. It was kept by strip, the effect's place on the strip and the
plugin's id, and the shell told it again every 250 ms (the plugin
watcher) and after each of Claude's changes.

A hand edit that removes or moves an effect changes the places of the
effects below it, and answers with a view built before anyone has told
the session again. The plugin at its new place had nothing read, so its
lanes and their switches were gone from that view until the watcher's
next look (bug 407). Two of one plugin on a strip, swapped, each showed
the other's values for that time. About 25 paths get a session ready to
play and build a view, so telling the session again in each would have
to be remembered in each.

An edit that changes a strip's effects restarts the strip's chain, and
the session is let go while the plugins start. For that time the helpers
still run the old chain and the project already holds the new one, so a
place the helpers tell cannot be matched to the project.

## Decision

- **What was read is kept by the effect's slot.** `ControlsOf` says what
  the plugin is held in (`HeldIn`): an effect slot, by its id, or a
  track's instrument, by the track. A slot id never changes when its effect moves, and is
  unique in a project (checked when a file is opened), so the strip is
  no part of the key and an effect moved to another strip is still
  found.
- **The plugin's id stays in the lookup.** Switching an effect to
  another plugin keeps its slot, so what was read of the old plugin must
  not be taken for the new one.
- **A place is turned into a slot against the project when it is
  asked.** Claude and the page still say "effect 2 on Keys"; the session
  finds that place's slot in the project as it stands.
- **A running chain holds its effects' slot ids.** The shell takes them
  from the project when a started chain is handed over, and follows them
  whenever a chain is kept across an edit, as it follows the switches.
  What is read of an effect is told to the session under the slot its
  chain holds for it, not the place it runs at. While a chain restarts,
  the old chain's reads still carry their own slots.
- **A chain waiting to restart for another project forgets its slots.**
  Slot ids are unique in one project, not across two, so when a project
  replaces another the old chains say nothing until they are replaced or
  kept for the new project, which gives them its slots.
- **A set asked of a plugin names the slot it was read in.** Claude's
  set still reaches the helper by place (`ControlsToSet`), so while a
  chain restarts the place may hold another effect. The shell refuses
  the set then ("its strip's effects are restarting. Try again in a
  moment."), where before the read was not found and the session
  refused.
- **Nothing is told again in the edit paths.** The view after any edit,
  undo, redo or accepted proposal finds the knobs by slot with what the
  session already holds.

## Consequences

- The values in a view built right after an edit are those of the
  watcher's last look, as they always were for a knob turned in a
  plugin's window.
- A new effect of the same plugin put where another stood has a new
  slot, so it lists no knobs until its own are read.
- An effect moved to another strip is read from the old strip's chain
  until that chain is replaced, or stopped at once if the move left the
  strip with no effects. If the watcher looks after that and before the
  new strip's chain runs, the session is told nothing for its slot and
  its lanes are away until it runs, as for any plugin still starting.
- A chain whose plugins refused their new states (two of one plugin
  swapped) follows the project's slots at once and is restarted; until
  the restart ends a plugin may be read under the other's slot.
- Whether a plugin is missing or stopped is still kept by place
  (`PluginsNotRunning`), so a missing plugin's greyed lanes can still be
  away for one look of the watcher after an effect above it goes (bug
  474; since ADR 117 it is told with its slot as well).
- A knob grabbed in a plugin's window is still told by place and matched
  to the project as it stands (ADR 96).
- ADR 94 stands: the engine's running effect follows the curves of the
  place it was started for.
