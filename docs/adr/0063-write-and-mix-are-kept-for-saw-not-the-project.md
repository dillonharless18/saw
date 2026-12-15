# 63. Write and Mix are kept for SAW, not with the project

## Context

ui-ux 22 gives the window two arrangements of the same parts: **Write** (the
track list and the piano roll) and **Mix** (the song map above the tracks as
side-by-side channel strips, Reverb and Master at the right end), on ⌘1 and
⌘2. The user decided (2026-12-15) that the choice is kept for SAW as a whole,
not per project, and that Write and Mix are two ready-made entries in settings
05's layouts. ADR 59 keeps a layout with the project.

## Decision

- Which of the two the window shows is a core value, `Arrangement`, held by
  the `Session` beside the other app switch it carries (Undo Claude's Mix
  Changes), not by the `Project` or its file. Switching marks nothing Edited
  and is no undo step. An opened or new project takes the window's; the launch
  takes the one `settings.json` keeps as `arrangement`.
- `Layout` stays the project's own parts. A **saved layout** records the
  arrangement it was saved in, beside its layout, and applying it sets both;
  an entry saved before reads as Write.
- Write and Mix are applied by name before the saved layouts (set_view's
  `layout`, View ▸ Layouts' first two items) and change only the arrangement,
  so flipping between them loses no other view choice. A layout cannot be
  saved under either name; a refusal of an unknown name lists them first.

## Consequences

- One set_view field serves both the ready-made and the saved layouts, so
  Claude needs no new field.
- A layout saved under "Write" or "Mix" before this is read back as
  "Write (saved)" or "Mix (saved)", so the user and Claude can still apply it
  and the menu never shows two items of one name.
