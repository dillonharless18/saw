import type { ClipId, ClipView, MoveClip, Tick } from "../bridge";
import { clamp } from "./extent";
import type { TimeAxis } from "./geometry";

export interface Moving {
  clipId: ClipId;
  startTick: Tick;
}

export function barsTravelled(travelPx: number, axis: TimeAxis, ticksPerBar: Tick): number {
  const ticksPerPx = (axis.endTick - axis.startTick) / axis.width;
  return Math.round((travelPx * ticksPerPx) / ticksPerBar) || 0;
}

export function movedStart(clip: Pick<ClipView, "startTick">, bars: number, ticksPerBar: Tick, lengthTicks: Tick): Tick {
  const barsBack = Math.floor(clip.startTick / ticksPerBar);
  const barsAhead = Math.floor((lengthTicks - 1 - clip.startTick) / ticksPerBar);
  return clip.startTick + clamp(bars, -barsBack, barsAhead) * ticksPerBar;
}

const movedTo = (clip: ClipView, startTick: Tick): ClipView => ({ ...clip, startTick, endTick: startTick + clip.lengthTicks });

export function clipDrop(clip: Pick<ClipView, "id" | "startTick">, startTick: Tick): MoveClip | null {
  if (startTick === clip.startTick) return null;
  return { type: "moveClip", clipId: clip.id, startTick };
}

export function clipsWhileMoving(clips: readonly ClipView[], moving: Moving | null): readonly ClipView[] {
  if (!moving) return clips;
  return clips.map((clip) => (clip.id === moving.clipId ? movedTo(clip, moving.startTick) : clip));
}
