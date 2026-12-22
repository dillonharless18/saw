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

interface BarsOfRoom {
  back: number;
  ahead: number;
}

const barsOfRoom = (clip: Pick<ClipView, "startTick">, ticksPerBar: Tick, lengthTicks: Tick): BarsOfRoom => ({
  back: Math.floor(clip.startTick / ticksPerBar),
  ahead: Math.floor((lengthTicks - 1 - clip.startTick) / ticksPerBar),
});

export function movedStart(clip: Pick<ClipView, "startTick">, bars: number, ticksPerBar: Tick, lengthTicks: Tick): Tick {
  const room = barsOfRoom(clip, ticksPerBar, lengthTicks);
  return clip.startTick + clamp(bars, -room.back, room.ahead) * ticksPerBar;
}

const movedTo = (clip: ClipView, startTick: Tick): ClipView => ({
  ...clip,
  startTick,
  endTick: startTick + clip.lengthTicks,
  loopEndTick: clip.loopEndTick + startTick - clip.startTick,
  audioReachTick: clip.audioReachTick === null ? null : clip.audioReachTick + startTick - clip.startTick,
  fades: clip.fades && { ...clip.fades, soundEndTick: clip.fades.soundEndTick + startTick - clip.startTick },
});

const moveOf = (clip: Pick<ClipView, "id">, startTick: Tick): MoveClip => ({ type: "moveClip", clipId: clip.id, startTick });

export function clipDrop(clip: Pick<ClipView, "id" | "startTick">, startTick: Tick): MoveClip | null {
  return startTick === clip.startTick ? null : moveOf(clip, startTick);
}

export type NudgeWay = -1 | 1;

export interface HeldNudge {
  type: "held";
  why: string;
}

type ProjectBars = Pick<ProjectView, "ticksPerBar" | "lengthTicks" | "lengthBars">;

const BEFORE_BAR_1 = "it starts in bar 1, so it cannot move a bar earlier.";

const pastTheEnd = (startTick: Tick, { ticksPerBar, lengthBars }: ProjectBars) =>
  `the project is ${lengthBars} bars long, so a clip cannot start at bar ${Math.floor(startTick / ticksPerBar) + 1}.`;

const heldBecause = (why: string): HeldNudge => ({ type: "held", why });

export function clipNudge(clip: Pick<ClipView, "id" | "startTick">, way: NudgeWay, project: ProjectBars): MoveClip | HeldNudge {
  const room = barsOfRoom(clip, project.ticksPerBar, project.lengthTicks);
  const startTick = clip.startTick + way * project.ticksPerBar;
  if (way < 0 && room.back < 1) return heldBecause(BEFORE_BAR_1);
  if (way > 0 && room.ahead < 1) return heldBecause(pastTheEnd(startTick, project));
  return moveOf(clip, startTick);
}

export function clipsWhileMoving(clips: readonly ClipView[], moving: Moving | null): readonly ClipView[] {
  if (!moving) return clips;
  return clips.map((clip) => (clip.id === moving.clipId ? movedTo(clip, moving.startTick) : clip));
}
