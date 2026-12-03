import type { ClipId, ClipView, LoopClip, Tick } from "../bridge";
import { clamp } from "./extent";
import type { TickRange, TimeAxis } from "./geometry";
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

const byStart = (a: ClipView, b: ClipView) => a.startTick - b.startTick;

export function loopRoom(clip: Placed, clips: readonly ClipView[], lengthTicks: Tick): LoopRoom {
  const [next] = clips.filter((other) => other.id !== clip.id && other.startTick >= clip.endTick).sort(byStart);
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
  return clips.map((clip) => (clip.id === looping.clipId ? { ...clip, loopEndTick: looping.loopEndTick } : clip));
}

export const repeatsOf = (clip: Pick<ClipView, "endTick" | "loopEndTick">): TickRange | null =>
  clip.loopEndTick > clip.endTick ? { startTick: clip.endTick, endTick: clip.loopEndTick } : null;

const reachesInto = (span: TickRange, into: TickRange) => span.startTick < into.endTick && into.startTick < span.endTick;

export function repeatsReachedBy(span: TickRange, clips: readonly ClipView[]): ClipView | undefined {
  return clips.find((clip) => {
    const repeats = repeatsOf(clip);
    return repeats !== null && reachesInto(span, repeats);
  });
}

const barsOfSpan = (span: TickRange, ticksPerBar: Tick) => barsText(barOf(span.startTick, { ticksPerBar }), barOf(span.endTick - 1, { ticksPerBar }));

const capitalised = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

export function repeatWords(clip: ClipView, ticksPerBar: Tick): string {
  const repeats = repeatsOf(clip) ?? { startTick: clip.endTick, endTick: clip.endTick + 1 };
  const own = barsOfSpan(clip, ticksPerBar);
  const verb = barOf(repeats.startTick, { ticksPerBar }) === barOf(repeats.endTick - 1, { ticksPerBar }) ? "repeats" : "repeat";
  return `${barsOfSpan(repeats, ticksPerBar)} ${verb} ${own} of “${clip.name}”: change ${own} to change every repeat, or unloop it first`;
}

export const repeatNotice = (clip: ClipView, ticksPerBar: Tick): string => `${capitalised(repeatWords(clip, ticksPerBar))}.`;

export const repeatsUnderAStart = (starts: readonly Tick[], clips: readonly ClipView[]): ClipView | undefined =>
  starts.map((startTick) => repeatsReachedBy({ startTick, endTick: startTick + 1 }, clips)).find((clip) => clip !== undefined);

export function loopStoppedNotice(clip: Pick<ClipView, "name">, looping: Looping, ticksPerBar: Tick): string | null {
  if (looping.stoppedBy === null) return null;
  const lastBar = barOf(looping.loopEndTick - 1, { ticksPerBar });
  return `“${clip.name}” loops to bar ${lastBar}, where “${looping.stoppedBy}” starts.`;
}
