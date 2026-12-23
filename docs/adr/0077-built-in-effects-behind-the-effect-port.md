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

## Update, mixer 53

- **SAW's Filter is the second built-in**, `saw:filter`: Mode, Cutoff and
  Resonance in its state bytes (`[mode, resonance, cutoff as an f32]`), read
  by the engine's `FilterSetting`, with bad or missing bytes read as a
  low-pass fully open.
- **The built-ins are a table.** Each row gives an id, a name and kind for
  the list, its starting state, its controls, how settings become state and
  how it starts; `built_in_effects`, `as_added`, `built_in_controls`,
  `built_in_with` and `BuiltInsFirst` read the table. A third built-in is a
  row and one arm of `BuiltInDial`.
- **One dial for every built-in.** The engine's `Dial` holds a built-in's
  numbers in atomics, read once per run; `ReverbDial` and `FilterDial` are
  views of it.
- **The filter is a linear trapezoidal-integrated state-variable filter**
  (Simper, Cytomic, 2013), whose coefficients are worked out every sample
  from a cutoff, damping and output mix that glide toward the dial's aim. So
  its cutoff can change at any frame without a click, which the wobble
  (mixer 55) and curves on its knobs (mixer 57) rely on.

## Update, mixer 54

- **Every built-in has a window SAW draws, and that is one fact.** The
  shell's effects list marks each built-in `drawn`, and the page opens SAW's
  window for a slot whose effect the list marks so, titled with the list's
  name. The page keeps no list of its own, so a new built-in gets its window
  with no change to the page.
- **The window draws what the controls say.** A control with value names is
  a choice (a row of switches); any other is a knob, and a knob in hertz
  moves on a logarithmic scale in 100 steps. So SAW's Filter's window is the
  Reverb's window with its Mode above its knobs.

## Update, mixer 55

- **SAW's Filter wobbles, in the bytes it already had room for.** Its state
  bytes grow to `[mode, resonance, cutoff as an f32, wobble rate, wobble
  depth, wobble shape]`. Mixer 53 left bytes after the sixth for later
  settings, so a filter saved before reads its wobble as off (depth 50, sine)
  and renders bit for bit as before, and the project file keeps its version.
- **A built-in learns the song's place through `Effect::told`**, the door
  plugins already use: the effect chain tells each effect the transport (song
  frame, tempo, meter, cycle) before every run, moved for latency ahead of
  it, in playback, stems and the mix file alike, so a seek or the cycle's
  wrap reaches it on the next run. The filter moves its aim every frame from
  `told.moved_by(frame)`, so a wrap inside a run is followed too.
- **The wobble counts from each bar line** (`Transport::quarter_notes_into_the_bar`,
  by the meter), so it is in the same place every time a bar plays, also in
  meters where a 1/1 wobble is longer than the bar. Stopped, it rests at the
  Cutoff. Its dips go through the filter's own 10 ms glide, so a square's
  edge does not click.
- **The window lays out rows the shell names.** Each control the window
  reads carries a row number from the built-ins table, and a choice of more
  than three names is drawn as a knob that steps through them, so the
  wobble is a row of three knobs under the Cutoff and Resonance.
