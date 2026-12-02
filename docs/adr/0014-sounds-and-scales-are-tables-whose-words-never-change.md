# 14. Sounds and scales are tables whose words never change

## Context

A track plays its notes with a sound: one of fifteen sounds for pitches,
or the drum kit, whose notes are hits on its pads. A project can be in a
key, a root and a scale. The app's menus, the engine, the project file
and Claude all need to know the same sounds and scales, by the same
words, in the same order. A file saved today must open in every later
build.

## Decision

- **`SOUNDS` and `SCALES` are the one list of each.** They are in the
  order the menus offer them, and the shell sends `SOUNDS` to the page
  as it is. Whatever offers or checks a sound or a scale goes by them.
- **A sound is one row in `Sound::row`:** its word, its name, whether
  its notes are pad hits, the rows an empty track of it opens on, what
  Claude is told it is, and whether it plays one note at a time (the bass
  and the sub bass). The engine and Claude's words read that mark from the row,
  and the shell sends it to the page with the sound. The match makes the compiler ask for a row
  for every new sound. A new sound is that row and a voice in the
  engine (`Played::of` in `crates/saw-engine/src/lib.rs`). A new scale
  is a row in `SCALES`.
- **The words never change once used.** A sound's `id` and a scale's
  `id` are what a project file stores, so renaming one would make old
  files unreadable. The names people see may change.
- **A pitched sound opens on two octaves of rows** from near the bottom
  of where it is played: C3 for most, E1 (the bass guitar's lowest note)
  for the basses, middle C for the flute, and F3, A#2 and C2 for the
  alto, tenor and baritone sax, each sax a size bigger, darker and
  lower than the one before.
- **The kit's eight pads are eight neighbouring pitches from 36 up,**
  kick first and open hat last, so a drum track is eight rows in a row.
  This is not the General MIDI drum map, where the same sounds are
  scattered. A hit's length changes nothing.
- **A clip on several tracks, one of them a kit, is held to the kit's
  rule,** which is the stricter: its notes must be on pads. Otherwise it
  takes the first of those tracks' sounds, and a clip on no track the
  synth's.
- **Claude is told what each track plays, except the synth,** which is
  what a track is taken to be. The warm pad is told as "a soft held
  synth sound", because a pad to a synth player has nothing to do with
  the kit's pads.

## Consequences

- Tests pin every sound's word, name, rows and what Claude is told
  (`tests/sounds.rs` and `sound.rs`'s own tests), and every scale's word
  and steps (`tests/key.rs`).
- A file from a build with a sound this one does not know does not open
  (`tests/sounds.rs`).
- Moving the pads to the General MIDI map would change what every saved
  drum track plays.
