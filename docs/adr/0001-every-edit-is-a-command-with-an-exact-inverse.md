# 1. Every edit is a Command with an exact inverse

## Context

A project is changed by hand from the page and by the AI through its
tools. Both must be undoable as one shared history, a batch of edits must
apply all or nothing, and undo must give back the very notes, clips and
tracks that were there, under the same ids, so that references held by
the page, a selection or an open proposal still name them.

## Decision

Every edit to a project's music (its notes, clips, tracks, length, loop,
tempo and key) is a `Command`, applied by `Project::apply_invertibly` in
`crates/saw-core/src/commands.rs`. Applying one either fails and leaves
the project as it was, checking everything before it writes anything, or
succeeds and returns the notes it touched with the command that undoes it
exactly. Some commands exist only to be such an inverse: `RestoreNotes`,
`RestoreStarts`, `RestoreTrack`, `RestoreClips` and `RestoreExtent` put
back what was taken, ids included.

`History` stores a step as the inverses of its commands. When a command in
a batch fails, it applies the inverses of those before it, so the batch
changes nothing. A hand edit and an accepted AI proposal both go through
`History::apply`.

A track's mix and display settings (mute, solo, volume, whether notes are
drawn behind other tracks) are not commands. They are set directly, round
the history, so that undo never silently unmutes a track.

## Consequences

- A new kind of edit needs a `Command` variant and an inverse that puts
  the project back byte for byte, with a test that undoes it and compares.
- An inverse is a public command like any other, so anything that can
  send a command can send it, not only the history.
- `Project::changes_nothing` lets the history skip a step that would do
  nothing, so each command that can be a no-op needs a rule there.
- Opening a project or building the demo constructs a project directly;
  that is not an edit and is not undone.
- `Project`'s builder setters (`set_loop`, `add_track`,
  `add_track_playing`, `add_clip` and `place_clip`) change a project
  directly, without history. They are not edits and are not undone.
