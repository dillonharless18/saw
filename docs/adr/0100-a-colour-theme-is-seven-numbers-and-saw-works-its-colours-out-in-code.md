# 100. A colour theme is seven numbers, and SAW works its colours out in code

## Context

ui-ux 50, from spike 49. The user wants many looks to pick from, a way to
make their own, and Claude able to make one from words, without anyone
being able to make SAW unreadable. `ui/theme.css` has 66 colour tokens. A
panel that sets each of them can only warn after something is broken.

## Decision

- **A colour theme is seven whole numbers** (`ColourTheme`,
  `ui/themes/colourTheme.ts`): background hue, amount of colour, depth,
  accent hue, accent strength, note hue, and normal or bolder contrast.
  It travels as one line, `saw-theme:1:…`. Whole numbers make the line
  and the theme the same thing, so reading and writing lose nothing.
- **`coloursOf(theme, side)` is a pure function** from those numbers to
  the tokens, in OKLCH, for a dark side and a light side. Each colour
  starts from the lightness SAW's own look uses and moves in lightness,
  never hue, until it holds its rule against every ground it is drawn on.
  The accent and the note colour are searched for: the nearest hue to the
  one asked for that holds every rule, and the answer says how far it was
  turned and from what.
- **Not in the stylesheet.** Relative colours and `contrast-color()` are
  missing from the web view on older Macs (spike 49, Appendix A).
- **"SAW" is not a colour theme.** The first gallery entry has no
  numbers and sets no token; the page is `ui/theme.css` as written.
- **The colours reach a page as stylesheet text** (`coloursStylesheet`):
  a `:root` block and a `:root[data-theme="light"]` block after
  `theme.css`. The **Theme** (ADR 55) goes on choosing the side through
  `data-theme`, and nothing has to watch for the side changing.
- **Tokens left alone.** The three the stylesheet derives with `var()`
  follow the accent and the bus colour on the page. Eight suit any
  theme: the drum kit's brass and ink, and the three dimmings. A test
  reads the stylesheet, so a new token must be put on one list or the
  other.
- **The rules are data** (`ui/themes/checks.ts`), 132 of them, run in the
  tests on every gallery theme and on 300 random themes from one seed:
  words at 4.5 to 1, also words written in a colour that carries a
  meaning; edges and everything drawn at 3 to 1, a note measured as the
  piano roll draws one at a new note's velocity; pairs that carry meaning
  kept apart in Oklab as most eyes and as protanopia and deuteranopia see
  them; the accent's and the notes' hue kept 17° clear of the reserved
  colours.
- **The warning red, the proposal green, the meter's green and the
  playhead are not part of a theme.** They keep SAW's hue and shift only
  in lightness.
- **Outside formulas are named with their page and licence in
  `ui/themes/sources.ts`**, which a test reads: Oklab (Björn Ottosson,
  public domain), WCAG 2.2's contrast ratio (W3C Document License), and
  the colour-blindness simulation of Viénot, Brettel and Mollon (1999)
  as libDaltonLens gives it (public domain). The spike's simulation,
  Machado and others (2009), matches its authors' page digit for digit,
  but that page states no licence, so it is not used.

## Consequences

- A theme made by hand, by Surprise me, by Claude or pasted as text goes
  through the same sums, so none of them can be a broken one.
- A look that needs its own hand-picked colour for notes, meters or
  panels is out of reach.
- The distances 0.07 and 0.14 in Oklab and the 17° are SAW's own
  yardsticks. No standard gives them.
- In a light theme everything read or drawn has to be darker than about
  half lightness, so a warm accent beside the red and the green comes out
  brown or olive. That is the price of holding the three apart for
  colour-blind eyes while words in them stay readable.
- A note quieter than a new one is fainter than 3 to 1 by design: the
  piano roll shows velocity as strength of colour.
- Once the engine is used on a screen users see, About ▸ Licences should
  carry W3C's notice, kept in `sources.ts`.
