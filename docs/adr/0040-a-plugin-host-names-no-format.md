# 40. A plugin host names no format

## Context

SAW will host plugins out of process (plugins-and-voice decision 10), and
Audio Units first (decision 9), but the user wants SAW to run on Windows
later, where plugins come as VST3 ("Seams for Windows" in that plan). The
host process (ticket 13c) needs one interface that every format
implements, and messages between SAW and that process that a Windows host
could answer unchanged. ADR 26 named `Effect` in `saw-engine` as "the
seam a plugin host implements"; that was written before the host was
known to sit in another process.

## Decision

- **The host is its own crate, `saw-plugin-host`, with no dependencies
  but the Audio Unit format's.** It runs alone in the helper process,
  without the engine, its audio device or the core. On macOS only, its
  Audio Unit module (13b) binds AudioToolbox through
  `objc2-audio-toolbox`, `objc2-core-audio-types` and
  `objc2-core-foundation`, the `objc2` family the user approved
  (plugins-and-voice decision 11); elsewhere it depends on nothing.
- **It has its own `Plugin` trait and `Frame`,** not the engine's
  `Instrument`, `Effect` or `Stereo`. A plugin is driven a block at a
  time, with the block's notes each at a frame inside it, because the
  block is what crosses into the helper; it also hands out its state as
  bytes and reports its latency and tail. On SAW's side, the link to the
  helper (13c) implements the engine's `Instrument`, and later `Effect`
  for effect plugins (ticket 16): that link, not the plugin, is now what
  ADR 26's seam bullet means.
- **A format is a value, `Format { prefix, load }`.** The host holds the
  formats it is built with and picks one by the plugin id's prefix, the
  text before its first colon. The Audio Unit format (13b) is one such
  value, in a macOS-only module; a VST3 one would sit beside it. A fake
  format (`fake:tone`) is part of the crate so the helper can be tested
  without a real plugin.
- **The core parses a plugin id in full, the host only by prefix.**
  `saw_core::PluginId` knows each format's parts (an Audio Unit's three
  four-character codes) and refuses formats SAW cannot host, for the
  project's sake. The host does not depend on the core, so it splits off
  the prefix itself and leaves the rest to the format. Both split at the
  first colon.
- **Control is messages, sound is not.** `Request` and `Reply` (load,
  get and set state, reset, report latency and tail) carry no format's
  name; `Host::render` is a direct call, because 13c moves blocks through
  shared memory. Rendering a block longer than the `Setup`'s most frames
  is refused and gives silence.

## Consequences

- Nothing in the interface or the messages names a format; a test reads
  those source files and fails if one does.
- Parameter-change events and the plugin's window, also in "Seams for
  Windows", join the interface with tickets 14 and 16.
