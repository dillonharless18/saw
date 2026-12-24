# 120. A colour theme Claude makes is kept as its line until the user names it

## Context

ui-ux 53, on ADR 102's engine, ADR 107's gallery and ADR 116's themes of
your own. Claude picks a colour theme by name or makes one from the
user's words ("make it look like a sunset"), through one new field on
`set_view`, `colours`. A card under its answer offers Keep, Put the old
one back and, for a theme Claude made, Save as…. The kept colour theme
is a name (ADR 107), kept for SAW as a whole and not with the project.

A theme Claude made has no name the user chose. Saving each one as one
of yours at once would fill the gallery with every attempt ("warmer",
"a bit darker"); trying it on without keeping it would lose it at the
next launch, though the card says it is kept.

The fixed text sent with every request is at its budget
(`fixedTextBudget.test.tsx`), and the list of theme names and how to
write a line are needed only when a theme is asked for.

## Decision

- **A made theme is kept as its line**, through the same command a name
  is kept with, `set_colour_theme` (the shell already takes any one line
  of up to 80 characters; a line is at most 64). The page reads a kept
  value as a name first, then as a line (`coloursNamed`), then falls
  back to SAW's own. Settings shows it as "Made by Claude", not saved,
  with no tile marked. Save as… on the card saves it as one of yours
  with ADR 116's `keep_your_colour_themes`, and it is then kept by name.
  No new command and no second way to keep or show a theme.
- **`colours` is plain text**: a name of SAW's sixteen or yours (case
  ignored), or a line followed by a short name Claude gives it. The Rust
  core passes it on trimmed, as it does `layout`; the page reads it
  before anything in the call changes (`viewToPlan`), so a refusal
  changes nothing.
- **What Claude needs to write a line comes back in the refusal**: an
  unknown name is refused with every name there is and how to write a
  line; a line that does not read, with the line's own fault and the
  same how-to. A line that reads is held to the checks every strip
  position is held to (`failing` and `contrastFailures`, both sides),
  and refused, naming the side and the check, if it fails one.
- **Undo is the card's Put the old one back**, which keeps the value
  kept before (Claude is told it too, so it can put it back itself).
  ⌘Z does not reach colours, as it does not reach the brightness, the
  click or Write and Mix: the project's Undo list holds only the
  project.
- **The card offers its buttons only while the kept colour theme is the
  one it set**; once Claude or the user changes the colours again it
  says so and offers nothing.

## Consequences

- The fixed text fell by 140 characters: the system prompt's sentence
  repeating `set_view theme` (328) went, the `colours` field came in.
  set_view's own cap rose from 15,500 to 15,600; the total budget fell.
- A made theme kept as a line is not in the gallery; if the user never
  saves it and keeps another, it is gone, as an unsaved Make your own
  theme is.
- Outside AI apps (saw-mcp) still see set_view's `theme` only; adding
  `colours` there is a follow-up.
