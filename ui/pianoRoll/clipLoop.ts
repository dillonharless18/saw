import type { ClipId, ClipView, LoopClip, ProjectView, Tick } from "../bridge";
import { clamp } from "./extent";
import { byStartTick, hitTest, overlap, type Point, type TickRange, type TimeAxis, type Viewport } from "./geometry";
import { barOf, barsText } from "./noteText";

export interface LoopRoom {
  endTick: Tick;
  stoppedBy: string | null;
}

export interface Looping {
  clipId: ClipId;
  loopEndTick: Tick;
  stoppedBy: string | null;
}

type Placed = Pick<ClipView, "id" | "startTick" | "endTick" | "loopEndTick">;

export function loopRoom(clip: Placed, clips: readonly ClipView[], lengthTicks: Tick): LoopRoom {
  const [next] = clips.filter((other) => other.id !== clip.id && other.startTick >= clip.endTick).sort(byStartTick);
  if (next && next.startTick < lengthTicks) return { endTick: next.startTick, stoppedBy: next.name };
  return { endTick: Math.max(clip.endTick, lengthTicks), stoppedBy: null };
}

const ticksDragged = (travelPx: number, axis: TimeAxis): Tick => (travelPx * (axis.endTick - axis.startTick)) / axis.width;

const nearestBarLine = (tick: Tick, ticksPerBar: Tick): Tick => Math.round(tick / ticksPerBar) * ticksPerBar;

export function loopedTo(clip: Placed, travelPx: number, axis: TimeAxis, ticksPerBar: Tick, room: LoopRoom): Looping {
  const wanted = nearestBarLine(clip.endTick + ticksDragged(travelPx, axis), ticksPerBar);
  const loopEndTick = clamp(wanted, clip.endTick, Math.max(clip.endTick, room.endTick));
  const stopped = wanted > loopEndTick && loopEndTick > clip.endTick;
  return { clipId: clip.id, loopEndTick, stoppedBy: stopped ? room.stoppedBy : null };
}

export function loopDrop(clip: Placed, { loopEndTick }: Pick<Looping, "loopEndTick">): LoopClip | null {
  if (loopEndTick === clip.loopEndTick) return null;
  return { type: "loopClip", clipId: clip.id, endTick: loopEndTick };
}

export function clipsWhileLooping(clips: readonly ClipView[], looping: Looping | null): readonly ClipView[] {
  if (!looping) return clips;
  return clips.map((clip) => (clip.id === looping.clipId ? { ...clip, loopEndTick: looping.loopEndTick, fades: null } : clip));
}

export const repeatsOf = (clip: Pick<ClipView, "endTick" | "loopEndTick">): TickRange | null =>
  clip.loopEndTick > clip.endTick ? { startTick: clip.endTick, endTick: clip.loopEndTick } : null;

export interface RepeatsOfAClip {
  clip: ClipView;
  repeats: TickRange;
}

export function repeatsReachedBy(span: TickRange, clips: readonly ClipView[]): RepeatsOfAClip | undefined {
  for (const clip of clips) {
    const repeats = repeatsOf(clip);
    if (repeats !== null && overlap(span, repeats) !== null) return { clip, repeats };
  }
  return undefined;
}

const barsOfSpan = (span: TickRange, ticksPerBar: Tick) => barsText(barOf(span.startTick, { ticksPerBar }), barOf(span.endTick - 1, { ticksPerBar }));

const capitalised = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

const isOneBar = (span: TickRange, ticksPerBar: Tick) => barOf(span.startTick, { ticksPerBar }) === barOf(span.endTick - 1, { ticksPerBar });

export function repeatWords({ clip, repeats }: RepeatsOfAClip, ticksPerBar: Tick): string {
  const own = barsOfSpan(clip, ticksPerBar);
  const verb = isOneBar(repeats, ticksPerBar) ? "repeats" : "repeat";
  return `${barsOfSpan(repeats, ticksPerBar)} ${verb} ${own} of \u201c${clip.name}\u201d: change ${own} to change every repeat, or unloop it first`;
}

export const repeatNotice = (looped: RepeatsOfAClip, ticksPerBar: Tick): string => `${capitalised(repeatWords(looped, ticksPerBar))}.`;

export const repeatsUnderAStart = (starts: readonly Tick[], clips: readonly ClipView[]): RepeatsOfAClip | undefined =>
  starts.map((startTick) => repeatsReachedBy({ startTick, endTick: startTick + 1 }, clips)).find((looped) => looped !== undefined);

export function repeatNoticeAt(
  point: Point,
  project: Pick<ProjectView, "repeats" | "trackId" | "ticksPerBar">,
  clips: readonly ClipView[],
  vp: Viewport,
): string | null {
  const hit = hitTest(project.repeats.filter((repeat) => repeat.trackId === project.trackId), point, vp);
  const clip = hit && clips.find((each) => each.id === hit.note.clipId);
  const repeats = clip && repeatsOf(clip);
  return clip && repeats ? repeatNotice({ clip, repeats }, project.ticksPerBar) : null;
}

export function loopStoppedNotice(clip: Pick<ClipView, "name">, looping: Looping, ticksPerBar: Tick): string | null {
  if (looping.stoppedBy === null) return null;
  const lastBar = barOf(looping.loopEndTick - 1, { ticksPerBar });
  return `“${clip.name}” loops to bar ${lastBar}, where “${looping.stoppedBy}” starts.`;
}
