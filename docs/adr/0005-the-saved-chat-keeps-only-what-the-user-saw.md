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
  file, and its bytes are pinned by `crates/saw-core/tests/fixtures/chat.json`.
- An accepted proposal's `undone` was added after the format's first
  version (dont-lose-work 07). A file without it reads as not undone, and
  an older SAW ignores it, so the version stayed 1.
- In a saved project the chat file is written only while the music matches
  the saved project file (dont-lose-work 06). While the music is unsaved
  the conversation waits in the page, and it is written once the music is
  saved again, by Save or by undo back to the saved state. So Don't Save
  leaves the conversation as it stood when the music was last saved, and a
  force quit or crash with unsaved music loses the conversation since then.
