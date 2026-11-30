import { NOTHING_SELECTED, type ClipId, type ClipView, type NoteRef, type Selected } from "./bridge";
import { selectedOnTrack, selectionAfterChange, type ChangeSelection } from "./appView";

const NO_NOTES: NoteRef[] = [];

export const notesIn = (selected: Selected): NoteRef[] => ("notes" in selected ? selected.notes : NO_NOTES);

export const clipIn = (selected: Selected): ClipId | null => ("clip" in selected ? selected.clip : null);

const isShown = (clip: ClipId, clips: readonly ClipView[]) => clips.some((each) => each.id === clip);

export function selectedOnScreen(picked: Selected, trackNotes: readonly NoteRef[] | null, clips: readonly ClipView[]): Selected {
  if ("clip" in picked) return isShown(picked.clip, clips) ? picked : NOTHING_SELECTED;
  return { notes: selectedOnTrack(picked.notes, trackNotes) };
}

export type MusicChange = Omit<ChangeSelection, "current">;

const keepsAClip = ({ made, selectedBeforeUndone }: MusicChange) => made.length === 0 && selectedBeforeUndone === undefined;

export function afterChange(current: Selected, change: MusicChange): Selected {
  if ("clip" in current && keepsAClip(change)) return current;
  return { notes: selectionAfterChange({ ...change, current: notesIn(current) }) };
}
