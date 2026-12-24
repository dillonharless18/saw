# 135. A switch that is on is filled, and the accent marks only the main action and what you are working on

## Context

ui-ux 55, from the second UI/UX review's rules 5 and 6, and bugs 424.
One accent colour showed two ideas: "this is switched on" and "this is
the one you are working on". Where both met on one row (the showing
track with Solo on) neither stood out, and on and off differed by
colour alone, which red-green colour-blind eyes and a greyscale picture
do not show. The user: separating them is worth it.

The makers' pages of Logic Pro, Ableton Live, Bitwig Studio, Cubase and
REAPER were read for how they draw a switch that is on against the
selected track; none says in words (only a search excerpt of Apple's
page says Logic's Solo turns yellow). So the review's own proposal was
built.

## Decision

- **A switch that is on is a filled chip with heavier words**: fill and
  edge `--on-fill`, words `--on-text`, weight 600. Off stays hollow with
  its grey edge. `--on-fill` is `var(--text-muted)` and `--on-text` is
  `var(--bg)`, worked out in the stylesheet as `--lit-fill` is, so every
  built-in and made theme has them, and the pair already stands at
  4.5:1 (the quiet text's rule). `ui/themeContrast.ts` names them
  (`ON_FILL`, `ON_TEXT`) and holds "words on a switch that is on" and
  "a switch that is on, against its panel" by name.
- **A switch silenced by another's solo, or on but overruled**, is
  dashed and tinted with the on fill (12% and 22%), not the accent.
- **Which look a thing takes:** a switch that sets something is on; a
  control that picks what you look at or work on takes the accent.
  - On: the toolbar's switches (Keyboard and Voice too), M and S, lane
    switches, effect on/off, Settings' Brightness, the theme gallery's
    chosen tile (the theme in use), and the cycle (bug 553): its ruler
    bar and the song map's mark take `--on-fill`, and its tint over the
    ruler and the rows is the quiet text's grey, as when it is off.
  - The accent, as what you are working on: the showing track and the
    chosen Mix strip, the showing song-map row, the pane showing on the
    icon strip, Settings' chosen pane, Teach Your Sounds' view and
    picked pad, row, stack or kit piece, the chosen lyrics version, the
    chosen lane point and the box being dragged, the name and lyric
    boxes being typed in, the held clip edge, and where a thing being
    moved will land.
  - The accent, as the main action: `button.primary` (Play, Accept,
    Create, Keep, Save) and a question card's recommended answer.
  - `ui/accentJobs.test.ts` lists these, and fails on any other rule
    that draws the accent, on any other token worked out from it, and
    on the roll's or ruler's painter taking it up anywhere new.
- **Neutral now:** the fader, slider and knob fill (`--text`); a
  control a curve drives is a hollow thumb or a dashed pointer; notice,
  quote and tone-card edges; the chat's status dot; the checklist's
  working mark; the opening screen's bar and spinner; a pane divider
  being dragged; a lane's "has a curve" dot; the automation curve and
  its points' edges.
- **A muted track's head dims**, all but M and S: its head in Write and
  its strip in Mix.

## Consequences

- Kept on the accent and not either job: the keyboard's focus ring
  and the menu item under the pointer or keys (rule 12, unanswered); a
  stress mark you made (bug 511 decides its colour).
- The cycle's grey tint is barely stronger on than off: 10% of the
  quiet text on, against 10% (dark) and 8% (light) off. At 11% SAW's own
  Dark puts a bar line under 1.4 to 1 from a beat line. So the rows
  under the cycle look nearly alike on and off, and the ruler's solid
  bar, the song map's mark and the Cycle switch tell them apart (bug
  553).
- A fader's fill against its rail is not held to a ratio: under bolder
  contrast the rail brightens to 2.4 to 1 from the fill, and the pink
  fill was never held either. The thumb carries the value.
- What a muted head dims (half strength) is not held by the contrast
  check, as nothing dimmed on purpose is (ADR 100).
