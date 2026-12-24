import { noteKey, type NoteRef, type PlaceRef, type PlaceStress, type TrackId } from "../../bridge";
import { isKnown, stressesOfDigits, type StressAnswer, type WordStress } from "./port";

export const YOUR_MARK_HERE = "your mark at this place";

export const NO_PLACE_STRESSES: readonly PlaceStress[] = [];

export type PlacesMarked = ReadonlyMap<string, PlaceStress>;

export const NO_PLACES_MARKED: PlacesMarked = new Map();

export const placeOf = (trackId: TrackId, { clipId, noteId }: NoteRef): PlaceRef => ({ trackId, clipId, noteId });

export const isSamePlace = (a: PlaceRef, b: PlaceRef): boolean => a.trackId === b.trackId && a.clipId === b.clipId && a.noteId === b.noteId;

export const placesOn = (marks: readonly PlaceStress[], trackId: TrackId, language: string): PlacesMarked =>
  new Map(marks.filter((mark) => mark.trackId === trackId && mark.language === language).map((mark) => [noteKey(mark), mark]));

export const isYourMarkHere = (answer: StressAnswer | undefined): answer is WordStress => isKnown(answer) && answer.source === YOUR_MARK_HERE;

export function answerAt(places: PlacesMarked, firstNote: NoteRef, word: string): StressAnswer | undefined {
  const mark = places.get(noteKey(firstNote));
  return mark?.word === word ? stressesOfDigits(YOUR_MARK_HERE, mark.stresses) : undefined;
}

const placeOrder = (a: PlaceStress, b: PlaceStress) => a.trackId - b.trackId || a.clipId - b.clipId || a.noteId - b.noteId;

export const placesKey = (marks: readonly PlaceStress[]): string =>
  JSON.stringify([...marks].sort(placeOrder).map(({ trackId, clipId, noteId, language, word, stresses }) => [trackId, clipId, noteId, language, word, stresses]));
