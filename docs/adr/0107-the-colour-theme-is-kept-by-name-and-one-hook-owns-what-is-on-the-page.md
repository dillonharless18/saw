# 107. The colour theme is kept by name, and one hook owns what is on the page

## Context

ui-ux 51, on ADR 102's engine. Settings ▸ Appearance gains a gallery of
the sixteen colour themes. Pointing at one tries it on the real window,
moving away puts the kept one back, and clicking keeps it, for SAW as a
whole and across restarts. The engine takes 11 to 55 ms for one side of
a gallery theme on the machine this was built on, about half a second
for all thirty, so it cannot run on every pointer move or all at once
when the pane opens.

## Decision

- **What is kept is a name**, `colourTheme` in `settings.json`, beside
  `theme` (`src-tauri/src/theme.rs`). Not the seven numbers: a gallery
  theme's numbers may be tuned later, and a kept name follows the tuning
  and keeps its tile marked. The shell has no gallery, so it keeps one
  line of text (1 to 80 characters) and knows only the name a new
  install starts on, "SAW". A saved theme's name or a `saw-theme:` line
  (ui-ux 52 and 53) fits the same setting.
- **The page decides what a name means** (`coloursNamed`,
  `ui/themes/gallery.ts`). A name this SAW does not know shows SAW's own
  colours and is left as kept, so opening an older SAW once does not
  wipe a newer one's pick.
- **SAW's own colours are nothing on the page**: no stylesheet element
  and no attribute. "SAW" is the stylesheet as built.
- **One hook owns the page's colours** (`useColourTheme`, called in
  `App`): what shows is the theme tried on, else the kept one. The
  gallery only reports what it is trying on, through the function the
  hook hands back (`onTryColoursOn`, passed down to the pane), and
  reports nothing when it goes. Two writers of one stylesheet element
  would leave the page out of step when the kept theme changes from
  elsewhere while the pointer rests on a tile.
- **What is tried on is whichever tile the pointer or the keyboard
  reached last**, and the other one's tile once that one has left
  (`ui/themes/tryingOn.ts`). A pointer left resting on the tile just
  clicked does not hold the arrows back, and Return keeps the theme the
  page shows. A keep the shell refuses stops trying that tile on for
  the keyboard, so the kept theme is back once the pointer leaves. The
  gallery is a list box whose selection does not follow focus: the
  arrows try on, Return or Space keeps. In a radio group the arrows
  would keep as they move.
- **A theme's colours are worked out once for each side and kept in
  memory** (`workedOutOnce`, `ui/themes/workedOut.ts`). The gallery works
  them out a tile at a time, each in its own turn of the page's timer
  so the pane can paint in between, the side showing first, then the
  other side so a later try-on has nothing left to work out. The memo
  is never emptied: it holds thirty entries for the gallery. ui-ux 52's
  sliders must not feed it a theme for every position.
- **Each tile carries its own theme's tokens**, so the pictures do not
  change while another theme is tried on. The "SAW" tile gets SAW's own
  from the stylesheet: its two token blocks also apply to
  `.saws-own-colours`. No colour is written in.
- **`data-colour-theme` on `<html>`** names the colour theme on the
  page (absent for SAW's own). The piano roll and ruler, which read the
  tokens once per paint, watch it beside `data-theme` (ADR 55).
- **Brightness is the Theme under another label.** The pane calls the
  Theme "Brightness" and System "Follow My Mac". The code, the settings
  file and Claude's tool keep `theme` and `system`.

## Consequences

- At launch the page shows SAW's own colours until the kept name is
  read, as it shows Dark until the Theme is read.
- A change of colour theme repaints every canvas, as a change of Theme
  does. Nothing else needs to know: every other colour is a token.
- Claude cannot pick a colour theme yet. ui-ux 53 adds the field to
  `set_view`; it only has to call `setColourTheme`.
- Settings no longer dims the window behind it (ui-ux 60, 2026-12-24),
  so a theme tried on shows true outside the box too.
- A tile whose colours are not worked out yet shows an empty frame for
  a moment the first time the pane opens.
