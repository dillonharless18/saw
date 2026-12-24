# 125. A strip of icons on the right edge chooses what the right-hand pane shows

## Context

The chat's header held three things that were not the chat: Lyrics and
Lens, which switched the chat's pane to the project's lyrics or its lens,
and Clear chat and API key…, the second shown only once a key was set, so
the header's buttons moved when the key was set. Spike 54 drew three ways
to lay Settings out; the user chose shape C: Settings in its own box
(ADR 53 stands) and a strip of icons down SAW's right edge for the things
reached often, the way the user remembers Synthesizer V doing it
(Dreamtonics' manual refused automated readers, so how Synthesizer V does
it is unchecked). Teach Your Sounds has a window of its own (ADR 111) and
the user wanted an icon for it on the strip. Which icons the strip holds
is to become the user's to edit (ui-ux 61).

## Decision

- **The strip is one list**, `ui/strip/stripEntries.ts`: an entry each for
  Chat, Lyrics, Lens and Teach Your Sounds at the top and Settings at the
  foot, each with its name, its word under the icon, its hover words and
  its key. The strip, the key rule and the tests read the list, so an icon
  is added, moved or taken away in one place.
- **It is 60 px wide, the last thing in the workspace**, after the chat and
  outside `.mixer`, at the window's right edge. The mixer gives up width
  only from its scrolling strips (ui-ux 58), so Master stays whole. SAW's
  dialogs make the strip inert as they do the rest of the workspace.
- **Which pane shows lives in App**, as one value: chat, lyrics or lens.
  Choosing an icon shows its pane; choosing the one already shown leaves it
  shown, since the pane always shows something, and Chat brings the chat
  back. Opening another project shows the chat again, as before.
- **Teach Your Sounds' icon opens its window and the gear opens Settings**,
  the same ways the menu does; each shows chosen while its window is open.
- **Keys:** ⌥⌘1 Chat, ⌥⌘2 Lyrics, ⌥⌘3 Lens, ⌥⌘4 Teach Your Sounds, matched
  by the key's place (`code`), since Option changes the character. They
  work from the chat's box too, and not while a dialog owns the keys. The
  gear's key is the menu's ⌘, as before. ⌘1 and ⌘2 are Write and Mix, and
  ⌃1 to ⌃4 move between Spaces on many Macs.
- **The chosen icon** has today's chosen look, an accent edge on a lit
  fill, and its name in bold, so it is told by its edge and weight and not
  by colour alone. The Lens icon's spoken name says the lens picked ("Lens:
  Jazz").
- **The chat's header is "Claude" and a ••• button** whose menu holds Clear
  chat and API key…, so nothing in the header moves when the key is set.
- **The icons are SAW's own**, plain inline SVG strokes in the text's
  colour. No icon package.

## Consequences

- The strip costs 60 px of every screen. At 1200 wide in Mix one fewer
  track strip shows before the mixer scrolls.
- Claude has no tool to switch panes, as it had none for the header's
  switch: it already reads what each pane holds (lyrics_list, set_lens).
  Its system prompt now says the Lyrics list opens from the side strip.
