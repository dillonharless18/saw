import { AUDIO, type ProjectView, type Sound, type TrackId, type TrackSetting, type TrackView } from "./bridge";
import { ON_OTHERS_WORDS, OTHERS_HERE_WORDS, withOverruledNote } from "./notesBehindWords";

export interface MenuSound {
  id: Sound;
  name: string;
}

export interface MenuCheck {
  words: string;
  ticked: boolean;
  enabled: boolean;
}

export interface TrackMenuLook {
  sounds: MenuSound[];
  busSelected: boolean;
  duplicate: boolean;
  delete: boolean;
  shownOnOthers: MenuCheck;
  showsOthers: MenuCheck;
}

export type TrackMenuChoice =
  | { type: "newTrack"; sound: Sound }
  | { type: "newBus" }
  | { type: "busSelected" }
  | { type: "duplicate" }
  | { type: "delete" }
  | { type: "shownOnOthers" }
  | { type: "showsOthers" };

export type TrackMenuAction =
  | { type: "addTrack"; sound: Sound }
  | { type: "newBus"; trackIds: readonly TrackId[] }
  | { type: "duplicateTrack"; trackId: TrackId }
  | { type: "deleteTrack"; trackId: TrackId }
  | { type: "trackSetting"; trackId: TrackId; setting: TrackSetting };

const AUDIO_TRACK: MenuSound = { id: AUDIO, name: "Audio" };

export const soundsToAdd = (sounds: readonly MenuSound[]): MenuSound[] => [...sounds.map(({ id, name }) => ({ id, name })), AUDIO_TRACK];

const selectedOf = (whole: ProjectView | null, shownTrack: TrackId | null): TrackView | null =>
  whole?.tracks.find((track) => track.id === shownTrack) ?? null;

const hasSeveral = (whole: ProjectView | null) => (whole?.tracks.length ?? 0) > 1;

const mayChangeAmongOthers = (selected: TrackView | null, whole: ProjectView | null) => selected !== null && hasSeveral(whole);

type Switch = "shownOnOthers" | "showsOthers";

const SWITCH_WORDS: Record<Switch, string> = { shownOnOthers: ON_OTHERS_WORDS, showsOthers: OTHERS_HERE_WORDS };

const checkOf = (which: Switch, selected: TrackView | null, whole: ProjectView | null): MenuCheck => ({
  words: withOverruledNote(SWITCH_WORDS[which], whole?.othersShown === false),
  ticked: selected?.[which] ?? false,
  enabled: mayChangeAmongOthers(selected, whole),
});

export const ticksAsTheTrackHasIt = (choice: TrackMenuChoice) => choice.type === "shownOnOthers" || choice.type === "showsOthers";

export interface TrackFocus {
  readonly whole: ProjectView | null;
  readonly shownTrack: TrackId | null;
  readonly selectedTracks: readonly TrackId[];
}

export function trackMenuLook({ whole, shownTrack, selectedTracks }: TrackFocus): TrackMenuLook {
  const selected = selectedOf(whole, shownTrack);
  return {
    sounds: soundsToAdd(whole?.sounds ?? []),
    busSelected: whole !== null && selectedTracks.length > 0,
    duplicate: selected !== null,
    delete: mayChangeAmongOthers(selected, whole),
    shownOnOthers: checkOf("shownOnOthers", selected, whole),
    showsOthers: checkOf("showsOthers", selected, whole),
  };
}

export function trackMenuAction(choice: TrackMenuChoice, { whole, shownTrack, selectedTracks }: TrackFocus): TrackMenuAction | null {
  if (choice.type === "newTrack") return { type: "addTrack", sound: choice.sound };
  if (choice.type === "newBus") return whole === null ? null : { type: "newBus", trackIds: [] };
  if (choice.type === "busSelected") return whole === null || selectedTracks.length === 0 ? null : { type: "newBus", trackIds: selectedTracks };
  const selected = selectedOf(whole, shownTrack);
  if (selected === null) return null;
  if (choice.type === "duplicate") return { type: "duplicateTrack", trackId: selected.id };
  if (!mayChangeAmongOthers(selected, whole)) return null;
  if (choice.type === "delete") return { type: "deleteTrack", trackId: selected.id };
  return { type: "trackSetting", trackId: selected.id, setting: { type: choice.type, on: !selected[choice.type] } };
}
