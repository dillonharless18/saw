import type { Hearing, VelocityNote } from "./bridge";
import type { ClipboardHolds } from "./clipboard";
import type { NudgeWay } from "./pianoRoll/clipMove";
import { louder, VELOCITY_STEP } from "./pianoRoll/editing";
import { entryForCode, type StripEntryId } from "./strip/stripEntries";

export interface KeyTarget {
  textEntry: boolean;
  control: boolean;
  keyedControl: boolean;
}

export interface KeyPress {
  key: string;
  code: string;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  ctrlKey: boolean;
  repeat: boolean;
  target: KeyTarget;
}

export interface OpenProposal {
  hearing: Hearing;
  variations: number;
  stillWriting: boolean;
}

export interface KeyState {
  askingToDiscard: boolean;
  leaving: boolean;
  savingToLeave: boolean;
  creating: boolean;
  inASheet: boolean;
  dialogUp: boolean;
  menuOpen: boolean;
  opening: boolean;
  covered: boolean;
  selected: number;
  notesShown: number;
  chosenNotes: readonly VelocityNote[];
  clipboard: ClipboardHolds;
  proposal: OpenProposal | null;
  onDrumTrack: boolean;
  grid: number;
  textSelectedOnPage: boolean;
  pencil: boolean;
  clipSelected: boolean;
  sectionSelected: boolean;
  recording: boolean;
}

export type KeyAction =
  | { type: "stopClaude" }
  | { type: "keepProposal" }
  | { type: "cancelLeaving" }
  | { type: "closeNewDialog" }
  | { type: "closeSettings" }
  | { type: "cancelQuestion" }
  | { type: "newProject" }
  | { type: "save"; saveAs: boolean }
  | { type: "open" }
  | { type: "focusChat" }
  | { type: "dictate" }
  | { type: "duplicate" }
  | { type: "selectAll" }
  | { type: "copy" }
  | { type: "cut" }
  | { type: "paste" }
  | { type: "copyClip" }
  | { type: "pasteClip" }
  | { type: "acceptProposal" }
  | { type: "rejectProposal" }
  | { type: "moveNotes"; deltaTicks: number; deltaPitch: number }
  | { type: "setVelocities"; notes: VelocityNote[] }
  | { type: "selectVariation"; index: number }
  | { type: "quantise"; stepTicks: number }
  | { type: "snapEnds"; stepTicks: number }
  | { type: "swing" }
  | { type: "drumPattern" }
  | { type: "toggleSoundsInUse" }
  | { type: "editLyric" }
  | { type: "fit" }
  | { type: "hear"; side: Hearing }
  | { type: "deleteNotes" }
  | { type: "splitClip" }
  | { type: "deleteClip" }
  | { type: "duplicateClip" }
  | { type: "nudgeClip"; way: NudgeWay }
  | { type: "undo" }
  | { type: "redo" }
  | { type: "clearSelection" }
  | { type: "togglePencil" }
  | { type: "pencilOff" }
  | { type: "togglePlayback" }
  | { type: "goToStart" }
  | { type: "toggleCycle" }
  | { type: "loopSection" }
  | { type: "toggleMetronome" }
  | { type: "record" }
  | { type: "stripEntry"; id: StripEntryId };

export const TOOLBAR_KEYS = {
  togglePlayback: "Space",
  record: "R",
  toggleCycle: "C",
  toggleMetronome: "K",
  togglePencil: "P",
  fit: "F",
} as const satisfies Partial<Record<KeyAction["type"], string>>;

export type ToolbarCommand = keyof typeof TOOLBAR_KEYS;

export const LYRIC_LETTER = "l";

export const SOUNDS_IN_USE_KEY = "U";

export const withKeyNamed = (words: string, key: string) => `${words} (${key})`;

export const withKey = (words: string, command: ToolbarCommand) => withKeyNamed(words, TOOLBAR_KEYS[command]);

const letterFor = (command: ToolbarCommand) => TOOLBAR_KEYS[command].toLowerCase();

