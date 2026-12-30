import { describe, expect, it } from "vitest";

import { arrowMove, keyOutcome, LEFT_ALONE, runKeyAction, TOOLBAR_KEYS, type KeyAction, type KeyHandlers, type KeyPress, type KeyState } from "./appKeys";

const GRID = 240;
const loud = { clipId: 1, noteId: 1, velocity: 120 };
const soft = { clipId: 1, noteId: 2, velocity: 40 };
const NOWHERE = { textEntry: false, control: false, keyedControl: false };
const IN_TEXT = { textEntry: true, control: true, keyedControl: false };
const ON_BUTTON = { textEntry: false, control: true, keyedControl: false };
const ON_MENU = { textEntry: false, control: true, keyedControl: true };

const press = (key: string, extra: Partial<KeyPress> = {}): KeyPress => ({
  key,
  code: key === " " ? "Space" : `Key${key.toUpperCase()}`,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  ctrlKey: false,
  repeat: false,
  target: NOWHERE,
  ...extra,
});
const cmd = (key: string, extra: Partial<KeyPress> = {}) => press(key, { metaKey: true, ...extra });
const held = (key: string, extra: Partial<KeyPress> = {}) => press(key, { repeat: true, ...extra });

const idle: KeyState = {
  askingToDiscard: false,
  leaving: false,
  savingToLeave: false,
  creating: false,
  inASheet: false,
  dialogUp: false,
  menuOpen: false,
  opening: false,
  covered: false,
  selected: 0,
  notesShown: 0,
  chosenNotes: [],
  clipboard: "nothing",
  proposal: null,
  onDrumTrack: false,
  grid: GRID,
  textSelectedOnPage: false,
  pencil: false,
  clipSelected: false,
  sectionSelected: false,
  recording: false,
};
const withNotes: Partial<KeyState> = { selected: 2, chosenNotes: [loud, soft] };
const withProposal: Partial<KeyState> = { proposal: { hearing: "proposal", variations: 3, stillWriting: false } };
const whileClaudeWrites: Partial<KeyState> = { proposal: { hearing: "proposal", variations: 3, stillWriting: true } };
const withPencil: Partial<KeyState> = { pencil: true };
const withClip: Partial<KeyState> = { clipSelected: true };
const askingToDiscard: Partial<KeyState> = { ...withProposal, askingToDiscard: true };

const taken = (action: KeyAction | null) => ({ preventDefault: true, action });
const passedOn = (action: KeyAction) => ({ preventDefault: false, action });
const outcome = (key: KeyPress, state: Partial<KeyState> = {}) => keyOutcome(key, { ...idle, ...state });

type Row = [string, KeyPress, Partial<KeyState>, ReturnType<typeof keyOutcome>];

