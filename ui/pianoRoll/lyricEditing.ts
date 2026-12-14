import type { EditCommand, NoteView } from "../bridge";

export const MAX_LYRIC_BYTES = 31;

export type LyricWay = "next" | "previous";

const inSingingOrder = (a: NoteView, b: NoteView) => a.startTick - b.startTick || b.pitch - a.pitch;

const sameNote = (a: NoteView, b: NoteView) => a.clipId === b.clipId && a.noteId === b.noteId;

export function neighbourNote(notes: readonly NoteView[], from: NoteView, way: LyricWay): NoteView | null {
  const sung = [...notes].sort(inSingingOrder);
  const at = sung.findIndex((each) => sameNote(each, from));
  return sung[way === "next" ? at + 1 : at - 1] ?? null;
}

export const firstInTime = (notes: readonly NoteView[]): NoteView | null => [...notes].sort(inSingingOrder)[0] ?? null;

const CONTROL_CHARACTERS = /\p{Cc}/gu;
const encoder = new TextEncoder();

export function withinLyricBytes(text: string): string {
  let kept = "";
  for (const character of text.replace(CONTROL_CHARACTERS, "")) {
    if (encoder.encode(kept + character).length > MAX_LYRIC_BYTES) break;
    kept += character;
  }
  return kept;
}

export function lyricChange(note: NoteView, typed: string): EditCommand | null {
  const lyric = typed.trim();
  if (lyric === note.lyric) return null;
  return { type: "setLyrics", notes: [{ clipId: note.clipId, noteId: note.noteId, lyric }] };
}
