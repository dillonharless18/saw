# 5. The saved chat keeps only what the user saw

## Context

The conversation with Claude is saved beside the project, as `chat.json`
in the project folder, so that reopening a project shows what was said.
What the model saw is far more: the tool calls, their answers and the
context the app sent. Saving it would make the file large and tie it to
the shape of the model's API.

## Decision

A `ChatEntry` in `crates/saw-core/src/storage.rs` keeps who it is from (the
user, Claude, or a notice, which is the app's own voice), its text, and
the cards it carried as they stood when the chat was saved: how a proposal
ended, with whether an accepted one was undone, and the settings changes
with whether each was undone. The model's
tool calls and context are not kept. A proposal still open when the chat
is saved is saved as discarded, since an open proposal is not saved with
the project.

## Consequences

- A reopened conversation is shown as the user saw it, but nothing in the
  file can give the model back its earlier tool calls or context.
- The chat file has its own format and version, apart from the project
  file. The bytes a save writes are pinned by
  `crates/saw-core/tests/fixtures/chat-v2.json`, and
  `crates/saw-core/tests/fixtures/chat.json` is a version-1 file that must
  still open to the same entries.
- An accepted proposal's `undone` was added after the format's first
  version (dont-lose-work 07). A file without it reads as not undone, and
  an older SAW ignores it, so the version stayed 1 then.
- The version is now 2 (proposal-safety 09). Proposals that are set aside
  are to be saved as a new outcome (proposal-safety 13), and an older SAW
  would read an outcome it does not know as damage. A SAW from before the
  bump says instead that the file was made by a newer version of SAW. The
  bump comes first and on its own, so the layout changes in one version.
  A SAW built between the bump and proposal-safety 13 reads version 2 too,
  so it would read 13's outcome as damage. Version 2
  also gives an accepted card its rows, one per track: the track's name
  when it was proposed, how many notes changed on it, and how many changed
  in each kind. A version-1 file reads with no rows, and its cards show
  their totals only. Each row and each kind counts toward the items SAW
  shows.
- In a saved project the chat file is written only while the music matches
  the saved project file (dont-lose-work 06). While the music is unsaved
  the conversation waits in the page, and it is written once the music is
  saved again, by Save or by undo back to the saved state. So Don't Save
  leaves the conversation as it stood when the music was last saved, and a
  force quit or crash with unsaved music loses the conversation since then.