describe("the app's keyboard", () => {
  const rows: Row[] = [
    ["the loading screen keeps Space from playing the project behind it", press(" "), { covered: true }, LEFT_ALONE],
    ["the loading screen keeps ⌘S and the selection's keys, as pressed in the page, from the project behind it", cmd("s"), { covered: true, ...withNotes }, LEFT_ALONE],
    ["the loading screen keeps ⌘. from the chat behind it", cmd("."), { covered: true }, LEFT_ALONE],
    ["Escape cancels the unsaved prompt drawn over the loading screen", press("Escape"), { covered: true, leaving: true }, passedOn({ type: "cancelLeaving" })],
    ["Escape leaves the unsaved prompt over the loading screen up while its save is under way", press("Escape"), { covered: true, leaving: true, savingToLeave: true }, LEFT_ALONE],
    ["the loading screen keeps ⌘. from the chat behind it with the unsaved prompt over it too", cmd("."), { covered: true, leaving: true }, LEFT_ALONE],
    ["⌘. stops Claude, even with the unsaved prompt up", cmd("."), { leaving: true }, taken({ type: "stopClaude" })],
    ["⌘. stops Claude while typing", cmd(".", { target: IN_TEXT }), {}, taken({ type: "stopClaude" })],
    ["Escape keeps the proposal while asked whether to discard it, before rejecting it", press("Escape"), askingToDiscard, taken({ type: "keepProposal" })],
    ["Enter keeps the proposal while asked whether to discard it, before accepting it", press("Enter"), askingToDiscard, taken({ type: "keepProposal" })],
    ["Enter on the prompt's own buttons keeps the proposal too", press("Enter", { target: ON_BUTTON }), askingToDiscard, taken({ type: "keepProposal" })],
    ["the discard prompt comes before the pencil's Escape", press("Escape"), { ...askingToDiscard, ...withPencil }, taken({ type: "keepProposal" })],
    ["the discard prompt keeps every other key from the app", press("ArrowUp"), { ...askingToDiscard, ...withNotes }, LEFT_ALONE],
    ["the discard prompt keeps ⌘Z from the app", cmd("z"), askingToDiscard, LEFT_ALONE],
    ["Escape cancels the unsaved prompt", press("Escape"), { leaving: true }, passedOn({ type: "cancelLeaving" })],
    ["Escape leaves the unsaved prompt up while its save is under way", press("Escape"), { leaving: true, savingToLeave: true }, LEFT_ALONE],
    ["the unsaved prompt keeps every other key from the app", cmd("s"), { leaving: true }, LEFT_ALONE],
    ["the unsaved prompt comes before the New dialog", press("Escape"), { leaving: true, creating: true }, passedOn({ type: "cancelLeaving" })],
    ["Escape closes the New dialog", press("Escape"), { creating: true }, passedOn({ type: "closeNewDialog" })],
    ["Escape leaves the New dialog up while a project is opening", press("Escape"), { creating: true, opening: true }, LEFT_ALONE],
    ["the New dialog keeps every other key from the app", press(" "), { creating: true }, LEFT_ALONE],
    ["Escape closes the Settings window", press("Escape"), { inASheet: true }, passedOn({ type: "closeSettings" })],
    ["the Settings window keeps every other key from the app", press(" "), { inASheet: true }, LEFT_ALONE],
    ["the Settings window keeps ⌘S from the app", cmd("s"), { inASheet: true }, LEFT_ALONE],
    ["the unsaved prompt comes before the Settings window", press("Escape"), { leaving: true, inASheet: true }, passedOn({ type: "cancelLeaving" })],
    ["any other dialog keeps Space from the project behind it", press(" "), { dialogUp: true }, LEFT_ALONE],
    ["any other dialog keeps ⌘Z from the project behind it", cmd("z"), { dialogUp: true }, LEFT_ALONE],
    ["any other dialog keeps ⌘S from the app", cmd("s"), { dialogUp: true }, LEFT_ALONE],
    ["Escape cancels the question of any other dialog, and keeps it from the selection behind it", press("Escape"), { dialogUp: true, ...withNotes }, passedOn({ type: "cancelQuestion" })],
    ["⌘. stops Claude under any other dialog, writing on behind it", cmd("."), { dialogUp: true }, taken({ type: "stopClaude" })],
    ["an open menu keeps Delete from the clip selected behind it", press("Delete"), { menuOpen: true, ...withClip }, LEFT_ALONE],
    ["an open menu keeps Backspace from the notes selected behind it", press("Backspace"), { menuOpen: true, ...withNotes }, LEFT_ALONE],
    ["an open menu keeps the arrows from the clip behind it", press("ArrowRight"), { menuOpen: true, ...withClip }, LEFT_ALONE],
    ["an open menu keeps Space for its own items", press(" "), { menuOpen: true }, LEFT_ALONE],
    ["an open menu keeps Enter for its own items", press("Enter"), { menuOpen: true }, LEFT_ALONE],
    ["an open menu keeps Escape from the selection behind it", press("Escape"), { menuOpen: true, ...withNotes }, LEFT_ALONE],
    ["an open menu keeps ⌘S from the app", cmd("s"), { menuOpen: true }, LEFT_ALONE],
    ["⌘. stops Claude with a menu open", cmd("."), { menuOpen: true }, taken({ type: "stopClaude" })],
    ["a dialog over an open menu still answers Escape", press("Escape"), { menuOpen: true, dialogUp: true }, passedOn({ type: "cancelQuestion" })],
    ["Escape closes the Settings window while another dialog is up too", press("Escape"), { inASheet: true, dialogUp: true }, passedOn({ type: "closeSettings" })],
    ["⌘N puts up the New dialog", cmd("n"), {}, taken({ type: "newProject" })],
    ["a held ⌘N is kept from the browser and does nothing more", cmd("n", { repeat: true }), {}, taken(null)],
    ["⇧⌘N is not New", cmd("N", { shiftKey: true }), {}, LEFT_ALONE],
    ["⌥⌘N and ⌃⌘N are New all the same", cmd("n", { altKey: true, ctrlKey: true }), {}, taken({ type: "newProject" })],
    ["⌥⌘S saves all the same", cmd("s", { altKey: true }), {}, taken({ type: "save", saveAs: false })],
    ["⌘S saves", cmd("s"), {}, taken({ type: "save", saveAs: false })],
    ["⇧⌘S saves under a new name", cmd("S", { shiftKey: true }), {}, taken({ type: "save", saveAs: true })],
    ["⌘S saves from a text field", cmd("s", { target: IN_TEXT }), {}, taken({ type: "save", saveAs: false })],
    ["a held ⌘S saves once", cmd("s", { repeat: true }), {}, taken(null)],
    ["⌘O opens", cmd("o"), {}, taken({ type: "open" })],
    ["a held ⌘O opens once", cmd("o", { repeat: true }), {}, taken(null)],
    ["⇧⌘O is not Open", cmd("O", { shiftKey: true }), {}, LEFT_ALONE],
    ["⌘K reaches the chat box from a text field", cmd("k", { target: IN_TEXT }), {}, taken({ type: "focusChat" })],
    ["/ reaches the chat box when not typing", press("/"), {}, taken({ type: "focusChat" })],
    ["/ is typed in a text field", press("/", { target: IN_TEXT }), {}, LEFT_ALONE],
    ["⌃/ is not the chat box", press("/", { ctrlKey: true }), {}, LEFT_ALONE],
    ["a text field keeps Space for typing", press(" ", { target: IN_TEXT }), {}, LEFT_ALONE],
    ["a text field keeps Delete", press("Backspace", { target: IN_TEXT }), withNotes, LEFT_ALONE],
    ["⇧⌘D dictates", cmd("D", { shiftKey: true }), {}, taken({ type: "dictate" })],
    ["⇧⌘D dictates from a text field", cmd("D", { shiftKey: true, target: IN_TEXT }), {}, taken({ type: "dictate" })],
    ["⇧⌘D dictates with notes selected, not duplicating them", cmd("D", { shiftKey: true }), withNotes, taken({ type: "dictate" })],
    ["⇧⌘D dictates with a clip selected, not duplicating it", cmd("D", { shiftKey: true }), withClip, taken({ type: "dictate" })],
    ["a held ⇧⌘D is kept from the page and does nothing more", cmd("D", { shiftKey: true, repeat: true }), {}, taken(null)],
    ["⌥⇧⌘D does not dictate", cmd("D", { shiftKey: true, altKey: true }), {}, LEFT_ALONE],
    ["the discard prompt keeps ⇧⌘D from the app", cmd("D", { shiftKey: true }), askingToDiscard, LEFT_ALONE],
    ["the unsaved prompt keeps ⇧⌘D from the app", cmd("D", { shiftKey: true }), { leaving: true }, LEFT_ALONE],
    ["the New dialog keeps ⇧⌘D from the app", cmd("D", { shiftKey: true }), { creating: true }, LEFT_ALONE],
    ["⌘D duplicates the selection", cmd("d"), withNotes, taken({ type: "duplicate" })],
    ["⌘D is kept from the browser with nothing selected", cmd("d"), {}, taken({ type: "duplicate" })],
    ["a held ⌘D duplicates once", cmd("d", { repeat: true }), withNotes, taken(null)],
    ["⌥⌘D is not duplicate", cmd("d", { altKey: true }), withNotes, LEFT_ALONE],
    ["⌘A selects every note, with none selected", cmd("a"), {}, taken({ type: "selectAll" })],
    ["a held ⌘A selects every note again", cmd("a", { repeat: true }), {}, taken({ type: "selectAll" })],
    ["⌘C copies the selected notes", cmd("c"), withNotes, taken({ type: "copy" })],
    ["⌘C is the browser's with nothing selected", cmd("c"), {}, LEFT_ALONE],
    ["⌘C is the browser's while text is selected on the page", cmd("c"), { ...withNotes, textSelectedOnPage: true }, LEFT_ALONE],
    ["a held ⌘C copies once", cmd("c", { repeat: true }), withNotes, taken(null)],
    ["⌘X cuts the selected notes", cmd("x"), withNotes, taken({ type: "cut" })],
    ["⌘X is the browser's with nothing selected", cmd("x"), {}, LEFT_ALONE],
    ["⌘V pastes what was copied", cmd("v"), { clipboard: "notes" }, taken({ type: "paste" })],
    ["⌘V is the browser's with nothing copied", cmd("v"), {}, LEFT_ALONE],
    ["a held ⌘V pastes once", cmd("v", { repeat: true }), { clipboard: "notes" }, taken(null)],
    ["Enter accepts an open proposal", press("Enter"), withProposal, taken({ type: "acceptProposal" })],
    ["a held Enter does not accept", held("Enter"), withProposal, LEFT_ALONE],
    ["Enter on a button keeps its own meaning", press("Enter", { target: ON_BUTTON }), withProposal, LEFT_ALONE],
    ["a held Enter with a proposal open does not go to the start", held("Enter"), { ...withProposal, ...withNotes }, LEFT_ALONE],
    ["Escape rejects an open proposal", press("Escape"), withProposal, taken({ type: "rejectProposal" })],
    ["a held Escape rejects once", held("Escape"), withProposal, taken(null)],
    ["Escape rejects an open proposal before letting the selection go", press("Escape"), { ...withProposal, ...withNotes }, taken({ type: "rejectProposal" })],
    ["Enter goes back to the start with no proposal", press("Enter"), {}, taken({ type: "goToStart" })],
    ["a held Enter goes back to the start once", held("Enter"), {}, taken(null)],
    ["Enter in a text field is the field's", press("Enter", { target: IN_TEXT }), {}, LEFT_ALONE],
    ["Enter on a button with no proposal keeps its own meaning", press("Enter", { target: ON_BUTTON }), {}, LEFT_ALONE],
    ["⇧Enter does not go to the start", press("Enter", { shiftKey: true }), {}, LEFT_ALONE],
    ["⌘Enter does not go to the start", cmd("Enter"), {}, LEFT_ALONE],
    ["⌥Enter does not go to the start", press("Enter", { altKey: true }), {}, LEFT_ALONE],
    ["Enter goes back to the start with notes selected", press("Enter"), withNotes, taken({ type: "goToStart" })],
    ["Enter goes back to the start with a clip selected", press("Enter"), withClip, taken({ type: "goToStart" })],
    ["Enter goes back to the start while recording", press("Enter"), { recording: true }, taken({ type: "goToStart" })],
    ["Enter does not accept while Claude is still writing", press("Enter"), whileClaudeWrites, taken(null)],
    ["Escape still rejects while Claude is still writing", press("Escape"), whileClaudeWrites, taken({ type: "rejectProposal" })],
    ["a variation can still be picked while Claude is still writing", press("2"), whileClaudeWrites, taken({ type: "selectVariation", index: 1 })],
    ["Up moves the selected notes a semitone", press("ArrowUp"), withNotes, taken({ type: "moveNotes", deltaTicks: 0, deltaPitch: 1 })],
    ["⇧Down moves them an octave", press("ArrowDown", { shiftKey: true }), withNotes, taken({ type: "moveNotes", deltaTicks: 0, deltaPitch: -12 })],
    ["Right moves them a grid step, held or not", held("ArrowRight"), withNotes, taken({ type: "moveNotes", deltaTicks: GRID, deltaPitch: 0 })],
    ["Left moves them back a grid step", press("ArrowLeft"), withNotes, taken({ type: "moveNotes", deltaTicks: -GRID, deltaPitch: 0 })],
    ["⇧Right is not a move", press("ArrowRight", { shiftKey: true }), withNotes, LEFT_ALONE],
    ["Up on a drum track goes to the next pad", press("ArrowUp"), { ...withNotes, onDrumTrack: true }, taken({ type: "moveNotes", deltaTicks: 0, deltaPitch: 1 })],
    ["⇧Up on a drum track is kept from the page and asks for nothing", press("ArrowUp", { shiftKey: true }), { ...withNotes, onDrumTrack: true }, taken(null)],
    ["arrows move nothing with nothing selected", press("ArrowUp"), {}, LEFT_ALONE],
    ["arrows move the notes while a proposal is open, leaving the asking to the gate", press("ArrowUp"), { ...withNotes, ...withProposal }, taken({ type: "moveNotes", deltaTicks: 0, deltaPitch: 1 })],
    ["arrows on a menu or slider are its own", press("ArrowUp", { target: ON_MENU }), withNotes, LEFT_ALONE],
    ["⌃Up is not a move", press("ArrowUp", { ctrlKey: true }), withNotes, LEFT_ALONE],
    [
      "⌥Up makes the selected notes louder, each stopping at its limit",
      press("ArrowUp", { altKey: true }),
      withNotes,
      taken({ type: "setVelocities", notes: [{ ...loud, velocity: 127 }, { ...soft, velocity: 50 }] }),
    ],
    [
      "⌥Down makes them quieter, a step for every repeat",
      held("ArrowDown", { altKey: true }),
      withNotes,
      taken({ type: "setVelocities", notes: [{ ...loud, velocity: 110 }, { ...soft, velocity: 30 }] }),
    ],
    [
      "⌥Up with every note at its limit is kept from the page and asks for nothing",
      press("ArrowUp", { altKey: true }),
      { selected: 1, chosenNotes: [{ ...loud, velocity: 127 }] },
      taken(null),
    ],
    [
      "⌥Up changes the velocities while a proposal is open, leaving the asking to the gate",
      press("ArrowUp", { altKey: true }),
      { ...withNotes, ...withProposal },
      taken({ type: "setVelocities", notes: [{ ...loud, velocity: 127 }, { ...soft, velocity: 50 }] }),
    ],
    ["⌥Up on a slider is the slider's", press("ArrowUp", { altKey: true, target: ON_MENU }), withNotes, LEFT_ALONE],
    ["⌥⇧Up is not louder", press("ArrowUp", { altKey: true, shiftKey: true }), withNotes, LEFT_ALONE],
    ["2 picks the second variation", press("2"), withProposal, taken({ type: "selectVariation", index: 1 })],
    ["a held 2 picks it once", held("2"), withProposal, taken(null)],
    ["4 is nothing when there are three variations", press("4"), withProposal, LEFT_ALONE],
    ["1 is nothing when the proposal offers no choice", press("1"), { proposal: { hearing: "proposal", variations: 1, stillWriting: false } }, LEFT_ALONE],
    ["a digit typed at a menu is the menu's", press("2", { target: ON_MENU }), withProposal, LEFT_ALONE],
    ["Q quantises the selected notes to the grid", press("q"), withNotes, taken({ type: "quantise", stepTicks: GRID })],
    ["⇧Q opens the swing for the selected notes", press("Q", { shiftKey: true }), withNotes, taken({ type: "swing" })],
    ["⇧Q is nothing with nothing selected", press("Q", { shiftKey: true }), {}, LEFT_ALONE],
    ["a held Q quantises once", held("q"), withNotes, taken(null)],
    ["Q with nothing selected quantises every note of the track shown", press("q"), { notesShown: 5 }, taken({ type: "quantise", stepTicks: GRID })],
    ["Q with nothing selected quantises the hits of a drum track too", press("q"), { notesShown: 5, onDrumTrack: true }, taken({ type: "quantise", stepTicks: GRID })],
    ["Q is nothing with no notes on the track shown", press("q"), {}, LEFT_ALONE],
    ["⇧Q is nothing with nothing selected, notes shown or not", press("Q", { shiftKey: true }), { notesShown: 5 }, LEFT_ALONE],
    ["⌥Q snaps the selected notes' lengths to the grid", press("œ", { altKey: true, code: "KeyQ" }), withNotes, taken({ type: "snapEnds", stepTicks: GRID })],
    ["⌥Q with nothing selected snaps the lengths of every note of the track shown", press("œ", { altKey: true, code: "KeyQ" }), { notesShown: 5 }, taken({ type: "snapEnds", stepTicks: GRID })],
    ["a held ⌥Q snaps once", held("œ", { altKey: true, code: "KeyQ" }), withNotes, taken(null)],
    ["⌥Q is nothing on a drum track, whose hits have no length to snap", press("œ", { altKey: true, code: "KeyQ" }), { ...withNotes, onDrumTrack: true }, LEFT_ALONE],
    ["⌥Q is nothing with no notes on the track shown", press("œ", { altKey: true, code: "KeyQ" }), {}, LEFT_ALONE],
    ["⌥⇧Q is not a snap", press("Œ", { altKey: true, shiftKey: true, code: "KeyQ" }), withNotes, LEFT_ALONE],
    ["⌥Q typed at a menu is the menu's", press("œ", { altKey: true, code: "KeyQ", target: ON_MENU }), withNotes, LEFT_ALONE],
    ["⌥Q typed in a text field is the field's", press("œ", { altKey: true, code: "KeyQ", target: IN_TEXT }), withNotes, LEFT_ALONE],
    ["Q quantises while a proposal is open, leaving the asking to the gate", press("q"), { ...withNotes, ...withProposal }, taken({ type: "quantise", stepTicks: GRID })],
    ["B opens the drum pattern on a drum kit's track", press("b"), { onDrumTrack: true }, taken({ type: "drumPattern" })],
    ["B opens it with notes selected too", press("b"), { ...withNotes, onDrumTrack: true }, taken({ type: "drumPattern" })],
    ["B is nothing on a track of pitches", press("b"), {}, LEFT_ALONE],
    ["B typed at a menu is the menu's", press("b", { target: ON_MENU }), { onDrumTrack: true }, LEFT_ALONE],
    ["U flips Show Only Sounds in Use on a drum kit's track", press("u"), { onDrumTrack: true }, taken({ type: "toggleSoundsInUse" })],
    ["U flips it with notes selected too", press("u"), { ...withNotes, onDrumTrack: true }, taken({ type: "toggleSoundsInUse" })],
    ["a held U flips it once", held("u"), { onDrumTrack: true }, taken(null)],
    ["U is nothing on a track of pitches", press("u"), {}, LEFT_ALONE],
    ["U typed at a menu is the menu's", press("u", { target: ON_MENU }), { onDrumTrack: true }, LEFT_ALONE],
    ["U typed in a text box is the box's", press("u", { target: IN_TEXT }), { onDrumTrack: true }, LEFT_ALONE],
    ["⌘U is not SAW's", cmd("u"), { onDrumTrack: true }, LEFT_ALONE],
    ["F shows the whole project", press("f"), {}, taken({ type: "fit" })],
    ["a held F fits once", held("f"), {}, taken(null)],
    ["F typed at a menu is the menu's", press("f", { target: ON_MENU }), {}, LEFT_ALONE],
    ["A switches to the original while the proposal plays", press("a"), withProposal, taken({ type: "hear", side: "original" })],
    ["A switches to the proposal while the original plays", press("a"), { proposal: { hearing: "original", variations: 1, stillWriting: false } }, taken({ type: "hear", side: "proposal" })],
    ["a held A switches once", held("a"), withProposal, taken(null)],
    ["A is nothing with no proposal", press("a"), {}, LEFT_ALONE],
    ["Delete deletes the selected notes", press("Delete"), withNotes, taken({ type: "deleteNotes" })],
    ["the Mac delete key, Backspace, deletes them too, held or not", held("Backspace"), withNotes, taken({ type: "deleteNotes" })],
    ["Delete is the browser's with nothing selected", press("Delete"), {}, LEFT_ALONE],
    ["⌘Z undoes, held or not", cmd("z", { repeat: true }), {}, taken({ type: "undo" })],
    ["⇧⌘Z redoes", cmd("Z", { shiftKey: true }), {}, taken({ type: "redo" })],
    ["Escape lets the selection go, leaving the key to the page", press("Escape"), withNotes, passedOn({ type: "clearSelection" })],
    ["Space starts or stops playback", press(" "), {}, taken({ type: "togglePlayback" })],
    ["Space on a button plays rather than clicking it", press(" ", { target: ON_BUTTON }), {}, taken({ type: "togglePlayback" })],
    ["a held Space is kept from the page and toggles once", held(" "), {}, taken(null)],
    ["P turns the pencil on", press("p"), {}, taken({ type: "togglePencil" })],
    ["P turns the pencil off", press("p"), withPencil, taken({ type: "togglePencil" })],
    ["a held P toggles once", held("p"), {}, taken(null)],
    ["P typed in a text field is typed", press("p", { target: IN_TEXT }), {}, LEFT_ALONE],
    ["P typed at a menu is the menu's", press("p", { target: ON_MENU }), {}, LEFT_ALONE],
    ["⌘P is not the pencil", cmd("p"), {}, LEFT_ALONE],
    ["⇧P is not the pencil", press("P", { shiftKey: true }), {}, LEFT_ALONE],
    ["⌥P is not the pencil", press("p", { altKey: true }), {}, LEFT_ALONE],
    ["⌃P is not the pencil", press("p", { ctrlKey: true }), {}, LEFT_ALONE],
    ["Escape turns the pencil off", press("Escape"), withPencil, taken({ type: "pencilOff" })],
    ["C turns the cycle off or on", press("c"), {}, taken({ type: "toggleCycle" })],
    ["C with notes selected still turns the cycle off or on", press("c"), withNotes, taken({ type: "toggleCycle" })],
    ["a held C toggles once", held("c"), {}, taken(null)],
    ["C with a section selected loops that section", press("c"), { sectionSelected: true }, taken({ type: "loopSection" })],
    ["a held C with a section selected loops it once", held("c"), { sectionSelected: true }, taken(null)],
    ["⇧C with a section selected is not the cycle", press("c", { shiftKey: true }), { sectionSelected: true }, LEFT_ALONE],
    ["C typed in a text field is typed", press("c", { target: IN_TEXT }), {}, LEFT_ALONE],
    ["C typed at a menu is the menu's", press("c", { target: ON_MENU }), {}, LEFT_ALONE],
    ["⌘C with notes selected copies, and is not the cycle", cmd("c"), withNotes, taken({ type: "copy" })],
    ["⌘C with nothing selected is the browser's, not the cycle", cmd("c"), {}, LEFT_ALONE],
    ["⇧C is not the cycle", press("C", { shiftKey: true }), {}, LEFT_ALONE],
    ["⌥C is not the cycle", press("c", { altKey: true }), {}, LEFT_ALONE],
    ["⌃C is not the cycle", press("c", { ctrlKey: true }), {}, LEFT_ALONE],
    ["K turns the metronome on or off", press("k"), {}, taken({ type: "toggleMetronome" })],
    ["K with notes selected still turns the metronome on or off", press("k"), withNotes, taken({ type: "toggleMetronome" })],
    ["a held K toggles once", held("k"), {}, taken(null)],
    ["K typed in a text field is typed", press("k", { target: IN_TEXT }), {}, LEFT_ALONE],
    ["K typed at a menu is the menu's", press("k", { target: ON_MENU }), {}, LEFT_ALONE],
    ["⌘K goes to the chat, and is not the metronome", cmd("k"), {}, taken({ type: "focusChat" })],
    ["⇧K is not the metronome", press("K", { shiftKey: true }), {}, LEFT_ALONE],
    ["⌥K is not the metronome", press("k", { altKey: true }), {}, LEFT_ALONE],
    ["⌃K is not the metronome", press("k", { ctrlKey: true }), {}, LEFT_ALONE],
    ["R records", press("r"), {}, taken({ type: "record" })],
    ["R while recording does nothing", press("r"), { recording: true }, taken(null)],
    ["a held R records once", held("r"), {}, taken(null)],
    ["R typed in a text field is typed", press("r", { target: IN_TEXT }), {}, LEFT_ALONE],
    ["⌘R does not record", cmd("r"), {}, LEFT_ALONE],
    ["⇧R does not record", press("R", { shiftKey: true }), {}, LEFT_ALONE],
    ["Escape turns the pencil off before rejecting an open proposal", press("Escape"), { ...withPencil, ...withProposal }, taken({ type: "pencilOff" })],
    ["Escape turns the pencil off before letting the selection go", press("Escape"), { ...withPencil, ...withNotes }, taken({ type: "pencilOff" })],
    ["Escape cancels the unsaved prompt before turning the pencil off", press("Escape"), { ...withPencil, leaving: true }, passedOn({ type: "cancelLeaving" })],
    ["Escape in a text field leaves the pencil on", press("Escape", { target: IN_TEXT }), withPencil, LEFT_ALONE],
    ["Escape lets a selected clip go, leaving the key to the page", press("Escape"), withClip, passedOn({ type: "clearSelection" })],
    ["Escape rejects an open proposal before letting a clip go", press("Escape"), { ...withClip, ...withProposal }, taken({ type: "rejectProposal" })],
    ["Escape turns the pencil off before letting a clip go", press("Escape"), { ...withClip, ...withPencil }, taken({ type: "pencilOff" })],
    ["⌘V still pastes copied notes with a clip selected", cmd("v"), { ...withClip, clipboard: "notes" }, taken({ type: "paste" })],
    ["⌘C copies a selected clip", cmd("c"), withClip, taken({ type: "copyClip" })],
    ["⌘C held down copies the clip once", cmd("c", { repeat: true }), withClip, taken(null)],
    ["⌘C with a clip selected copies text selected on the page", cmd("c"), { ...withClip, textSelectedOnPage: true }, LEFT_ALONE],
    ["⇧⌘C is not a clip's copy", cmd("c", { shiftKey: true }), withClip, LEFT_ALONE],
    ["⌘C with notes selected copies the notes", cmd("c"), withNotes, taken({ type: "copy" })],
    ["⌘V pastes a copied clip", cmd("v"), { clipboard: "clip" }, taken({ type: "pasteClip" })],
    ["⌘V pastes a copied clip with a clip selected", cmd("v"), { ...withClip, clipboard: "clip" }, taken({ type: "pasteClip" })],
    ["⌘V pastes a copied clip with notes selected", cmd("v"), { ...withNotes, clipboard: "clip" }, taken({ type: "pasteClip" })],
    ["⌘V pastes a copied clip with a proposal open, leaving the asking to the gate", cmd("v"), { ...withProposal, clipboard: "clip" }, taken({ type: "pasteClip" })],
    ["a held ⌘V pastes a clip once", cmd("v", { repeat: true }), { clipboard: "clip" }, taken(null)],
    ["⌘V pastes copied notes with notes selected", cmd("v"), { ...withNotes, clipboard: "notes" }, taken({ type: "paste" })],
    ["Enter still accepts an open proposal with a clip selected", press("Enter"), { ...withClip, ...withProposal }, taken({ type: "acceptProposal" })],
    ["Space still plays with a clip selected", press(" "), withClip, taken({ type: "togglePlayback" })],
    ["⌘T splits a selected clip", cmd("t"), withClip, taken({ type: "splitClip" })],
    ["⌘T splits a selected clip with a proposal open, leaving the asking to the gate", cmd("t"), { ...withClip, ...withProposal }, taken({ type: "splitClip" })],
    ["⌘T held down splits once", held("t", { metaKey: true }), withClip, taken(null)],
    ["⌘T with notes selected is left to the page", cmd("t"), withNotes, LEFT_ALONE],
    ["⌘T with nothing selected is left to the page", cmd("t"), {}, LEFT_ALONE],
    ["⇧⌘T is not a split", cmd("t", { shiftKey: true }), withClip, LEFT_ALONE],
    ["⌘D duplicates a selected clip", cmd("d"), withClip, taken({ type: "duplicateClip" })],
    ["⌘D duplicates a selected clip with a proposal open, leaving the asking to the gate", cmd("d"), { ...withClip, ...withProposal }, taken({ type: "duplicateClip" })],
    ["⌘D held down duplicates the clip once", cmd("d", { repeat: true }), withClip, taken(null)],
    ["⌥⌘D is not a clip duplicate", cmd("d", { altKey: true }), withClip, LEFT_ALONE],
    ["⌘D with notes selected duplicates the notes", cmd("d"), withNotes, taken({ type: "duplicate" })],
    ["Delete deletes a selected clip", press("Delete"), withClip, taken({ type: "deleteClip" })],
    ["Backspace deletes a selected clip", press("Backspace"), withClip, taken({ type: "deleteClip" })],
    ["Delete deletes a selected clip with a proposal open, leaving the asking to the gate", press("Delete"), { ...withClip, ...withProposal }, taken({ type: "deleteClip" })],
    ["Delete held down deletes the clip once", held("Delete"), withClip, taken(null)],
    ["→ nudges a selected clip a bar later", press("ArrowRight"), withClip, taken({ type: "nudgeClip", way: 1 })],
    ["← nudges a selected clip a bar earlier", press("ArrowLeft"), withClip, taken({ type: "nudgeClip", way: -1 })],
    ["→ held down keeps nudging the clip", held("ArrowRight"), withClip, taken({ type: "nudgeClip", way: 1 })],
    ["→ nudges a selected clip with a proposal open, leaving the asking to the gate", press("ArrowRight"), { ...withClip, ...withProposal }, taken({ type: "nudgeClip", way: 1 })],
    ["→ with notes selected moves the notes a grid step", press("ArrowRight"), withNotes, taken({ type: "moveNotes", deltaTicks: GRID, deltaPitch: 0 })],
    ["← with notes selected moves the notes a grid step", press("ArrowLeft"), withNotes, taken({ type: "moveNotes", deltaTicks: -GRID, deltaPitch: 0 })],
    ["Delete with notes selected deletes the notes", press("Delete"), withNotes, taken({ type: "deleteNotes" })],
    ["⌘Delete is not a clip's delete", cmd("Delete"), withClip, LEFT_ALONE],
    ["any other key is left alone", press("w"), withNotes, LEFT_ALONE],
  ];

  it.each(rows)("%s", (_name, key, state, expected) => {
    expect(outcome(key, state)).toEqual(expected);
  });
});

