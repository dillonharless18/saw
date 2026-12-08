# 3. Tool errors are worded for the model

## Context

The AI acts on the project through tools: writing notes, copying bars,
transforming notes, setting the project, mixing and changing tracks. When
a call cannot be made, the model is the one that has to fix it, and it
sees only the text it gets back. A terse code or a reason meant for a
programmer leaves it guessing, retrying the same call or giving up.

## Decision

Each tool's refusal is an error type of its own in
`crates/saw-core/src/session.rs` (`WriteError`, `CopyError`,
`SettingsError`, `MixError`, `TrackChangeError`, `ClipChangeError`), and the shell hands its
`Display` text to the model as the tool's answer. The text is written for
the model to act on. It says that nothing was changed ("nothing was
written:", "nothing was copied:", "nothing was changed:"), says why in the
model's own terms (track names, bars, positions, sound words, the labels
of the open variations), lists what there is to choose from when a name
or word is unknown, and says what to do instead. A refusal from the
project itself (`CommandError`) is carried inside and said in its words.

Every refusal is checked before anything changes, so its words are true:
a failed call leaves the project, the undo history and any open proposal
as they were.

## Consequences

- The wording is part of the tool's behaviour. Tests pin each message
  exactly (`tests/all/refusals.rs`, and the tests of each tool), and a change
  to the words is a change of behaviour.
- When several things are wrong, the order in which they are checked is
  the order the model hears about them, and is pinned too.
- A new way for a tool call to fail needs a variant with words that tell
  the model what to do.
