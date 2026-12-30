# 203. A kept version is a named copy of the song and its chat in the song's folder, never pruned

## Context

Song versions ticket 01. Before trying something big, the user keeps the
song as it is under a name ("before the new chorus"), to compare with it,
hear it or go back to it later (tickets 02 and 03). ADR 82 already keeps
the last ten saves as backups and brings one back with File ▸ Revert To;
those are named only by date and drop off.

## Decision

- **A kept version is a folder beside the backups.**
  `<song>.saw/Versions/<stamp>/` holds `project.json`, `chat.json` and
  `version.json`. The first two are read by the existing readers, with
  their limits and migrations, as a backup's are. `<stamp>` is the local
  date and time it was kept, written as a backup's name is, so the order
  and the date shown come from ADR 82's code.
- **The name lives in `version.json`, never in a file name.** So a name
  may hold any character (`/`, `:`, quotes, `..`), and renaming rewrites
  one small file by the whole-file write. A name is trimmed, one line, at
  most 80 characters, and no two kept versions share one, compared
  without regard to capitals. Logic Pro asks for "a unique name" for a
  new project alternative, and offers Rename and Remove for them (read
  through a search summary of Apple's page "Use project alternatives and
  backups in Logic Pro for Mac", not the page itself); unique names also
  let later tickets, and Claude one day, say a version by its name.
- **It is kept whole or not at all.** The files go into `<stamp>.saving`,
  each flushed, then the folder is renamed into place and flushed. Only
  names that read as a stamp are listed, so a crash leaves nothing in the
  list; what a crash left (`.saving`, or `.removing` from a delete) is
  cleared the next time a version is kept. A delete renames the folder to
  `.removing` before removing it, so a half-removed version is never
  listed either.
- **It is the song as it is now.** The project as the session holds it,
  unsaved changes included (plugin states settled first, as Save does),
  and the conversation as the page last sent it, with its set-aside
  proposals. Keeping one saves nothing and does not mark the song saved.
- **It is never pruned.** Backup pruning reads only `Backups/`.
- **A song never saved keeps none.** The page asks "Save the project
  first?" and goes on to the name after the save; the shell refuses one
  with no folder.
- **Opening one is reverting to it.** The same path as Revert To (ADR
  82): Save / Don't Save / Cancel if unsaved, then a native alert naming
  the version, then `Session::brought_back` with its conversation, marked
  unsaved, the song still saved where it was. Nothing on disk changes
  until Save, which keeps the version replaced as a backup.
- **Save As takes the kept versions along.** To another folder, Save As
  copies `Versions/` and every audio file a readable version names before
  writing `project.json`, sharing the audio already carried for the song
  itself; a version that cannot be copied refuses the Save As by its
  name, as audio that cannot be copied does. Without this the copy would
  lose them without a word. Backups stay with the old song (ADR 82).
- **The list says what it cannot read.** A version whose `version.json`
  is damaged is listed by its date as "Can't be read"; one written by a
  newer SAW (a newer `version.json`, or a song file version above this
  SAW's) as "Made by a newer SAW". Open and Rename are off for both;
  Delete stays. A damaged `project.json` is found when opened, and said.

## Consequences

- Audio is never copied when a version is kept: its clips stay in the
  song's folder, as a backup's do. ADR 82 already binds any future cleanup
  of unused audio to keep what a backup names; it must keep what any kept
  version names too.
- Save As cannot know the audio of a version it cannot read (one from a
  newer SAW); it copies that version's files and only the audio the
  readable ones name.
- Claude has no tool for kept versions: saving and opening songs are
  exempt from Claude's version (working agreement).
- Within a daylight-saving fall-back hour two versions can sort the wrong
  way round, as backups can.
