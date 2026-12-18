import type { EditCommand } from "./bridge";

export const NOTE_NOT_ADDED = "Could not add the note";
export const NOTES_NOT_MOVED = "Could not move the notes";

const WORDS: Partial<Record<EditCommand["type"], string>> = {
  addNote: NOTE_NOT_ADDED,
  moveNotes: NOTES_NOT_MOVED,
  resizeNotes: "Could not resize the notes",
  deleteNotes: "Could not delete the notes",
  quantiseNotes: "Could not quantise the notes",
  setVelocities: "Could not change the velocity",
  setLyrics: "Could not change the lyric",
  setCycling: "Could not switch the cycle",
};

export const refusedWords = (command: EditCommand): string => WORDS[command.type] ?? "Could not make the change";
