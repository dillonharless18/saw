# 23. Live keys play through their track's strip, outside the transport

## Context

Recording ticket 9 lets a keyboard play a track live: a key-down sounds
at once and a key-up releases it, whether stopped or playing, at the
track's level and pan and sent to the reverb with the track. The
sequence's sources cannot carry it. Before this, the music path ran only
while the transport fade was above silence; the fade scaled the mix of
every strip (ADR 16); stopped, the rewind reset the synth and the kit; a
seek or a wrap released every voice; and a load released every voice
whose note the new sequence lacked (ADR 13). A held live key would have
been cut by each of them.

## Decision

- **Live keys come in on a queue of their own.**
  `EngineHandle::take_live_keys` hands out a `LiveKeys` once: an `rtrb`
  ring of 1,024, separate from the command queue, so the thread reading
  the keyboard pushes without the engine's lock (ADR 9). It carries a
  key-down or key-up for a track, or all-keys-up. A full ring drops the
  key, as a full command queue does. The processor drains it after the
  commands each block, so a key sees the sequence a load in the same
  block brought.
- **The sequence says what a key plays.** It carries each track's sound
  and glide time beside the notes. `Sequence::press` is a pure step from
  a track, pitch and velocity to the strip slot and how it is played: a
  chord voice, a one-note voice that glides, a pad, or nothing for a
  drum key that is no pad or a track the sequence does not list.
- **Live voices are pools of their own** (`crates/saw-engine/src/live.rs`):
  16 chord voices, 64 one-note voices and a kit of 16 hits, apart from
  the sequence's, as the pad preview's kit is. A held note never ends of
  itself; its key-up releases the voices held for its pitch on its
  track, and all-keys-up releases every live voice but lets ringing pads
  ring out, since a pad has no key-up. Each key-down is numbered and
  the number stands as its start tick, so on a sound that plays one note
  at a time the newest key takes the track's voice, as a later written
  note does, and glides there while the key it takes over is still held.
- **Only a load touches a live voice,** and only to move it: to its
  track's new slot, or onto the leftover path at the gains its slot had
  if its track went away. A seek, a wrap, Stop, the fade and the rewind
  act on the sequence's sources alone.
- **The fade scales the sequence's sources on their way into the
  strips; live voices go in unscaled.** One mix of the strips then hears
  both at the track's gains, and a send that reads a strip (the reverb,
  mixer 12) takes both. Since the strips are linear this is the same
  sum as fading the mix, up to rounding during the 20 ms fade, and
  exact at full level, so renders and exports are unchanged.
- **The strips glide every frame, stopped too,** so a level or pan
  change made near Stop still reaches a live key. A load or Play
  settles them at once only when nothing sounds at all, live voices
  included, so muting a track while its live key rings glides instead of
  clicking.

## Consequences

- A live note and a written one on the same one-note track can sound
  together; one at a time holds among live keys.
- An export never has live notes in it: it renders through an engine of
  its own whose live queue is never handed out.
- A key-up lost to a full ring leaves its note held until all-keys-up.
