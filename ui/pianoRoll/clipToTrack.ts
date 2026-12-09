import { AUDIO, type ClipView, type DuplicateClip, type MoveClip, type TrackId, type TrackView } from "../bridge";

export type TrackChoice = Pick<TrackView, "id" | "name">;

const holdsAudio = (track: Pick<TrackView, "sound">) => track.sound === AUDIO;

export function tracksToSendTo(tracks: readonly Pick<TrackView, "id" | "name" | "sound">[], from: TrackId | null): TrackChoice[] {
  const fromAudio = tracks.some((track) => track.id === from && holdsAudio(track));
  const sameKind = (track: Pick<TrackView, "sound">) => holdsAudio(track) === fromAudio;
  return tracks.filter((track) => track.id !== from && sameKind(track)).map(({ id, name }) => ({ id, name }));
}

export function noTrackToSendTo(clip: Pick<ClipView, "kind">): string {
  return clip.kind === "midi" ? "No other track plays notes." : "No other audio track.";
}

export function movedToTrack(clip: Pick<ClipView, "id" | "startTick">, track: TrackId): MoveClip {
  return { type: "moveClip", clipId: clip.id, startTick: clip.startTick, toTrackId: track };
}

export function copiedToTrack(clip: Pick<ClipView, "id" | "startTick">, track: TrackId): DuplicateClip {
  return { type: "duplicateClip", clipId: clip.id, startTick: clip.startTick, toTrackId: track };
}
