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
with whether each was undone, and the step list under a reply: each tool
call in the words the user saw ("Wrote Drums, bars 1 to 16"). The model's
tool calls themselves and its context are not kept.

The chat file also keeps the proposals set aside (proposal-safety 13), so
they can be brought back after the project is reopened. A card for a
proposal not accepted saves as set aside, by its number. A proposal still
open when the chat is saved is saved as set aside, with the why "Set aside
when the project was closed", and stays open in the session. The file
keeps at most the 10 newest and 20,000 notes among them, the same caps as
in the session, and a proposal too big for that is not saved, so its card
reads "Discarded" after a reopen, as does any card whose proposal the file
no longer keeps. Each kept proposal carries its variations, what was
picked, each part's notes and how it takes them, and the row its card
shows per track (name, count and kinds). The page still sends the
entries; the shell adds the kept proposals under the session lock and
writes one file. Opening a project from its folder hands them to the new
session, which numbers new proposals after every number the file names.

## Consequences

- A reopened conversation is shown as the user saw it, but nothing in the
  file can give the model back its earlier tool calls or context. Claude
  gets the conversation back in those words instead (ADR 72).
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
- Version 2 is also where proposal-safety 13 adds the `setaside` outcome
  and the top-level `set_aside` list, so no second bump was needed. A
  version-1 file opens with nothing kept.
- Each kept note (an added note, a removed note, or a pair a transform
  made) counts as one item toward the 50,000 SAW shows, so the cap still
  says what the whole file holds and a file over it is refused on open.
  Kept proposals fill only what the conversation leaves: before writing,
  the oldest are left out until the file fits, and the conversation is
  never refused for their sake.
- The page writes the chat again when what is kept changes (which
  proposals, why, what is picked), not only when the conversation does, so
  a card rejected after it was first saved keeps "Rejected" across a
  reopen. Whether a kept proposal can come back is worked out afresh, so
  it is not saved.
- In a saved project the chat file is written only while the music matches
  the saved project file (dont-lose-work 06). While the music is unsaved
  the conversation waits in the page, and it is written once the music is
  saved again, by Save or by undo back to the saved state. So Don't Save
  leaves the conversation as it stood when the music was last saved. A
  force quit or crash with unsaved music no longer loses the conversation
  since then: the safety copy (ADR 79) keeps it with the music, and it is
  offered back on the next open. The set-aside proposals are in the same
  file, so they roll back with Don't Save and come back with the copy.
- The step list (claude-long-requests 04) is an optional `steps` field on
  a `ChatEntry`, added with no version bump: a file without it reads as no
  steps, and an entry without steps saves byte for byte as before. Each
  step counts as one item toward the 50,000 SAW shows, so a conversation
  with many steps reaches the cap sooner.
- An outside app's work (mcp-native 10) shows in the chat as an entry
  from a notice, reading "From Cursor", with its cards, and the entry
  keeps the app's name in an optional `app` field (mcp-native plan C4),
  with no version bump: a file without it reads as no app, and an entry
  without an app saves byte for byte as before. An older SAW ignores the
  field and shows the entry as the notice "From Cursor" with its cards,
  which is what the user saw. A new speaker was not added for the apps,
  because an older SAW would read a speaker it does not know as damage.
- Pictures sent in the chat (assistant-parity 03) are kept inside the
  chat file, in an optional `pictures` field on a `ChatEntry`, each a
  `mediaType` and its base64 `data`, with no version bump: a file without
  it reads as no pictures, and an entry without pictures saves byte for
  byte as before. Keeping them in the file, not as files of their own,
  needs no new paths and leaves nothing to clean up; the cost is size. So
  the chat file's cap rises from 16 to 64 MiB, and the pictures kept are
  the newest that fit in 40 MiB of base64: older ones are left out of the
  file, while their messages' words stay. An older SAW ignores the field,
  but refuses a chat file over 16 MiB as too large.
