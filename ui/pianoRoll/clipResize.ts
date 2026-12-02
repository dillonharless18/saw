import type { ClipId, ClipView, ResizeClip, Tick } from "../bridge";
import { clamp } from "./extent";
import type { TimeAxis } from "./geometry";

export interface Resizing {
  clipId: ClipId;
  endTick: Tick;
}

type Placed = Pick<ClipView, "startTick" | "lengthTicks" | "endTick">;

const fullEnd = (clip: Placed): Tick => clip.startTick + clip.lengthTicks;

const atAnEndItHas = (clip: Placed, endTick: Tick) => endTick === clip.endTick || endTick === fullEnd(clip);

const firstBarLineAfter = (tick: Tick, ticksPerBar: Tick): Tick => (Math.floor(tick / ticksPerBar) + 1) * ticksPerBar;

export function resizedEnd(clip: Placed, travelPx: number, axis: TimeAxis, ticksPerBar: Tick, lengthTicks: Tick): Tick {
  const ticksPerPx = (axis.endTick - axis.startTick) / axis.width;
  const dragged = clip.endTick + travelPx * ticksPerPx;
  const shortest = firstBarLineAfter(clip.startTick, ticksPerBar);
  return clamp(Math.round(dragged / ticksPerBar) * ticksPerBar, shortest, Math.max(shortest, lengthTicks));
}

export function resizeDrop(clip: Pick<ClipView, "id"> & Placed, endTick: Tick): ResizeClip | null {
  return atAnEndItHas(clip, endTick) ? null : { type: "resizeClip", clipId: clip.id, endTick };
}

const resizedTo = (clip: ClipView, endTick: Tick): ClipView => ({ ...clip, lengthTicks: endTick - clip.startTick, endTick });

export function clipsWhileResizing(clips: readonly ClipView[], resizing: Resizing | null): readonly ClipView[] {
  if (!resizing) return clips;
  return clips.map((clip) => (clip.id === resizing.clipId ? resizedTo(clip, resizing.endTick) : clip));
}
