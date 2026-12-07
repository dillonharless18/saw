import type { ClipId, ClipView, DuplicateClip, ProjectView, Tick, TrackId } from "../bridge";
import { repeatsOf } from "./clipLoop";
import { barLineAtOrBefore } from "./geometry";

export const duplicateAfter = (clip: Pick<ClipView, "id" | "startTick" | "lengthTicks" | "endTick" | "loopEndTick">): DuplicateClip => ({
  type: "duplicateClip",
  clipId: clip.id,
  startTick: repeatsOf(clip)?.endTick ?? clip.startTick + clip.lengthTicks,
});

export function copyMade(before: readonly ClipView[], after: readonly ClipView[], startTick: Tick): ClipView | undefined {
  const already = new Set(before.map((clip) => clip.id));
  return after.find((clip) => !already.has(clip.id) && clip.startTick === startTick);
}

export const COPIED_IS_GONE = "the clip copied is no longer in the project";
export const PASTED_ON_ITSELF = "it would land on itself; move the playhead to another bar";

export type Paste = DuplicateClip | { type: "refused"; why: string };

const whereIs = (project: Pick<ProjectView, "tracks">, clipId: ClipId) => {
  for (const track of project.tracks) {
    const clip = track.clips.find((each) => each.id === clipId);
    if (clip) return { trackId: track.id, clip };
  }
  return null;
};

export function pasteOf(project: Pick<ProjectView, "tracks" | "ticksPerBar">, clipId: ClipId, playheadTick: Tick, toTrackId: TrackId): Paste {
  const placed = whereIs(project, clipId);
  if (!placed) return { type: "refused", why: COPIED_IS_GONE };
  const startTick = barLineAtOrBefore(playheadTick, project.ticksPerBar);
  if (placed.trackId === toTrackId && placed.clip.startTick === startTick) return { type: "refused", why: PASTED_ON_ITSELF };
  return { type: "duplicateClip", clipId, startTick, toTrackId };
}