describe("the keys with a clip selected that do not act on a clip", () => {
  const keysOnASelection = [
    press("ArrowUp"),
    press("ArrowDown"),
    press("ArrowRight", { shiftKey: true }),
    press("ArrowLeft", { altKey: true }),
    cmd("ArrowRight"),
    press("ArrowLeft", { target: ON_MENU }),
    press("ArrowUp", { shiftKey: true }),
    press("ArrowDown", { altKey: true }),
    press("q"),
    cmd("x"),
    cmd("v"),
  ];

  it.each(keysOnASelection.map((key) => [`${key.metaKey ? "⌘" : ""}${key.key}`, key] as const))(
    "%s does what it does with nothing selected",
    (_name, key) => {
      const copiedSome: Partial<KeyState> = { clipboard: "notes" };
      expect(outcome(key, { ...withClip, ...copiedSome })).toEqual(outcome(key, copiedSome));
    },
  );
});

describe("how far an arrow moves the selected notes", () => {
  it.each([
    ["ArrowUp", false, { deltaTicks: 0, deltaPitch: 1 }],
    ["ArrowUp", true, { deltaTicks: 0, deltaPitch: 12 }],
    ["ArrowDown", false, { deltaTicks: 0, deltaPitch: -1 }],
    ["ArrowRight", false, { deltaTicks: GRID, deltaPitch: 0 }],
    ["ArrowLeft", false, { deltaTicks: -GRID, deltaPitch: 0 }],
    ["ArrowLeft", true, null],
    ["Enter", false, null],
    ["ArrowDown", true, { deltaTicks: 0, deltaPitch: -12 }],
    ["ArrowRight", true, null],
    ["Enter", true, null],
  ] as const)("%s with Shift %s", (key, shift, expected) => {
    expect(arrowMove(key, shift, GRID)).toEqual(expected);
  });
});

