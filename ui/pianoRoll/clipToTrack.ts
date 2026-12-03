import { AUDIO, type ClipView, type DuplicateClip, type MoveClip, type TrackId, type TrackView } from "../bridge";

export type TrackChoice = Pick<TrackView, "id" | "name">;

const playsNotes = (track: Pick<TrackView, "sound">) => track.sound !== AUDIO;

export function tracksToSendTo(tracks: readonly Pick<TrackView, "id" | "name" | "sound">[], from: TrackId | null): TrackChoice[] {
  return tracks.filter((track) => track.id !== from && playsNotes(track)).map(({ id, name }) => ({ id, name }));
}

export function movedToTrack(clip: Pick<ClipView, "id" | "startTick">, track: TrackId): MoveClip {
  return { type: "moveClip", clipId: clip.id, startTick: clip.startTick, toTrackId: track };
}

export function copiedToTrack(clip: Pick<ClipView, "id" | "startTick">, track: TrackId): DuplicateClip {
  return { type: "duplicateClip", clipId: clip.id, startTick: clip.startTick, toTrackId: track };
}
