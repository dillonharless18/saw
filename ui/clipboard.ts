import type { ClipId } from "./bridge";
import type { CopiedNote } from "./pianoRoll/editing";

export type Clipboard = { holds: "nothing" } | { holds: "notes"; notes: readonly CopiedNote[] } | { holds: "clip"; clipId: ClipId };

export type ClipboardHolds = Clipboard["holds"];

export const EMPTY_CLIPBOARD: Clipboard = { holds: "nothing" };

export const notesCopied = (notes: readonly CopiedNote[]): Clipboard => ({ holds: "notes", notes });

export const clipCopied = (clipId: ClipId): Clipboard => ({ holds: "clip", clipId });

export const notesOn = (clipboard: Clipboard): readonly CopiedNote[] => (clipboard.holds === "notes" ? clipboard.notes : []);

export const forAnotherProject = (clipboard: Clipboard): Clipboard => (clipboard.holds === "clip" ? EMPTY_CLIPBOARD : clipboard);
