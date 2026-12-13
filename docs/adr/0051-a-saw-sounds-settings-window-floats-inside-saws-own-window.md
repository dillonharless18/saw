# 51. A SAW sound's settings window floats inside SAW's own window

## Context

A track playing one of SAW's own sounds gets a window of its sound
settings, opened from the track's name button as a plugin track opens its
plugin (sound-settings decisions 1 and 7). It must float like a plugin
window, so Space and SAW's menu keep working while it is in front (ADR 50).
A plugin's window is a separate native panel because the plugin draws it in
another process. SAW draws this one itself, from the project it already has.

## Decision

- **The window is a panel in SAW's page**, fixed above the track list and
  the piano roll, not a second native window. It is non-modal: the rest
  of SAW stays in reach, and SAW's dialogs make it inert as they do the
  rest of the page.
- **It is moved by its title bar**, kept inside SAW's window, and one is
  open at a time: opening another track's takes its place.
- **Its sliders go through the same live drag as pan and send**: each move
  is heard at once, and the drag is one undo step when it ends.

## Consequences

- Space, SAW's key rules and the menu work with it in front with no key
  hand-over: its keys are the page's own.
- It cannot be dragged outside SAW's window or onto another screen, as a
  plugin window can.
- It follows the project as everything else on the page does: undo, redo
  and Claude's changes show in it at once, and it goes when its track no
  longer plays a SAW sound with settings.
