# 68. Saved files are read and written through one disk adapter

## Context

`saw_core::storage` held the saved formats and also created folders, wrote and
flushed temporary files, renamed them, resolved audio paths and kept the
last-project marker. So the rules for what a saved project or chat holds could
only be checked by writing to a folder, and the desktop save went into the
format code to reach the disk (architecture review, 2026-12-07, finding 2).

## Decision

- **`storage` is data in, values out.** `project_text_to_save`,
  `project_from_saved_bytes`, `chat_text_to_save`, `chat_from_saved_bytes`,
  `taught_sounds_text_to_keep` and `taught_sounds_read_from_bytes` hold every
  rule: versions, migrations, validation, size limits, the chat-size rule and
  which kept proposals fit. A chat's file time comes in as a value. The
  module touches no file.
- **`disk` is the adapter, in its own crate.** `saw-disk` (`saw_disk`), which
  depends on `saw-core`, does every physical operation:
  bounded reads that refuse a file larger than its kind allows before reading
  it, containment in the project folder, writing beside the file then
  renaming it into place with both flushed, removing what a failed write left,
  finding and carrying audio files, and the last-project marker. The shell and
  the engine reach project, chat, audio and taught-sounds files only through
  it, and export's MIDI and stem files are written by `saw_disk::export`
  while `saw_core::export` keeps the names and the stem lists. Other files
  (the engine's taught-sound clips, preferences, recordings) are still written
  where they are made.
- **The adapter sees a file kind only as its name and largest size.**
  `storage::FileLimit` (`PROJECT_FILE_LIMIT`, `CHAT_FILE_LIMIT`,
  `TAUGHT_SOUNDS_FILE_LIMIT`) carries those and builds the "larger than SAW
  reads" words; the rest of a kind stays private to `storage`.
- **Errors and formats are unchanged.** One order changed: Save As now refuses
  a project too large to save before it copies any audio into the new folder,
  rather than after, with the same message.

## Consequences

Format tests run on text and bytes in `saw-core`; folder tests live in
`saw-disk` and exercise only the adapter. `saw-core` uses no `std::fs` outside
tests (architecture review ticket 05).
