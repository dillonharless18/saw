# 147. One rule for the native menus under a dialog, and an open pop-up menu keeps the keys

## Context

While a dialog was up, the File menu and View ▸ Write/Mix and Layouts
did nothing, but the Track menu and View ▸ Track Heads went quiet only
under the loading screen: with "Save changes?" up for Open, Track ▸
Delete deleted a track (bugs 389). The menus went by three rules: the
File menu's (which let "Save the project first?" and "Include silent
tracks?" through), View's, and the one for items that open a sheet.

The clip menu and the automation point menu let keys bubble to the
window, so Delete in the clip menu deleted the clip and the arrows
nudged it (bugs 391). The menus built on `MenuPanel` and the Customize
menu already stopped every key.

## Decision

- **One rule for every native menu.** `menusAnswer(up, covered)` in
  `ui/app/appWindows.ts`: a menu choice acts only when nothing covers
  the project and no dialog is up (`aDialogIsUp`, which counts every
  sheet, question and dialog drawn deep in the page). The File menu
  with Revert To, View's items, the Track menu, View ▸ Track Heads and
  the items that open a sheet all use it. A choice dropped this way
  sends its tick back as the project has it. Settings keeps one
  difference: chosen again while it is up, it is raised.
- **The two questions asked inside file work no longer let the File
  menu through.** Under them a File choice could only say another save
  or open had not finished; now it does nothing, as under any dialog.
  This amends ADR 138's last consequence: no dialog has a field of its
  own for the File menu any more.
- **An open pop-up menu keeps the keys.** `KeyState.menuOpen`, read
  from the page by the shell (`aMenuIsOpenOnPage`: any `[role=menu]`),
  and the rule `aMenuOwnsKeys`, after the dialogs' rules: no key
  reaches the project or the app while a menu is open, and none is
  prevented, so the menu's items keep Enter and Space. ⌘. still stops
  Claude. Each menu's own Escape closes it first. Only a key pressed in
  SAW's window asks: a key from a plugin's window still plays, saves
  and undoes while a menu is left open behind it.
- The page is asked, not React state, so a menu drawn anywhere is
  covered without telling `App`, and a menu whose items are all
  disabled, where the keyboard stays on the clip, keeps the keys too.

## Consequences

- A new native menu item uses `menusAnswer`; a new pop-up menu needs
  `role="menu"` and nothing else.
- Fades already kept its Escape (ADR 138); a test now holds that Escape
  there keeps the clip selected.
