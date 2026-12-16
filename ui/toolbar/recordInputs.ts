import { isAudioTrack, type ProjectView, type TrackId } from "../bridge";
import { trackOf } from "../tracks";
import type { ToolbarItem } from "./toolbarItems";

export const takesARecordInput = (whole: ProjectView, shownTrack: TrackId | null) => {
  const showing = trackOf(whole, shownTrack);
  return showing !== undefined && !isAudioTrack(showing);
};

export const recordsVoice = (whole: ProjectView, shownTrack: TrackId | null) => whole.recordInput === "voice" && takesARecordInput(whole, shownTrack);

export const snapsAHumToTheKey = (whole: ProjectView, onDrumTrack: boolean) => whole.recordInput === "voice" && !onDrumTrack;

export const inputZoneHasControls = (whole: ProjectView, shownTrack: TrackId | null, onDrumTrack: boolean, onToolbar: (item: ToolbarItem) => boolean) =>
  onToolbar("record_snap") ||
  (takesARecordInput(whole, shownTrack) && (onToolbar("record_input") || (onToolbar("key_snap") && snapsAHumToTheKey(whole, onDrumTrack))));

export const countsIn = (whole: ProjectView | null) => whole?.countInOn ?? true;
