# 82. Backups are the versions a Save replaces, kept in the song

## Context

Don't-lose-work ticket 13. The user chose, following Logic Pro and Ableton
Live, that each Save keeps the version it replaces, the newest 10, offered
under File ▸ Revert to. Ticket 12 (ADR 79) already brings a song back from a
file other than `project.json`, marked unsaved, with its conversation.

## Decision

- **A backup is a folder of copies.** `<song>.saw/Backups/<name>/` holds
  copies of `project.json` and `chat.json` as they were just before a Save
  replaced them, so each is read back by the existing readers with their
  limits and migrations. The copies go into `<name>.saving` first, which is
  renamed into place, so a crash never leaves half a backup under a real
  name.
- **Named by when the replaced version was saved.** `<name>` is the local
  date and time of the replaced `project.json`, `2026-12-17 14.03.22`, with
  ` 2`, ` 3` for more in the same second. Order is by the name; only names
  that read this way are listed or removed, so anything else put in
  `Backups/` is left alone. The menu says `Dec 17, 2026 at 2:03:22 PM`.
- **A Save that replaces nothing keeps nothing.** The first Save of a song,
  and a Save whose text is the same as what is saved, make no backup, so ⌘S
  pressed again does not push real versions out.
- **A backup that cannot be made does not stop the Save.** It is logged:
  losing a backup is not losing work, a refused Save could be.
- **Reverting is bringing back.** Revert to opens the backup the way ticket
  12 opens a safety copy: `Session::brought_back` (marked unsaved), the
  backup's conversation served to the page, the song still saved where it
  was. Nothing on disk changes until Save, which then keeps the version
  reverted from as a backup. With unsaved changes the page first asks Save /
  Don't Save / Cancel, as Open does (settling a take or a plugin first); then
  a native alert asks to revert.
- **A backup is finished only after the Save.** The copies are put aside
  before the new `project.json` is written, and named and pruned only once
  it is; a Save that fails gives the backup up, so it pushes no real backup
  out. The backup just made is never the one pruned.
- **Backups read the song's own audio.** A Save never deletes audio from the
  `.saw` folder, so a backup's clips are still there. Anything that ever
  cleans up unused audio must keep the audio any backup's `project.json`
  names.

## Consequences

- A backup's conversation is `chat.json` as it was on disk at the Save: the
  conversation as of the last moment the music was saved.
- Save As to another folder keeps the old song's backups with the old song.
- Within a daylight-saving fall-back hour two backups can sort the wrong way
  round.
- Choosing Save in the unsaved-changes question makes a backup too, so with
  ten kept, reverting to the oldest after Save finds it gone and says so.
