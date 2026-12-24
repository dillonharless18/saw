# 108. What SAW has read of a plugin's knobs is kept by the effect's slot, and the running helper says which slot it runs for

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

- **What was read is kept by the effect's slot.** `ControlsOf` holds a
  `PluginSlot`: an effect's slot id, or the track for a track's
  instrument. A slot id never changes when its effect moves, and is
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
  whenever a chain is kept across an edit, as it follows the switches. A
  helper's read is told to the session under the slot it runs for, not
  the place it runs at. While a chain restarts, the old chain's reads
  still carry their own slots.
- **Nothing is told again in the edit paths.** The view after any edit,
  undo, redo or accepted proposal finds the knobs by slot with what the
  session already holds.

## Consequences

- The values in a view built right after an edit are those of the
  watcher's last look, as they always were for a knob turned in a
  plugin's window.
- A new effect of the same plugin put where another stood has a new
  slot, so it lists no knobs until its own are read.
- An effect moved to another strip stops on the old strip at once and
  starts on the new one. If the watcher looks before it has started, the
  session is told nothing for its slot and its lanes are away until it
  runs, as for any plugin still starting.
- A chain whose plugins refused their new states (two of one plugin
  swapped) follows the project's slots at once and is restarted; until
  the restart ends a plugin may be read under the other's slot.
- Whether a plugin is missing or stopped is still kept by place
  (`PluginsNotRunning`), so a missing plugin's greyed lanes can still be
  away for one look of the watcher after an effect above it goes (bug
  474).
- A knob grabbed in a plugin's window is still told by place and matched
  to the project as it stands (ADR 96).
- ADR 94 stands: the engine's running effect follows the curves of the
  place it was started for.