export interface KeyOutcome {
  preventDefault: boolean;
  action: KeyAction | null;
}

export type KeyHandlers = { [T in KeyAction["type"]]: (action: Extract<KeyAction, { type: T }>) => void };

export function runKeyAction(handlers: KeyHandlers, action: KeyAction): void {
  const run = handlers[action.type] as (action: KeyAction) => void;
  run(action);
}

type Rule = (press: KeyPress, state: KeyState) => KeyOutcome | null;

export const LEFT_ALONE: KeyOutcome = { preventDefault: false, action: null };
const NEXT_RULE = null;
const OCTAVE = 12;

const taken = (action: KeyAction | null): KeyOutcome => ({ preventDefault: true, action });
const takenOnce = (press: KeyPress, action: KeyAction): KeyOutcome => taken(press.repeat ? null : action);
const passedOn = (action: KeyAction | null): KeyOutcome => ({ preventDefault: false, action });

const letterOf = (press: KeyPress) => press.key.toLowerCase();
const noModifier = (press: KeyPress) => !press.metaKey && !press.ctrlKey && !press.altKey;
const commandOnly = (press: KeyPress) => press.metaKey && !press.shiftKey && !press.altKey && !press.ctrlKey;
const optionOnly = (press: KeyPress) => press.altKey && !press.metaKey && !press.ctrlKey && !press.shiftKey;
const isPlain = (press: KeyPress) => noModifier(press) && !press.target.keyedControl;
const lettersWhen =
  (guard: (press: KeyPress) => boolean, letters: ReadonlyMap<string, Rule>): Rule =>
  (press, state) =>
    guard(press) ? (letters.get(letterOf(press))?.(press, state) ?? NEXT_RULE) : NEXT_RULE;
const otherSide = (hearing: Hearing): Hearing => (hearing === "proposal" ? "original" : "proposal");

const PITCH_ARROWS = new Map([
  ["ArrowUp", 1],
  ["ArrowDown", -1],
]);
const TIME_ARROWS = new Map<string, NudgeWay>([
  ["ArrowRight", 1],
  ["ArrowLeft", -1],
]);

export function arrowMove(key: string, shift: boolean, gridTicks: number): { deltaTicks: number; deltaPitch: number } | null {
  const pitchWay = PITCH_ARROWS.get(key);
  if (pitchWay !== undefined) return { deltaTicks: 0, deltaPitch: pitchWay * (shift ? OCTAVE : 1) };
  const timeWay = TIME_ARROWS.get(key);
  if (timeWay === undefined || shift) return null;
  return { deltaTicks: timeWay * gridTicks, deltaPitch: 0 };
}

const stopClaude: Rule = (press) => (press.metaKey && press.key === "." ? taken({ type: "stopClaude" }) : NEXT_RULE);

const discardPromptOwnsKeys: Rule = (press, state) => {
  if (!state.askingToDiscard) return NEXT_RULE;
  return press.key === "Enter" || press.key === "Escape" ? taken({ type: "keepProposal" }) : passedOn(null);
};

const unsavedPromptOwnsKeys: Rule = (press, state) => {
  if (!state.leaving) return NEXT_RULE;
  return passedOn(press.key === "Escape" && !state.savingToLeave ? { type: "cancelLeaving" } : null);
};

const coverOwnsKeys: Rule = (press, state) => (state.covered ? (unsavedPromptOwnsKeys(press, state) ?? passedOn(null)) : NEXT_RULE);

const newDialogOwnsKeys: Rule = (press, state) => {
  if (!state.creating) return NEXT_RULE;
  return passedOn(press.key === "Escape" && !state.opening ? { type: "closeNewDialog" } : null);
};

const sheetsOwnKeys: Rule = (press, state) => {
  if (!state.inASheet) return NEXT_RULE;
  return passedOn(press.key === "Escape" ? { type: "closeSettings" } : null);
};

const anyOtherDialogOwnsKeys: Rule = (press, state) => {
  if (!state.dialogUp) return NEXT_RULE;
  return passedOn(press.key === "Escape" ? { type: "cancelQuestion" } : null);
};

