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
- **The kit's pads are on their General MIDI notes** (changed
  2026-12-02, export 04, when there were eight): kick 36, snare 38, clap 39, low tom 45, mid
  tom 47, high tom 50, closed hat 42, open hat 46, so a drum track means
  the same in Logic or on a keyboard's drum pads. The pads' list keeps
  its order, kick first and open hat last: the step grid's rows, Up and
  Down and shift_pad go by the list, not by the note. A hit's length
  changes nothing. (Changed 2026-12-23, musician-systems 55: thirteen
  pads, with rim 37, crash 49, ride 51, china 52 and splash 55. The
  list is the drums, then the cymbals, each in note order: kick, rim,
  snare, clap, the three toms, closed hat, open hat, crash, ride, china,
  splash. Today's rows keep their order, so the rim is one pad up from
  the kick. A version 1 or 2 file still reads its hits through the eight
  pads as they were. Changed again 2026-12-23, musician-systems 56:
  twenty-three pads, with tambourine 54, cowbell 56, high and low bongo
  60 and 61, high and low conga 63 and 64, high and low timbale 65 and
  66, shaker 70 (General MIDI's maracas) and clave 75. They follow the
  cymbals in the list, in note order, so the rows above stay as they
  were and a project that strikes none of them plays to the very bit as
  before.)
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
  (`tests/all/sounds.rs` and `sound.rs`'s own tests), and every scale's word
  and steps (`tests/all/key.rs`).
- A file from a build with a sound this one does not know does not open
  (`tests/all/sounds.rs`).
- Moving the pads changed what a saved drum track's notes mean, so it
  came with a new file version: the project file and the chat file went
  to version 3, and a version 1 or 2 file's drum hits, set-aside ones
  included, are read through the pads as they were (eight neighbouring
  notes from 36 up). A build from before refuses a version 3 file as
  newer. A set-aside hit is converted when its track in the opened
  project is a kit track, so opening the chat is given the project's
  kit tracks.
