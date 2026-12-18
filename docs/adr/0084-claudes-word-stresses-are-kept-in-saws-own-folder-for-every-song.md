# 84. Claude's word stresses are kept in SAW's own folder, for every song

## Context

Musician systems ticket 20. ADR 81 kept Claude's answers for words no
dictionary knows inside the song's file. So a lyric check marked the song
unsaved though nothing in it changed, and each song asked Claude about the same
word again. The user chose one list in SAW's own folder, shared by every song
("it makes more sense for saw to build that list out over time").

## Decision

This amends ADR 81's "kept in the project file".

- **One list in SAW's config folder.** `word-stresses.json`, beside
  `preferences.json`, holds `{"format": "saw-word-stresses", "version": 1,
  "learned": {language: {word: digits}}}`. It is read entry by entry with
  saw-core's rules (`WordStresses`): an unreadable entry is dropped, the rest
  read. A file that isn't SAW's, is too large, or was written by a newer SAW is
  refused in words and left as it is. The 5,000-word cap applies to the list.
- **A check changes nothing in the song.** Keeping answers touches only the
  list, so the song stays saved and nothing is added to undo.
- **Songs from ticket 10 move their answers on open.** The project file's
  `word_stresses` is still read, as answers to move. Every open (and revert and
  new) joins them into the list, the list's own answer for a word staying, and
  only once that is written and holds every one of them empties them from the
  song without counting a change. So the song opens saved, and its next save
  leaves them out. If the list can't be written, or is too full to take them
  all, they stay in the song and are saved with it, so nothing is lost. The
  move runs before the open takes any of the app's locks, so a slow disk holds
  up only the open itself.
- **One safe way to keep a file in SAW's folder.** The list and the
  preferences share `kept_file`: a size cap on reading, and writing beside,
  reading back and renaming.
- **Order of trust is unchanged (ADR 83).** The user's marks in the song come
  first, then the dictionaries, then the list.
- **Room for a shipped list beneath.** The user's answers sit under `learned`.
  A list shipped with SAW would be a separate, read-only file read beneath it,
  with `learned` winning; the format's version would not need to change.
  Nothing of that is built.
- **The folder is set once, at start.** `AppState` holds the list's path, set
  in setup from the config folder. Tests set a scratch path; with none set,
  every read and keep says SAW can't find its folder, so no test can reach the
  user's own folder.

## Consequences

- A word Claude answered for one song is known in every song, and after SAW
  starts again.
- The answers are not in a song's folder any more, so a song copied to another
  Mac asks Claude again there.
- A wrong answer from Claude applies to every song until the user marks the word
  in that song (ticket 11) or the list is cleared by hand.