describe("running a key's action", () => {
  it("calls the handler named by the action, with the action", () => {
    const ran: KeyAction[] = [];
    const record = (action: KeyAction) => void ran.push(action);
    const handlers = new Proxy({} as KeyHandlers, { get: () => record });
    runKeyAction(handlers, { type: "save", saveAs: true });
    expect(ran).toEqual([{ type: "save", saveAs: true }]);
  });
});

describe("the toolbar's keys", () => {
  const pressOf = (key: string) => (key === "Space" ? press(" ") : press(key.toLowerCase()));

  it.each(Object.entries(TOOLBAR_KEYS))("%s is answered by its toolbar key, %s", (type, key) => {
    expect(outcome(pressOf(key)).action?.type).toBe(type);
  });
});

describe("the strip's keys", () => {
  const optionCommand = (digit: number, extra: Partial<KeyPress> = {}) => press("¡", { code: `Digit${digit}`, metaKey: true, altKey: true, ...extra });

  it.each([
    [1, "chat"],
    [2, "lyrics"],
    [3, "lens"],
    [4, "teachSounds"],
  ] as const)("⌥⌘%s chooses %s, also from the chat's box and with notes chosen", (digit, id) => {
    expect(outcome(optionCommand(digit))).toEqual(taken({ type: "stripEntry", id }));
    expect(outcome(optionCommand(digit, { target: IN_TEXT }))).toEqual(taken({ type: "stripEntry", id }));
    expect(outcome(optionCommand(digit), withNotes)).toEqual(taken({ type: "stripEntry", id }));
  });

  it("does nothing on a held key, and leaves ⌘1, ⌥1, ⌥⌘5 and ⇧⌥⌘1 alone", () => {
    expect(outcome(optionCommand(1, { repeat: true }))).toEqual(taken(null));
    expect(outcome(press("1", { code: "Digit1", metaKey: true })).action).toBeNull();
    expect(outcome(press("¡", { code: "Digit1", altKey: true })).action).toBeNull();
    expect(outcome(optionCommand(5)).action).toBeNull();
    expect(outcome(optionCommand(1, { shiftKey: true })).action).toBeNull();
  });

  it("is not heard while Settings or another box owns the keys", () => {
    expect(outcome(optionCommand(2), { inASheet: true }).action).toBeNull();
    expect(outcome(optionCommand(2), { creating: true }).action).toBeNull();
    expect(outcome(optionCommand(2), askingToDiscard).action).toBeNull();
    expect(outcome(optionCommand(2), { dialogUp: true }).action).toBeNull();
  });
});
