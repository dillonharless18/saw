# 31. Only the tools that act at once are strict

## Context

Every tool Claude was offered was strict (`strict: true`), so its input
was guaranteed to match its schema. Anthropic compiles every strict
schema in a request into one grammar. Its structured-outputs page
(https://platform.claude.com/docs/en/build-with-claude/structured-outputs,
"Schema complexity limits", read 2026-12-01) publishes three limits
across all strict schemas (20 strict tools, 24 optional parameters, 16
parameters with union types) and says there are "additional internal
limits on the compiled grammar size", with no number. When the twelve
tools reached 64 fields the API refused every request: "The compiled
grammar is too large … reduce the number of strict tools" (bugs 49).
The page's first tip is to "mark only critical tools as strict … reserve
strict tool use for those where schema violations cause real problems".
It also says changing only a tool's name or description does not change
its grammar.

## Decision

- **A tool is strict when its call changes the project at once,** with no
  proposal for the user to hear and reject: `set_project`,
  `change_track`, `change_clip` and `mix_track` (which is not even an
  undo step). Each tool's `ToolSpec` says `strict`, and the provider
  sends it as it is, unless its profile sends no `strict` at all (ADR
  33), as a local model's would: the tool's own check still holds it.
- **The rest are not strict.** `write_notes`, `copy_bars` and
  `transform_notes` open a proposal the user accepts or rejects;
  `read_region`, `set_view`, `set_notes_behind`, `pick_variation` and
  `set_aside_proposals` change no music. Nor do `propose_lyrics` and
  `lyrics_list`, though `lyrics_list` can make an old lyrics version
  current: lyrics are kept with the chat (ADR 44), not in the music.
  Nor does `set_lens`: the project's lens is guidance for Claude, kept
  with the project outside undo, and its one field is a checked enum.
  Nor does `mark_word_stress` (ADR 83): a stress mark is kept with the
  project outside undo, and its fields are checked before anything is set. The three smallest of these
  (`read_region`, `pick_variation`, `set_aside_proposals`, about 490
  characters together) would fit the budget too, and are left out so
  that the room goes to the strict tools the clips work keeps growing.
- **Every tool still checks its own input** in a pure function
  (`ui/model/toolRequests.ts`) and refuses anything malformed in words
  the model can correct. A field left out counts as not in use, as its
  stated empty value does. So a tool that is not strict trades the
  guarantee for a refusal and a second try, never a wrong change.
- **Every field of every tool stays required,** with a stated empty
  value, strict or not.
- **The strict schemas have a budget of 3,000 characters,** counted as
  their JSON with every description removed, since descriptions are not
  part of the grammar. The user chose 3,000 on 2026-12-14, up from 2,500,
  when automation-editing ticket 08 brought the four strict tools to
  2,487; it is still under the 4,332 that compiled and the 4,467 that was
  refused. The test "within what Anthropic's API will
  compile" (`ui/chat/settings.test.tsx`) measures what the provider would
  send. The twelve strict tools measured 4,467 and were refused; the set
  before clips 26 measured 4,332 and compiled, as far as the user saw.
  The four strict tools measure 2,487 (2026-12-14).
- **Long lists are plain strings, not enums,** where the tool's own check
  refuses a wrong word with the list: `change_track`'s plugin id
  (plugins ticket 20), and `set_project`'s `key_scale` (plugins ticket
  21, when `add_effect` and `remove_effect` took `change_track` to 2,522).
  The scales are listed in `key_scale`'s description, as before the
  page knows them, and the core refuses any other scale by name.

## Consequences

- The tools that write notes, copy bars or transform them can be given
  more fields without nearing the grammar limit. A new tool, or a new
  field on a strict tool, is counted against the budget; one that would
  pass it is either made not strict, if it does not act at once, or the
  schemas are made smaller.
- The budget is a margin under an unpublished limit, not the limit. A
  test can only catch growth toward the size seen refused; a 400 from
  the API is still possible, and the chat shows it as before.
- No request retries without strict after this 400: a retry would hide
  the next breach instead of letting a test catch it.
