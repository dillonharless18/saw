import type { ClipFades, ClipId, ClipView, FadeEnd, Tick } from "../bridge";
import { clamp } from "./extent";
import type { TimeAxis } from "./geometry";
import { TICKS_PER_QUARTER } from "./noteText";

export type { FadeEnd };

export type FadedClip = Pick<ClipView, "id" | "name" | "startTick"> & { fades: ClipFades };

export interface FadeFrames {
  inFrames: number;
  outFrames: number;
}

export interface Fading {
  clipId: ClipId;
  fades: FadeFrames;
}

export interface FadeSpans {
  startTick: Tick;
  inEndTick: Tick;
  outStartTick: Tick;
  soundEndTick: Tick;
}

export const canFade = (clip: ClipView): clip is ClipView & { fades: ClipFades } => clip.fades !== null;

const ticksPerSecond = (tempoBpm: number) => (tempoBpm * TICKS_PER_QUARTER) / 60;

export const ticksLasting = (frames: number, rate: number, tempoBpm: number): Tick => (frames / rate) * ticksPerSecond(tempoBpm);

export const framesLasting = (ticks: Tick, rate: number, tempoBpm: number): number => Math.round((ticks / ticksPerSecond(tempoBpm)) * rate);

export function fadeSpans({ startTick, fades }: FadedClip, tempoBpm: number): FadeSpans {
  const ticksOf = (frames: number) => ticksLasting(frames, fades.rate, tempoBpm);
  const heard = Math.max(0, fades.soundEndTick - startTick);
  const inTicks = Math.min(ticksOf(fades.inFrames), heard);
  const outTicks = Math.min(ticksOf(fades.outFrames), heard - inTicks);
  return { startTick, inEndTick: startTick + inTicks, outStartTick: fades.soundEndTick - outTicks, soundEndTick: fades.soundEndTick };
}

export const ticksDragged = (travelPx: number, axis: TimeAxis): Tick => (travelPx * (axis.endTick - axis.startTick)) / axis.width;

export function fadeDraggedTo(clip: FadedClip, end: FadeEnd, travelPx: number, axis: TimeAxis, tempoBpm: number): Fading {
  const { fades } = clip;
  const spans = fadeSpans(clip, tempoBpm);
  const dragged = ticksDragged(travelPx, axis);
  const framesOf = (ticks: Tick) => framesLasting(ticks, fades.rate, tempoBpm);
  const reach = Math.min(fades.roomFrames, framesOf(spans.soundEndTick - spans.startTick));
  if (end === "in") {
    const inFrames = clamp(framesOf(spans.inEndTick + dragged - spans.startTick), 0, Math.max(0, reach - framesOf(spans.soundEndTick - spans.outStartTick)));
    return { clipId: clip.id, fades: { inFrames, outFrames: fades.outFrames } };
  }
  const outFrames = clamp(framesOf(spans.soundEndTick - (spans.outStartTick + dragged)), 0, Math.max(0, reach - framesOf(spans.inEndTick - spans.startTick)));
  return { clipId: clip.id, fades: { inFrames: fades.inFrames, outFrames } };
}

export function fadeDrop(clip: FadedClip, { fades }: Pick<Fading, "fades">) {
  if (fades.inFrames === clip.fades.inFrames && fades.outFrames === clip.fades.outFrames) return null;
  return { type: "fadeClip" as const, clipId: clip.id, ...fades };
}

export function clipsWhileFading(clips: readonly ClipView[], fading: Fading | null): readonly ClipView[] {
  if (!fading) return clips;
  return clips.map((clip) => (clip.id === fading.clipId && clip.fades ? { ...clip, fades: { ...clip.fades, ...fading.fades } } : clip));
}

export const secondsShown = (frames: number, rate: number): string => String(Math.round((frames / rate) * 100) / 100);

const NOT_SECONDS = "Type each fade in seconds, 0 or more.";

export type FadesTyped = { type: "fades"; fades: FadeFrames } | { type: "refused"; why: string };

export function framesTyped(text: string, rate: number): number | null {
  const seconds = Number(text.trim());
  if (text.trim() === "" || !Number.isFinite(seconds) || seconds < 0) return null;
  return Math.round(seconds * rate);
}

export function fadesTyped(inText: string, outText: string, { fades }: Pick<FadedClip, "fades">): FadesTyped {
  const inFrames = framesTyped(inText, fades.rate);
  const outFrames = framesTyped(outText, fades.rate);
  if (inFrames === null || outFrames === null) return { type: "refused", why: NOT_SECONDS };
  if (inFrames + outFrames > fades.roomFrames) {
    const lasts = (frames: number) => secondsShown(frames, fades.rate);
    return {
      type: "refused",
      why: `The two fades come to ${lasts(inFrames + outFrames)} seconds, longer than the clip's ${lasts(fades.roomFrames)} seconds.`,
    };
  }
  return { type: "fades", fades: { inFrames, outFrames } };
}

const GAIN_STEPS = 12;

const equalPower = (risen: number) => Math.sin((clamp(risen, 0, 1) * Math.PI) / 2);

export function fadeCurve(from: Tick, to: Tick, rising: boolean): { tick: Tick; gain: number }[] {
  return Array.from({ length: GAIN_STEPS + 1 }, (_, step) => {
    const along = step / GAIN_STEPS;
    return { tick: from + (to - from) * along, gain: equalPower(rising ? along : 1 - along) };
  });
}
