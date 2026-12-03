import type { CopiedNote } from "./pianoRoll/editing";

export type Clipboard = { holds: "nothing" } | { holds: "notes"; notes: readonly CopiedNote[] };

export type ClipboardHolds = Clipboard["holds"];

export const EMPTY_CLIPBOARD: Clipboard = { holds: "nothing" };

export const notesCopied = (notes: readonly CopiedNote[]): Clipboard => ({ holds: "notes", notes });

export const notesOn = (clipboard: Clipboard): readonly CopiedNote[] => (clipboard.holds === "notes" ? clipboard.notes : []);
