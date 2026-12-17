# 77. Built-in effects behind the effect port

## Context

Mixer tickets 44 to 47. The user wants SAW's own reverb back, "exactly like
a reverb plugin": in any effect slot, on a track, a bus or the master, and
saved with the project, after ADR 74 removed the shared reverb. A strip's
effects are `PluginRef`s, which saving, undo, the picker, Claude's effect
operations and moving between strips all handle. Until now every effect ran
in a plugin helper process.

## Decision

- **A built-in effect is a `PluginRef` with a reserved id.** SAW's Reverb is
  `saw:reverb`. No scan makes a `saw:` id. Its settings are the same `state`
  bytes a plugin keeps (`[size, mix]`, read by the engine's `ReverbSetting`).
  So saving, undo, Claude's add, remove, move and switch, and moving between
  strips need no case for it.
- **It is listed as if a scan had found it.** The plugin scan always holds
  the built-ins, ahead of what it finds, before the first scan and through
  every rescan (`built_in_effects`). The picker, slot labels, notices and
  Claude's list of effects read that one list, so it shows as "Reverb (SAW)"
  under Reverb, and Claude can add it, with nothing installed.
- **Only the starting port tells a built-in from a plugin.** The port
  `StartsEffects` (mixer 45) has a second adapter, `BuiltInsFirst`, which
  starts a built-in id in process and hands any other id to the plugin
  helper. Live play and export both start effects through it. What keeps a
  started effect running is `HeldBy::InProcess` rather than a helper; a kept
  in-process effect is never down or missing.
- **A built-in's new state starts its chain again** (superseded by the
  update below). There is no helper to
  hand the new state to, so the strip's chain is started again with it, as
  for a plugin that refuses a state. Live control changes are ticket 48's.

## Consequences

- A project using SAW's Reverb opens, plays and exports with no plugin
  scanned and no plugin helper.
- A second built-in effect is one more `Found` value and one more arm in
  `built_in_started`.
- "No effects found" never shows in the picker, since SAW's Reverb is always
  there.
- Its window and its controls for Claude came with ticket 48 (see the
  update below).

## Update, mixer 48

- **A built-in's new state is taken in place.** Starting the chain again
  restarted every plugin beside it at each knob move, and cut its tail. A
  built-in now hands out a dial when it starts (`BuiltInDial`, over the
  engine's lock-free `ReverbDial`), held as `HeldBy::InProcess(dial)`. A new
  state, from an undo, Claude or a knob, turns the dial; the reverb glides
  there as it already glides between settings, and nothing starts again.
- **Its controls are read from its state bytes.** `built_in_controls` lists
  Size and Mix and `built_in_with` writes new bytes, so Claude's
  plugin_controls and set_plugin_controls reach it by the path every plugin
  takes, and the undo card comes with it.
- **SAW draws its window in the page**, a small floating window like the
  sound settings window, rather than a plugin window: the slot's click opens
  it for a built-in id and asks the shell for a plugin window otherwise.

## Update, mixer 51

- **A new built-in is added with its starting state written.** SAW's Reverb
  starts at Size 50 and Mix 40 (the user, 2026-12-17), written as its bytes
  `[50, 40]` when it is added (`as_added`), by the picker and by Claude, whose
  core learns the bytes as `PluginFound::starts_with`. Empty bytes still read
  as Size 50 and Mix 50 (`ReverbSetting::WITHOUT_STATE`), because a reverb
  added before this and never turned was saved with none: reading them as 40
  would change how those projects sound. The window's knob rest is the
  starting value.
