import type { ClipId, ClipView, MoveClip, ProjectView, Tick } from "../bridge";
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

export interface HeldNudge {
  type: "held";
  why: string;
}

type ProjectBars = Pick<ProjectView, "ticksPerBar" | "lengthTicks" | "lengthBars">;

const BEFORE_BAR_1 = "it starts in bar 1, so it cannot move a bar earlier.";

const pastTheEnd = (startTick: Tick, { ticksPerBar, lengthBars }: ProjectBars) =>
  `the project is ${lengthBars} bars long, so a clip cannot start at bar ${Math.floor(startTick / ticksPerBar) + 1}.`;

const heldBecause = (why: string): HeldNudge => ({ type: "held", why });

export function clipNudge(clip: Pick<ClipView, "id" | "startTick">, bars: number, project: ProjectBars): MoveClip | HeldNudge {
  const startTick = clip.startTick + bars * project.ticksPerBar;
  if (startTick < 0) return heldBecause(BEFORE_BAR_1);
  if (startTick >= project.lengthTicks) return heldBecause(pastTheEnd(startTick, project));
  return { type: "moveClip", clipId: clip.id, startTick };
}

export function clipsWhileMoving(clips: readonly ClipView[], moving: Moving | null): readonly ClipView[] {
  if (!moving) return clips;
  return clips.map((clip) => (clip.id === moving.clipId ? movedTo(clip, moving.startTick) : clip));
}
