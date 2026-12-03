import type { ClipId, ClipView, DuplicateClip, Tick, TrackId } from "../bridge";

export const duplicateAfter = (clip: Pick<ClipView, "id" | "startTick" | "lengthTicks">): DuplicateClip => ({
  type: "duplicateClip",
  clipId: clip.id,
  startTick: clip.startTick + clip.lengthTicks,
});

export function copyMade(before: readonly ClipView[], after: readonly ClipView[], startTick: Tick): ClipView | undefined {
  const already = new Set(before.map((clip) => clip.id));
  return after.find((clip) => !already.has(clip.id) && clip.startTick === startTick);
}

export const pastedAt = (clipId: ClipId, playheadTick: Tick, ticksPerBar: Tick, toTrackId: TrackId): DuplicateClip => ({
  type: "duplicateClip",
  clipId,
  startTick: Math.floor(playheadTick / ticksPerBar) * ticksPerBar,
  toTrackId,
});
