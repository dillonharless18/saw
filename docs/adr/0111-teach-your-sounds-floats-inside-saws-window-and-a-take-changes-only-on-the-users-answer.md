# 111. Teach Your Sounds floats inside SAW's window, and a take changes only on the user's answer

## Context

The beatbox teaching screen was the seventh pane of Settings (ADR 53).
Settings blocks SAW while it is open, so a phrase could not be taught over
a song that was playing, and its box was laid out for switches: the kit of
23 pads had 623 px. After a beatbox take the pane also showed the take's
hits, and Done put the take's notes on their drums again whether or not
the user meant it to; the screen called that "landing" the take. The user
chose a window of its own that floats as SAW's Filter window does, no
extra button on a take, and a question on closing (ui-ux 59, from spike
54).

## Decision

- **Teach Your Sounds is a panel in SAW's page**, as a SAW sound's
  settings window is (ADR 51): no second webview, non-modal, moved by its
  title bar and kept inside SAW's window, closed by its × or by Escape
  pressed inside it. Its keys are the page's own, so Space plays and the
  piano roll and the toolbar stay in reach. SAW's dialogs make it inert as
  they do the rest of the page.
- **It is at most 960 px wide** and no taller than SAW's window; past that
  its body scrolls. The kit is laid out for that width, with the hand
  percussion in two columns at its right.
- **It opens three ways**, one window at a time: **View ▸ Teach Your
  Sounds…** (`open-teach-sounds`), the last entry of Settings' list, which
  closes Settings first, and the line after a beatbox take with unclear
  hits. A way taken while it is open brings the keyboard to it. The menu
  item sits in View with the other things shown over the song; it does
  nothing while a blocking dialog is up.
- **Only the line after a take shows the take in it.** Opened from the
  menu or from Settings it shows the taught sounds alone.
- **The take it shows is the one SAW holds.** It asks for the take again
  when a take ends and when another project opens, and shows none while a
  take is being recorded, because the engine finds a hit by its place in
  whatever take it holds then. A beatbox take recorded with the window
  open was matched with everything taught, so nothing is left to apply to
  it; once SAW holds no take, nothing is left to apply at all.
- **It is drawn under SAW's other floating windows**, since it is the wide
  one and they share one layer.
- **Its own keys stay in it.** Left and Right on Track, Kit and Stacks
  never reach the selected notes, and Escape while a hit or a sound is
  held drops it and closes nothing.
- **Closing never changes the project by itself.** If something was taught
  while a take showed (one of the take's hits taught, a taught sound moved,
  split or deleted, or a phrase that taught), closing asks "Apply what you
  taught to the take you just made?". Apply matches the take's hits again
  as one undo step (`take_fixed`), and SAW says so when nothing in the
  take changed; Don't Apply closes and leaves the notes as they were. Renaming or playing a sound is not teaching. With nothing
  taught, closing asks nothing.
- **The question is a blocking alert**, outside the page it makes inert.
  The keyboard starts on Apply, because Undo takes it back and Don't Apply
  is the answer that cannot be taken back: the line after the take goes,
  and the engine lets go of the take when the next voice take starts.
  Escape answers neither: it goes back to the window.
- **Either answer ends the line after the take.** A close that asked
  nothing leaves the line where it was.
- **What the window is, pure**: `teachSoundsState.ts` holds whether it is
  open, which take it shows, whether something was taught on it and whether
  it is asking, as functions from one state to the next;
  `useTeachSoundsWindow` is the shell that calls the bridge.

## Consequences

- A phrase can be taught, and a taught sound tried, while the song plays.
- The item is the last in View, after Layouts.
- The window cannot be dragged outside SAW's window or onto another
  screen, as with ADR 51.
- The word "land" is gone from the screen and from the refusal the engine
  gives when it cannot apply what was taught.
- Words that sent the user to Settings ▸ Beatbox name the window instead:
  the sentence Claude is sent about taught sounds and the refusal to record
  while SAW is listening for sounds to teach.
- Until the strip of ui-ux 57 exists, the window has no button of its own
  on SAW's page.
