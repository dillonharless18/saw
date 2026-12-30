import type { EditCommand } from "./bridge";

export const NOTE_NOT_ADDED = "Could not add the note";
export const NOTES_NOT_MOVED = "Could not move the notes";
const NOT_CHANGED = "Could not make the change";

const WORDS: Partial<Record<EditCommand["type"], string>> = {
  addNote: NOTE_NOT_ADDED,
  moveNotes: NOTES_NOT_MOVED,
  resizeNotes: "Could not resize the notes",
  deleteNotes: "Could not delete the notes",
  quantiseNotes: "Could not quantise the notes",
  snapNoteEnds: "Could not snap the lengths",
  swingNotes: "Could not swing the notes",
  setVelocities: "Could not change the velocity",
  setLyrics: "Could not change the lyric",
  setCycling: "Could not switch the cycle",
  setCycle: "Could not set the cycle",
  setKey: "Could not change the key",
  setLength: "Could not change the project's length",
  setTempo: "Could not change the tempo",
  setTimeSignature: "Could not change the time signature",
  editCurve: "Could not change the automation",
};

export const refusedWords = (command: EditCommand): string => WORDS[command.type] ?? NOT_CHANGED;

export const ANY_REFUSED_EDIT: readonly string[] = [...Object.values(WORDS), NOT_CHANGED];