const aMenuOwnsKeys: Rule = (_press, state) => (state.menuOpen ? LEFT_ALONE : NEXT_RULE);

const PROJECT_FILE_LETTERS = new Map<string, Rule>([
  ["n", (press) => (press.shiftKey ? NEXT_RULE : takenOnce(press, { type: "newProject" }))],
  ["s", (press) => takenOnce(press, { type: "save", saveAs: press.shiftKey })],
  ["o", (press) => (press.shiftKey ? NEXT_RULE : takenOnce(press, { type: "open" }))],
]);

const projectFiles = lettersWhen((press) => press.metaKey, PROJECT_FILE_LETTERS);

const toChat: Rule = (press) => {
  const commandK = press.metaKey && letterOf(press) === "k";
  const slashOutsideText = press.key === "/" && noModifier(press) && !press.target.textEntry;
  return commandK || slashOutsideText ? taken({ type: "focusChat" }) : NEXT_RULE;
};

const optionCommandOnly = (press: KeyPress) => press.metaKey && press.altKey && !press.shiftKey && !press.ctrlKey;

const stripEntryKeys: Rule = (press) => {
  const entry = optionCommandOnly(press) ? entryForCode(press.code) : null;
  return entry ? takenOnce(press, { type: "stripEntry", id: entry.id }) : NEXT_RULE;
};

export const DICTATION_KEY_NAME = "⇧⌘D";

const commandShiftOnly = (press: KeyPress) => press.metaKey && press.shiftKey && !press.altKey && !press.ctrlKey;

const DICTATION_LETTERS = new Map<string, Rule>([["d", (press) => takenOnce(press, { type: "dictate" })]]);

const dictate = lettersWhen(commandShiftOnly, DICTATION_LETTERS);

const typingKeepsTheRest: Rule = (press) => (press.target.textEntry ? LEFT_ALONE : NEXT_RULE);

const notesSelected = (state: KeyState) => state.selected > 0;

const notesToActOn = (state: KeyState) => notesSelected(state) || state.notesShown > 0;

const copyOrCutNotes =
  (type: "copy" | "cut"): Rule =>
  (press, state) =>
    !notesSelected(state) || state.textSelectedOnPage ? LEFT_ALONE : takenOnce(press, { type });

const PASTES: Record<ClipboardHolds, KeyAction | null> = {
  nothing: null,
  notes: { type: "paste" },
  clip: { type: "pasteClip" },
};

const pasteWhatIsHeld = (press: KeyPress, held: ClipboardHolds): KeyOutcome => {
  const paste = PASTES[held];
  return paste ? takenOnce(press, paste) : LEFT_ALONE;
};

const NOTE_COMMAND_LETTERS = new Map<string, Rule>([
  ["d", (press) => takenOnce(press, { type: "duplicate" })],
  ["c", copyOrCutNotes("copy")],
  ["x", copyOrCutNotes("cut")],
  ["v", (press, state) => pasteWhatIsHeld(press, state.clipboard)],
]);

const moveNotes: Rule = (press, state) => {
  const move = isPlain(press) && notesSelected(state) ? arrowMove(press.key, press.shiftKey, state.grid) : null;
  if (!move) return NEXT_RULE;
  const octaveOffThePads = state.onDrumTrack && press.shiftKey && move.deltaPitch !== 0;
  return taken(octaveOffThePads ? null : { type: "moveNotes", ...move });
};

const VELOCITY_KEYS = new Map([
  ["ArrowUp", VELOCITY_STEP],
  ["ArrowDown", -VELOCITY_STEP],
]);

const changeLoudness: Rule = (press, state) => {
  const step = VELOCITY_KEYS.get(press.key);
  const notes = state.chosenNotes;
  const applies = optionOnly(press) && step !== undefined && !press.target.keyedControl && notes.length > 0;
  if (!applies) return NEXT_RULE;
  const velocities = louder(notes, step);
  const anyChanged = velocities.some((velocity, index) => velocity !== notes[index].velocity);
  return taken(anyChanged ? { type: "setVelocities", notes: notes.map((note, index) => ({ ...note, velocity: velocities[index] })) } : null);
};

