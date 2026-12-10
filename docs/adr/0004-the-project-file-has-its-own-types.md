# 4. The project file has its own types

## Context

A project is saved as a folder named `<name>.saw` holding `project.json`,
readable text that names its format and carries a format version. The
model (`Project`, `Track`, `Clip`, `Note`) changes as the app grows. If it
were serialized directly, renaming a field or reordering one in the model
would change the saved file by accident, and old files would stop opening.

## Decision

`crates/saw-core/src/storage.rs` describes the file field for field in
types of its own (`ProjectFile`, `TrackFile`, `ClipFile`, `NoteFile` and
the rest), kept apart from the model. Saving converts the model into them;
opening converts them back and checks every rule a project made in the app
keeps, because the file may have been edited or cut short. A field added
later has a serde default, so files from before it still open. Only the
project is saved: the undo history and an open proposal belong to the
session.

The file's records do not refuse fields they do not know, so a build
would drop a newer build's fields silently and lose them on resave. A
feature that adds fields therefore takes one new version up front, and its
fields come in as defaults within it: version 2 for clips, version 3 for
the General MIDI pads (ADR 14), version 4 for the mixer and recording,
version 5 for a track's plugin instrument and effects, version 6 for
automation curves (ADR 45). Each older version keeps a fixture that must
still open (`project-version-1.json` to `project-version-5.json`).

## Consequences

- The bytes of a saved file are pinned by golden fixtures
  (`crates/saw-core/tests/fixtures/project.json`), and a change to them is
  a change of format, with a new version if older apps could misread it.
- A new setting in the model needs a field in the file types, a default
  for older files, and a check when it is opened.
- A file from a newer version is refused after three checks: that it is
  not empty, that it is JSON, and that it names its format. The version is
  checked next, before the file's layout or any other field is read.
- A field added within a version is left out of the file while it holds
  its default, so each older version's fixture saves again changed only in
  its version line.
