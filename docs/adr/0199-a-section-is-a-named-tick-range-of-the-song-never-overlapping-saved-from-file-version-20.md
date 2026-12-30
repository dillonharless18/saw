# 199. A section is a named range of ticks of the song, never overlapping, saved from file version 20

## Context

song-sections ticket 02: the song holds named sections (Intro, Verse 1, Chorus) for the user and Claude to see, loop, move and name. The look is settled (song-sections 01, option A: a lane of named blocks, one colour per kind, a new song's lane empty). This ticket builds the model, its commands and the file; nothing is drawn. The coordinator settled that sections never overlap, gaps are allowed, they belong to the song, and each change is one Undo.

Logic's arrangement markers are the model to compare with. Apple's pages were read through search summaries, not opened whole: [overview](https://support.apple.com/guide/logicpro/arrangement-markers-overview-lgcpf7c0c09c/mac), [add](https://support.apple.com/guide/logicpro/add-arrangement-markers-lgcpb9f20ee5/mac), [edit](https://support.apple.com/guide/logicpro/edit-arrangement-markers-lgcpf7c0a3d7/mac), and GarageBand's [add](https://support.apple.com/guide/garageband/add-arrangement-markers-gbnd8431c634/mac) and [edit](https://support.apple.com/guide/garageband/edit-arrangement-markers-gbnd704aca5e/mac). They say: markers sit back to back with no gaps; the + makes an 8-bar marker after the last one; dragging the junction where two markers meet resizes both at once, and the outer edges trim; moving or copying a marker carries its regions unless the content connection is suspended. Nothing found says what an older Logic does with a project that has markers.

## Decision

- **Held in ticks**: `Section { id, name, start_tick, end_tick }`, like notes, clips and the cycle. A time-signature change moves no section (ADR 193); an edge may then sit inside a bar, as a cycle's may. A shorter song keeps its sections where they were, the part past the end hidden as notes past the end are; lengthening shows them again. A section is bounded by SAW's tick limit, not by the song's end, so Undo can always put back a range, even one past an end that has since moved.
- **`Sections`** keeps them in song order with none overlapping (half-open ranges, so two may touch). Its pure functions return a new list or a `SectionRefusal`: `placed`, `without`, `renamed`, `with_range`, and `read` for the file. A range change is `without` then `placed`, so every edit goes through one check.
- **Gaps are allowed**, unlike Logic and GarageBand: SAW's plan wants them (a break with no name, a song still being written).
- **Two sections may share a name**: a song has several choruses. They are told apart by their id here and by their bars for Claude (ticket 05).
- **Adding over a section is refused**, naming the section in the way and its bars; nothing changes. Logic's + never overlaps because it adds after the last marker; SAW's lane (ticket 03) offers the gap the user points at, or the end.
- **A range change stops at its neighbour**: the core refuses an overlap, and the lane clamps the drag, as the drawings the user chose say ("it stops where the next section starts"). Logic's junction drag, both edges at once, would be a later command of its own; pushing the neighbour along would move a section the user did not touch.
- **Commands**: `AddSection`, `RenameSection`, `SetSectionRange`, `RemoveSection`, and `RestoreSection` as the inverse of a removal. Each is one Undo step and leaves the notes alone, so an open proposal stays open. A section's id comes from the project's shared counter, so a section removed and put back keeps its id; renaming to the same name or setting the same range makes no step.
- **A name** is trimmed and must be 1 to 64 characters on one line. At most 999 sections, one a bar at SAW's longest song.
- **The kind comes from the name**: lower-cased, a trailing number and spaces dropped, spaces and hyphens inside ignored, then matched whole to intro, verse, prechorus, chorus, bridge, break, tag or outro; anything else is other ("Big chorus", "Chorus A", "Solo"). The core works it out and the page is sent it with each section, so the lane, Claude and the MIDI export can all use one rule.
- **The song file**: version 20 adds `sections`, listed in song order and left out while empty. Opening refuses as damaged a list that overlaps, is out of order, has an empty or untrimmed name, a section with no length, or an id another thing has or the counter has not given out. A version 19 file opens with none and saves again changed only in its version line (fixture `project-version-19.json`).
- **An older SAW** refuses a version 20 file with its "made by a newer version of SAW" message (ADR 4). Taking the sections in quietly under version 19 would let an older SAW open the song and drop them on its next save.
- **The page** is sent `sections: [{ id, name, kind, startTick, endTick }]` and can call `addSection`, `renameSection`, `setSectionRange` and `removeSection`.

Considered and not taken:
- **Bars instead of ticks.** Every meter change would have to say what each edge does; ticks need nothing (ADR 193).
- **Trimming a new section to fit the gap, or replacing the one under it.** Either changes something the user did not ask for.
- **Each section's own colour.** The user chose one colour per kind (01, question 3).
- **Logic's no-gaps rule.** SAW's plan allows gaps.

## Consequences

- Claude is not told of sections yet (ticket 05), and the lane is not drawn (ticket 03); until then only the page's commands and the file hold them.
- Moving, copying and deleting a section with its music (ticket 04) build on `SetSectionRange` and the list's order.
- A song saved by this SAW opens in an older one only after the user updates SAW, even if it has no sections.
- The property test `sections::no_run_of_edits_undos_and_redos_leaves_two_sections_overlapping_or_out_of_order` holds the rules over random runs of edits, undos and redos, saving and reopening after each.
