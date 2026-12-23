# 99. The word-stress list tells its failures apart, and only a damaged one is set aside

## Context

Musician systems ticket 41. ADR 84 keeps Claude's answers for words no
dictionary knows in one list, `word-stresses.json` in SAW's own folder,
and refuses a file it can't use "in words". The lyric check swallowed
those words, so a list that could not be read or written made every check
ask Claude again and told the user nothing. The user asked to be told
once, and after a few failures in a row to be given a way back that fits
what is wrong.

## Decision

This amends ADR 84's "refused in words and left as it is".

- **A failure has a cause.** Reading and keeping answer with
  `{cause, why, file, inFinder}`. The causes are `damaged` (not JSON, not
  SAW's format, too large, or a file SAW may not open), `newer` (a later
  format version), `unwritable` (the write failed) and `no_folder`. `why`
  is a few plain words made where the I/O error is known. The commands
  reject with this object, as `bring_back` does with its refusal; a
  refusal that is not the list's own (a bad language code) stays a string.
- **The UI counts lyric checks; Rust does not.** One check is one read and
  perhaps one keep, and only the UI knows where a check ends.
  `claudeStresses` reports each check as healthy or as the first trouble
  it met. A check that never reaches the list reports nothing.
- **One pure function words the notice.** `listNotice(trouble, inARow)`
  in `ui/model/wordStress/listHealth.ts` gives the notice line's words and
  the one action offered. A cause is said the first time it is met in a
  session. From the third failing check in a row with the same cause, each
  failing check brings the notice back with its action: "Start a new
  list" for `damaged`, "Show in Finder" for `unwritable`, none for `newer`
  and `no_folder`. A healthy check resets the count.
- **The repair reads again before it renames.**
  `start_new_word_stress_list` takes the list's lock, reads the file, and
  only if it is damaged at that moment renames it beside itself as
  `word-stresses.damaged-<YYYY-MM-DD>.json` (local date; `-2`, `-3` … when
  that name is taken, so nothing is written over). A list that reads and
  a newer SAW's list are left as they are, and the answer says so. No
  empty file is written: a missing list already reads as empty.
- **Nothing is deleted and nothing happens unasked.** The rename is the
  only change, and only the button starts it.
- **Claude has no version of the button**, as the ticket says: the list
  is SAW's, and no tool or prompt text changes.

## Consequences

- Each damaged file set aside stays in SAW's folder until the user
  removes it.
- Two SAWs pressing the button in the same instant could pick the same
  free name; the second rename would then replace the first's file. Not
  guarded.
- The count is kept in memory in the page, so it starts again when SAW
  does.
- Answers moved out of an old song at open (ADR 84) still fail silently
  into the log when the list is in trouble; the song keeps them.
