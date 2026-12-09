# 36. A clip's kind is a field that defaults to MIDI

## Context

Audio clips (ticket 48) are saved in the same `clips` list as clips of
notes. Every file saved until now has no kind on its clips, and must
still open as clips of notes. serde's internally tagged enums
(`#[serde(tag = "kind")]`) have no default variant, so a record with no
`kind` would be refused. A build that predates audio clips ignores
fields it does not know (no struct denies unknown fields), so it would
read an audio clip as an empty clip of notes and lose its audio on the
next save.

## Decision

- **`kind` is a plain field, `"midi"` by default**, written only for
  audio. The audio fields sit beside it, flat: `file`, `start_frame`,
  `frames`, `rate`.
- **`notes` and `next_note_id` are written only for a clip of notes.**
  An older build needs them, so it refuses an audio clip as laid out
  wrongly rather than opening it as an empty clip of notes. The file
  stays version 2.
- **Each kind checks its own fields on open.** A clip of notes with any
  audio field, or an audio clip with notes or a note counter, or
  missing any audio field, is damaged.
- **`file` is a path inside the project folder:** `/`-separated plain
  parts, never empty, `.`, `..`, a root or a drive, so the file reads
  the same on every system and cannot point outside the project.
- **An audio clip only ever sits on an audio track,** and a clip of
  notes only on an instrument track: open refuses either the other way
  round, and moving or copying a clip to another track refuses either
  onto a track of the other kind, so a project that opened always saves.

## Consequences

- A new kind of clip is a new `ClipContent` case and a new
  `ClipKindFile` word; the compiler asks each match for it.
- Code that changes notes does nothing to an audio clip:
  `Clip::notes()` is empty for it.