const quantiseOrSwing: Rule = (press, state) => {
  if (press.shiftKey) return notesSelected(state) ? takenOnce(press, { type: "swing" }) : NEXT_RULE;
  return notesToActOn(state) ? takenOnce(press, { type: "quantise", stepTicks: state.grid }) : NEXT_RULE;
};

const NOTE_PLAIN_LETTERS = new Map<string, Rule>([
  ["q", quantiseOrSwing],
  ["b", (press, state) => (state.onDrumTrack ? takenOnce(press, { type: "drumPattern" }) : NEXT_RULE)],
  [SOUNDS_IN_USE_KEY.toLowerCase(), (press, state) => (state.onDrumTrack ? takenOnce(press, { type: "toggleSoundsInUse" }) : NEXT_RULE)],
  [LYRIC_LETTER, (press, state) => (notesSelected(state) && !state.onDrumTrack ? takenOnce(press, { type: "editLyric" }) : NEXT_RULE)],
]);

const snapLengths: Rule = (press, state) => {
  const applies = optionOnly(press) && press.code === "KeyQ" && !press.target.keyedControl && !state.onDrumTrack && notesToActOn(state);
  return applies ? takenOnce(press, { type: "snapEnds", stepTicks: state.grid }) : NEXT_RULE;
};

const isDeleteKey = (key: string) => key === "Delete" || key === "Backspace";

const deleteNotes: Rule = (press, state) => {
  if (!isDeleteKey(press.key)) return NEXT_RULE;
  return notesSelected(state) ? taken({ type: "deleteNotes" }) : LEFT_ALONE;
};

const NOTE_KEYS: readonly Rule[] = [
  lettersWhen(commandOnly, NOTE_COMMAND_LETTERS),
  moveNotes,
  changeLoudness,
  snapLengths,
  lettersWhen(isPlain, NOTE_PLAIN_LETTERS),
  deleteNotes,
];

type SelectionKind = "notes" | "clip";

const AS_WITH_NOTHING_SELECTED: readonly Rule[] = NOTE_KEYS;

const CLIP_COMMAND_LETTERS = new Map<string, Rule>([
  ["t", (press) => takenOnce(press, { type: "splitClip" })],
  ["d", (press) => takenOnce(press, { type: "duplicateClip" })],
  ["c", (press, state) => (state.textSelectedOnPage ? LEFT_ALONE : takenOnce(press, { type: "copyClip" }))],
]);

const deleteClip: Rule = (press) => (isDeleteKey(press.key) && noModifier(press) ? takenOnce(press, { type: "deleteClip" }) : NEXT_RULE);

const nudgeClip: Rule = (press) => {
  const way = isPlain(press) && !press.shiftKey ? TIME_ARROWS.get(press.key) : undefined;
  return way === undefined ? NEXT_RULE : taken({ type: "nudgeClip", way });
};

const CLIP_KEYS: readonly Rule[] = [
  lettersWhen(commandOnly, CLIP_COMMAND_LETTERS),
  deleteClip,
  nudgeClip,
  ...AS_WITH_NOTHING_SELECTED,
];

const KEYS_FOR_SELECTION: Record<SelectionKind, readonly Rule[]> = {
  notes: NOTE_KEYS,
  clip: CLIP_KEYS,
};

const whatIsSelected = (state: KeyState): SelectionKind => (state.clipSelected ? "clip" : "notes");

const firstOutcome = (rules: readonly Rule[], press: KeyPress, state: KeyState): KeyOutcome | null => {
  for (const rule of rules) {
    const outcome = rule(press, state);
    if (outcome !== NEXT_RULE) return outcome;
  }
  return NEXT_RULE;
};

const actOnSelection: Rule = (press, state) => firstOutcome(KEYS_FOR_SELECTION[whatIsSelected(state)], press, state);

