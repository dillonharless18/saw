import type { ClipId, ClipView, MoveClip, Tick } from "../bridge";
import type { TimeAxis } from "./geometry";

export interface Moving {
  clipId: ClipId;
  startTick: Tick;
}

export type ClipDrop = { kind: "stay" } | { kind: "landsOnAClip" } | { kind: "move"; command: MoveClip };

export function barsTravelled(travelPx: number, axis: TimeAxis, ticksPerBar: Tick): number {
  const ticksPerPx = (axis.endTick - axis.startTick) / axis.width;
  return Math.round((travelPx * ticksPerPx) / ticksPerBar) || 0;
}

const heldWithin = (value: number, lowest: number, highest: number) => Math.min(highest, Math.max(lowest, value));

export function movedStart(clip: Pick<ClipView, "startTick">, bars: number, ticksPerBar: Tick, lengthTicks: Tick): Tick {
  const barsBack = Math.floor(clip.startTick / ticksPerBar);
  const barsAhead = Math.floor((lengthTicks - 1 - clip.startTick) / ticksPerBar);
  return clip.startTick + heldWithin(bars, -barsBack, barsAhead) * ticksPerBar;
}

const movedTo = (clip: ClipView, startTick: Tick): ClipView => ({ ...clip, startTick, endTick: startTick + clip.lengthTicks });

const overlaps = (a: Pick<ClipView, "startTick" | "endTick">, b: Pick<ClipView, "startTick" | "endTick">) =>
  a.startTick < b.endTick && b.startTick < a.endTick;

export function clipDrop(clip: ClipView, startTick: Tick, clips: readonly ClipView[]): ClipDrop {
  if (startTick === clip.startTick) return { kind: "stay" };
  const landed = movedTo(clip, startTick);
  if (clips.some((other) => other.id !== clip.id && overlaps(other, landed))) return { kind: "landsOnAClip" };
  return { kind: "move", command: { type: "moveClip", clipId: clip.id, startTick } };
}

export function clipsWhileMoving(clips: readonly ClipView[], moving: Moving | null): readonly ClipView[] {
  if (!moving) return clips;
  return clips.map((clip) => (clip.id === moving.clipId ? movedTo(clip, moving.startTick) : clip));
}
