# 30. MIDI inputs are looked for once a second, off the audio thread

## Context

Recording ticket 12 lets a keyboard be plugged in or pulled out while
the app runs. midir has no callback for an input appearing or going, so
the inputs must be listed again and again. A pulled keyboard sends no
key-up for what it held, and a live note never ends of itself (ADR 23),
so without help it would hang.

## Decision

- **A watcher thread in the shell looks again every second.**
  `spawn_keyboard_watcher` (`src-tauri/src/keyboard.rs`) takes the
  `keyboards` lock, calls `Keyboards::look_again`, and on a change logs
  the list and emits `keyboards` with the names. The audio thread takes
  no part; the MIDI callback threads only push keys, as before.
- **Launch and hot-plug are one path.** `play_keys` opens the first set
  with the same `look_again`. An input source is two operations,
  `listed` and `open`; the real one lists through one midir client kept
  for the app's life and opens each input through a fresh client found
  by its port id, and the fake lists what a test plugs in.
- **Inputs are told apart by port id (`InputId`), not by name,** so two
  keyboards of the same model both open. A pure `plugged` step says what
  appeared and what went. What went is dropped, which closes its connection. What
  appeared is opened on a port number never used before, so a new input
  never takes on a gone one's half-read message or running status.
- **An input that went while open sends all-keys-up.** The engine lets
  go of every live voice and ends every held note of a recording at the
  tick heard (ADR 27), and the router forgets every held key, so a
  later key-up goes nowhere. A key held on another keyboard at that
  moment is let go too: the router keys held notes by pitch, not by
  keyboard, and the case is rare.
- **An input that would not open is tried again at each look,** so a
  keyboard that failed to open just as it was plugged in still comes,
  and a port number is used up only by an input that opened. Its
  failure is logged once, not every second.
- **The first MIDI client is made on the main thread at launch,** before
  the window. CoreMIDI refreshes its list of sources on the run loop of
  the thread that made the process's first client, and the main thread
  runs one; the watcher thread has none.
- **The UI subscribes, then pulls once.** Once a list has been heard,
  the pull's answer is ignored, so a stale answer cannot overwrite it.

## Consequences

- A keyboard is found or dropped within about a second, plus the time
  to open it.
- The `keyboards` lock is held while inputs are listed and opened, and
  the keys' lock is taken under it for all-keys-up (ADR 9).
- Listing every second costs a call into CoreMIDI per source, and an
  input that keeps refusing makes a midir client at each look. If midir
  gains a hot-plug callback, the watcher can go.
- A keyboard pulled out and plugged back in within one look may keep its
  CoreMIDI id and so is never seen to go: no all-keys-up is sent for it.
