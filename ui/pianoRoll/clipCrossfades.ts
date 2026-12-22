import type { ClipCrossfade, ClipId, ClipView, Tick } from "../bridge";
import { clamp } from "./extent";
import { framesLasting, framesTyped, secondsShown, ticksDragged, ticksLasting } from "./clipFades";
import type { TimeAxis } from "./geometry";

export type JoinedClip = Pick<ClipView, "id" | "name"> & { crossfade: ClipCrossfade };

export interface Crossfading {
  clipId: ClipId;
  frames: number;
}

export interface CrossfadeSpan {
  startTick: Tick;
  joinTick: Tick;
  endTick: Tick;
}

export const hasJoin = (clip: ClipView): clip is ClipView & { crossfade: ClipCrossfade } => clip.crossfade !== null;

export function crossfadeSpan({ crossfade }: JoinedClip, tempoBpm: number): CrossfadeSpan {
  const half = ticksLasting(crossfade.frames / 2, crossfade.rate, tempoBpm);
  return { startTick: crossfade.joinTick - half, joinTick: crossfade.joinTick, endTick: crossfade.joinTick + half };
}

export function crossfadeDraggedTo(clip: JoinedClip, travelPx: number, axis: TimeAxis, tempoBpm: number): Crossfading {
  const { crossfade } = clip;
  const span = crossfadeSpan(clip, tempoBpm);
  const halfTicks = Math.max(0, span.endTick + ticksDragged(travelPx, axis) - span.joinTick);
  const frames = clamp(framesLasting(2 * halfTicks, crossfade.rate, tempoBpm), 0, crossfade.longestFrames);
  return { clipId: clip.id, frames };
}

export function crossfadeDrop(clip: JoinedClip, { frames }: Pick<Crossfading, "frames">) {
  if (frames === clip.crossfade.frames) return null;
  return { type: "crossfadeClips" as const, clipId: clip.id, frames };
}

export function clipsWhileCrossfading(clips: readonly ClipView[], crossfading: Crossfading | null): readonly ClipView[] {
  if (!crossfading) return clips;
  return clips.map((clip) => (clip.id === crossfading.clipId && clip.crossfade ? { ...clip, crossfade: { ...clip.crossfade, frames: crossfading.frames } } : clip));
}

export function crossfadesHiddenAround(clips: readonly ClipView[], arranging: ClipId | null): readonly ClipView[] {
  if (arranging === null) return clips;
  const touches = (clip: ClipView) => clip.id === arranging || clip.crossfade?.nextClipId === arranging;
  return clips.map((clip) => (clip.crossfade && touches(clip) ? { ...clip, crossfade: null } : clip));
}

export interface CrossfadedEdges {
  ends: ReadonlySet<ClipId>;
  starts: ReadonlySet<ClipId>;
}

export function crossfadedEdges(clips: readonly ClipView[]): CrossfadedEdges {
  const crossfaded = clips.filter((clip) => clip.crossfade !== null && clip.crossfade.frames > 0);
  return { ends: new Set(crossfaded.map((clip) => clip.id)), starts: new Set(crossfaded.map((clip) => clip.crossfade!.nextClipId)) };
}

export type CrossfadeTyped = { type: "crossfade"; frames: number } | { type: "refused"; why: string };

export const NOT_SECONDS = "Type the crossfade in seconds, 0 or more.";
export const NOT_WITH_A_FADE_OUT = "A crossfade replaces the fade out: set one of them to 0.";

export function crossfadeTyped(text: string, { crossfade }: Pick<JoinedClip, "crossfade">, fadeOutFrames: number): CrossfadeTyped {
  const frames = framesTyped(text, crossfade.rate);
  if (frames === null) return { type: "refused", why: NOT_SECONDS };
  if (frames > 0 && fadeOutFrames > 0) return { type: "refused", why: NOT_WITH_A_FADE_OUT };
  if (frames > crossfade.longestFrames) {
    return { type: "refused", why: `The crossfade can last at most ${secondsShown(crossfade.longestFrames, crossfade.rate)} seconds.` };
  }
  return { type: "crossfade", frames };
}
