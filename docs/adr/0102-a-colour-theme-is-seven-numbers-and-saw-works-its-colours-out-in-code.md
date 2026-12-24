# 102. A colour theme is seven numbers, and SAW works its colours out in code

## Context

ui-ux 50, from spike 49. The user wants many looks to pick from, a way to
make their own, and Claude able to make one from words, without anyone
being able to make SAW unreadable. `ui/theme.css` has 68 colour tokens. A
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
  one asked for that holds every rule. A colour that would hold only by
  going pale or near black is turned instead, by up to 30°, to keep at
  least 0.7 of the colour its hue can have while still readable. The
  answer says how many degrees each was turned, and no more: several
  rules can cause one turn, so it names no single cause.
- **Not in the stylesheet.** Relative colours and `contrast-color()` are
  missing from the web view on older Macs (spike 49, Appendix A).
- **"SAW" is not a colour theme.** The first gallery entry has no
  numbers and sets no token; the page is `ui/theme.css` as written.
- **The colours reach a page as stylesheet text** (`coloursStylesheet`):
  a `:root` block and a `:root[data-theme="light"]` block after
  `theme.css`. The **Theme** (ADR 55) goes on choosing the side through
  `data-theme`, and nothing has to watch for the side changing.
- **Tokens left alone.** The three the stylesheet derives with `var()`
  follow the accent and the bus colour on the page. Seven suit any
  theme: the drum kit's brass and ink, and two dimmings. A test reads the
  stylesheet, so a new token must be put on one list or the other.
- **Contrast is measured by the one check every theme is held to**
  (ADR 100, `ui/themeContrast.ts`), not by a second one. The engine sets
  every token that check reads, the dimming of a gap between clips too,
  so a colour theme can be checked from its own tokens before it reaches
  a page. `ui/themes/checks.ts` adds what that check leaves to the
  engine: 16 more contrast rules in its own form (text on the kick drum;
  words written in the bus colour, the recording red and the proposal
  green; and meters, the playhead, track colours, check marks and the
  keyboard on grounds it leaves out), 18 pairs that carry meaning kept apart in
  Oklab as most eyes and as protanopia and deuteranopia see them, with
  the accent's and the notes' hue kept 17° clear of the reserved colours,
  and panel lines kept quieter than control edges. The tests run all of
  it on every gallery theme and on 300 random themes from one seed.
- **The engine aims 2% over each line.** It mixes colours as screen
  colours, rounded; the check mixes them unrounded. Without the margin
  about one theme-side in four missed a line by a hundredth.
- **The rows a note is drawn on are tinted by the cycle**, with quiet
  text whether it is on or off (the accent until bug 553), so the quiet
  text, the accent it stands off, and the colours checked on those rows
  depend on each other. The engine works them out without the
  tints, then again under the tints its own accent and quiet text make,
  until those two stop changing. From one round to the next a colour
  that still holds is kept, and a colour SAW keeps as its own only moves
  further from where it starts, so the rounds settle: 1,600 theme-sides
  came out the same whether three, four or twelve rounds were allowed.
  The code stops after five rounds under tints.
- **The warning red, the proposal green, the meter's green and the
  playhead are not part of a theme.** They keep SAW's hue and shift only
  in lightness. Bolder contrast raises text, quiet text, edges, marks and
  bar lines a step (12, 7, 4.5, 4.5 and 3 to 1); nothing that carries a
  meaning is asked for 7 to 1, which on a soft dark background would wash
  the red to pink. The accent and the notes are searched at the bolder
  line first. A turn of up to 30° is worth it for bolder; where more
  would be needed, whichever line turns the hue least wins, so about one
  bolder theme-side in six keeps a note at the normal line.
- **`coloursOf` always answers.** Bolder text aims at 12 to 1 and stops
  at white or black where a ground allows no more. If no shade of an
  accent or a note held every rule, the nearest would be returned and the
  checks, run on the answer, would say which rule broke; no theme in
  the tests reaches that.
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
- The distances 0.07 and 0.14 in Oklab, the 17°, the 30° and 0.7 of the
  turn, the 2% margin, and bolder's 12 to 1 are SAW's own yardsticks. No
  standard gives them.
- In a light theme a note carries a white lyric, so notes and the accent
  (the chosen note's colour) are darker than about 0.43 lightness. On a
  deeper light background the proposal green has no shade that is both
  3 to 1 from its own bar and pale enough for a dark lyric, so it goes
  dark with a white one, and a warm accent, held apart from it and from
  the red as colour-blind eyes see them, comes out near black (Sunset's
  light accent is `#381700`). That is the price of the rules together;
  loosening one is a product decision.
- Not held, because the one check does not hold them for SAW's own
  colours either: a note quieter than velocity 80 (bug 444), a proposed
  note's lyric written on the bare row while the original is heard (bug
  439), and bar lines over a gap between clips (bug 445). Whatever fixes
  those for Dark and Light should add its rule to the one check, and the
  engine then has to hold it.
- Once the engine is used on a screen users see, About ▸ Licences should
  carry W3C's notice, kept in `sources.ts`.
