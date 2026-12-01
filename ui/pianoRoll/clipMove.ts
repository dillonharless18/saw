import type { ClipId, ClipView, MoveClip, Tick } from "../bridge";
import { quotedName } from "../quotedName";
import { clamp } from "./extent";
import type { TimeAxis } from "./geometry";
import { barOf, barsText } from "./noteText";

export interface Moving {
  clipId: ClipId;
  startTick: Tick;
}

export type ClipDropped = { kind: "landsOnClips"; on: ClipView[] } | { kind: "move"; command: MoveClip };

export type ClipDrop = { kind: "stay" } | ClipDropped;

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

type Span = Pick<ClipView, "startTick" | "endTick">;

const overlaps = (a: Span, b: Span) => a.startTick < b.endTick && b.startTick < a.endTick;

const playedInFull = (clip: ClipView): Span => ({ startTick: clip.startTick, endTick: clip.startTick + clip.lengthTicks });

const coversItsStart = (landed: Span, other: ClipView) => {
  const plays = playedInFull(other);
  return overlaps(plays, landed) && landed.startTick <= plays.startTick && landed.endTick < plays.endTick;
};

export function clipDrop(clip: ClipView, startTick: Tick, clips: readonly ClipView[]): ClipDrop {
  if (startTick === clip.startTick) return { kind: "stay" };
  const landed = movedTo(clip, startTick);
  const on = clips.filter((other) => other.id !== clip.id && coversItsStart(landed, other));
  if (on.length > 0) return { kind: "landsOnClips", on };
  return { kind: "move", command: { type: "moveClip", clipId: clip.id, startTick } };
}

const clipWithItsBars = (clip: ClipView, ticksPerBar: Tick) =>
  `${quotedName(clip.name)} (${barsText(barOf(clip.startTick, { ticksPerBar }), barOf(clip.endTick - 1, { ticksPerBar }))})`;

export function landsOnClipsWords(on: readonly ClipView[], ticksPerBar: Tick): string {
  const named = on.map((clip) => clipWithItsBars(clip, ticksPerBar));
  const list = named.length === 1 ? named[0] : `${named.slice(0, -1).join(", ")} and ${named[named.length - 1]}`;
  return (
    `it would cover the start of the ${named.length === 1 ? "clip" : "clips"} ${list}. ` +
    "A moved clip can cover the end of another clip, or all of it, land inside it, or go into bars with no clip."
  );
}

export function clipsWhileMoving(clips: readonly ClipView[], moving: Moving | null): readonly ClipView[] {
  if (!moving) return clips;
  return clips.map((clip) => (clip.id === moving.clipId ? movedTo(clip, moving.startTick) : clip));
}
