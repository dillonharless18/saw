# 116. Your colour themes are kept as a name and a line, and change with the kept name

## Context

ui-ux 52, on ADR 102's engine and ADR 107's gallery. "Make your own…"
in Settings ▸ Appearance makes a colour theme from strips; Save as…
keeps it under a name, it joins the gallery after SAW's sixteen, and it
can be renamed and deleted. The kept colour theme is a name (ADR 107).
Renaming or deleting the kept one must not leave that name pointing at
nothing, not even for a moment: the page would flash SAW's own colours.

The engine takes about 8 ms a side as a rule (24 ms on a loaded Mac in
tests) and up to half a second for a few hard themes, so a strip cannot
work a theme out on every pointer move.

## Decision

- **Your colour themes are a list of a name and a theme's line**,
  `yourColourThemes` in `settings.json` (`src-tauri/src/theme.rs`). The
  shell checks each name as ADR 107 does, that a line starts
  `saw-theme:` and is at most 64 plain characters, and that no two
  names are the same whatever their case. It does not read the numbers:
  the page does, and leaves out one it cannot read. An entry the shell
  cannot read is passed over and the rest are kept.
- **The list and the kept name change in one command**,
  `keep_your_colour_themes(themes, colourTheme)`, one write of
  `settings.json`, then both events. Save as keeps the new theme; a
  rename of the kept one keeps the new name; deleting the kept one keeps
  "SAW".
- **The page works out every change as a value first**
  (`ui/themes/yours.ts`: `savedAs`, `renamed`, `deleted`, `nameProblem`)
  and sends the result; a name refused is said in words before the shell
  is asked. A name may not be one of SAW's sixteen or another of yours,
  whatever its case.
- **Trying on while making is held to one work-out every 120 ms**, the
  last position always shown (`useTriedOnWhileMaking`,
  `ui/settings/MakeYourOwn.tsx`), and the engine's cache
  (`workedOutOnce`) means a position passed again costs nothing.
- **What "Make your own…" starts from** is the kept theme's numbers, or
  Graphite's when SAW's own colours are kept, which have none.

## Consequences

- A theme made here passes ADR 102's checks wherever its strips are:
  `ui/themes/everyStripPosition.test.ts` sweeps every strip end to end
  at a fixed stride from five gallery themes, all five together at 120
  fixed points of a Halton sequence in both contrasts, and forty presses
  of Surprise me from one seed.
- The strips' colours are a guide, not the theme: the background's hue
  and amount are drawn plainly at a mid tone, since a near-grey dark
  background would show no hue; depth, accent and notes show the colour
  as picked, before SAW turns anything.
- Ticket 53 (Claude makes a theme) can keep one through the same
  command.