const APP_COMMAND_LETTERS = new Map<string, Rule>([["a", () => taken({ type: "selectAll" })]]);

const escapePutsThePencilDown: Rule = (press, state) =>
  state.pencil && press.key === "Escape" ? taken({ type: "pencilOff" }) : NEXT_RULE;

const answerProposal: Rule = (press, state) => {
  if (!state.proposal) return NEXT_RULE;
  if (press.key === "Enter" && !press.repeat && !press.target.control) return taken(state.proposal.stillWriting ? null : { type: "acceptProposal" });
  if (press.key === "Escape") return takenOnce(press, { type: "rejectProposal" });
  return NEXT_RULE;
};

const variationChoices = (proposal: OpenProposal | null) => (proposal && proposal.variations > 1 ? proposal.variations : 0);

const pickVariation: Rule = (press, state) => {
  const index = /^[1-9]$/.test(press.key) ? Number(press.key) - 1 : -1;
  if (!isPlain(press) || index < 0 || index >= variationChoices(state.proposal)) return NEXT_RULE;
  return takenOnce(press, { type: "selectVariation", index });
};

const APP_PLAIN_LETTERS = new Map<string, Rule>([
  [letterFor("fit"), (press) => takenOnce(press, { type: "fit" })],
  ["a", (press, state) => (state.proposal ? takenOnce(press, { type: "hear", side: otherSide(state.proposal.hearing) }) : NEXT_RULE)],
  [letterFor("togglePencil"), (press) => (press.shiftKey ? NEXT_RULE : takenOnce(press, { type: "togglePencil" }))],
  [letterFor("toggleCycle"), (press, state) => (press.shiftKey ? NEXT_RULE : takenOnce(press, { type: state.sectionSelected ? "loopSection" : "toggleCycle" }))],
  [letterFor("toggleMetronome"), (press) => (press.shiftKey ? NEXT_RULE : takenOnce(press, { type: "toggleMetronome" }))],
  [letterFor("record"), (press, state) => (press.shiftKey ? NEXT_RULE : state.recording ? taken(null) : takenOnce(press, { type: "record" }))],
]);

const undoRedo: Rule = (press) =>
  press.metaKey && letterOf(press) === "z" ? taken({ type: press.shiftKey ? "redo" : "undo" }) : NEXT_RULE;

const escapeLetsGo: Rule = (press) => (press.key === "Escape" ? passedOn({ type: "clearSelection" }) : NEXT_RULE);

const spacePlays: Rule = (press) => (press.code === TOOLBAR_KEYS.togglePlayback ? takenOnce(press, { type: "togglePlayback" }) : NEXT_RULE);

const bareEnter = (press: KeyPress) => press.key === "Enter" && noModifier(press) && !press.shiftKey && !press.target.control;

const enterGoesToStart: Rule = (press, state) =>
  bareEnter(press) && !state.proposal ? takenOnce(press, { type: "goToStart" }) : NEXT_RULE;

const RULES_IN_ORDER: readonly Rule[] = [
  coverOwnsKeys,
  stopClaude,
  discardPromptOwnsKeys,
  unsavedPromptOwnsKeys,
  newDialogOwnsKeys,
  sheetsOwnKeys,
  anyOtherDialogOwnsKeys,
  aMenuOwnsKeys,
  projectFiles,
  toChat,
  stripEntryKeys,
  dictate,
  typingKeepsTheRest,
  escapePutsThePencilDown,
  answerProposal,
  actOnSelection,
  lettersWhen(commandOnly, APP_COMMAND_LETTERS),
  pickVariation,
  lettersWhen(isPlain, APP_PLAIN_LETTERS),
  undoRedo,
  escapeLetsGo,
  spacePlays,
  enterGoesToStart,
];

export function keyOutcome(press: KeyPress, state: KeyState): KeyOutcome {
  return firstOutcome(RULES_IN_ORDER, press, state) ?? LEFT_ALONE;
}
