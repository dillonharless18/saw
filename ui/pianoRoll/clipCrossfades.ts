import type { ClipCrossfade, ClipId, ClipView, FadesEdit, Tick } from "../bridge";
import { clamp } from "./extent";
import { fadeDrop, fadesTyped, framesLasting, framesTyped, secondsShown, ticksDragged, ticksLasting, type FadedClip } from "./clipFades";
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
  const half = ticksLasting(crossfade.heardFrames / 2, crossfade.rate, tempoBpm);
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
  if (frames === clip.crossfade.heardFrames) return null;
  return { type: "crossfadeClips" as const, clipId: clip.id, frames };
}

export function clipsWhileCrossfading(clips: readonly ClipView[], crossfading: Crossfading | null): readonly ClipView[] {
  if (!crossfading) return clips;
  return clips.map((clip) => (clip.id === crossfading.clipId && clip.crossfade ? { ...clip, crossfade: { ...clip.crossfade, heardFrames: crossfading.frames } } : clip));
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
  const crossfaded = clips.flatMap(({ id, crossfade }) => (crossfade && crossfade.heardFrames > 0 ? [{ id, next: crossfade.nextClipId }] : []));
  return { ends: new Set(crossfaded.map(({ id }) => id)), starts: new Set(crossfaded.map(({ next }) => next)) };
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

export type FadesDialogClip = FadedClip & { crossfade: ClipCrossfade | null };

export type FadesDialogEdits = { type: "edits"; edits: FadesEdit[] } | { type: "refused"; why: string };

export const FADE_IN_WHERE_IT_CROSSFADES = "It crossfades in from the clip before it: take that crossfade off to fade it in.";

function roomLeftFor(clip: FadesDialogClip, crossfadeText: string): FadedClip {
  const takenOff = clip.crossfade !== null && framesTyped(crossfadeText, clip.crossfade.rate) === 0;
  const freed = takenOff ? clip.fades.crossfadeOutFrames : 0;
  return { ...clip, fades: { ...clip.fades, roomFrames: clip.fades.roomFrames + freed } };
}

type CrossfadeDropped = NonNullable<ReturnType<typeof crossfadeDrop>>;

type CrossfadeEditAsked = { type: "edit"; edit: CrossfadeDropped | null } | { type: "refused"; why: string };

const NO_CROSSFADE_EDIT: CrossfadeEditAsked = { type: "edit", edit: null };

function crossfadeEditAsked(clip: FadesDialogClip, text: string, fadeOutFrames: number): CrossfadeEditAsked {
  const join = clip.crossfade;
  if (!join || join.refused) return NO_CROSSFADE_EDIT;
  const asked = crossfadeTyped(text, { crossfade: join }, fadeOutFrames);
  if (asked.type === "refused") return asked;
  return { type: "edit", edit: crossfadeDrop({ ...clip, crossfade: join }, asked) };
}

const fadesInOverACrossfade = (clip: FadesDialogClip, inFrames: number) => clip.fades.crossfadeInFrames > 0 && inFrames > 0;

const fadesLeftBy = (clip: FadesDialogClip, crossfaded: CrossfadeDropped | null) => (crossfaded && crossfaded.frames > 0 ? { ...clip.fades, outFrames: 0 } : clip.fades);

export function fadesDialogEdits(clip: FadesDialogClip, fadeIn: string, fadeOut: string, crossfade: string): FadesDialogEdits {
  const fades = fadesTyped(fadeIn, fadeOut, roomLeftFor(clip, crossfade));
  if (fades.type === "refused") return fades;
  if (fadesInOverACrossfade(clip, fades.fades.inFrames)) return { type: "refused", why: FADE_IN_WHERE_IT_CROSSFADES };
  const crossfaded = crossfadeEditAsked(clip, crossfade, fades.fades.outFrames);
  if (crossfaded.type === "refused") return crossfaded;
  const faded = fadeDrop({ ...clip, fades: fadesLeftBy(clip, crossfaded.edit) }, fades);
  return { type: "edits", edits: [crossfaded.edit, faded].filter((edit) => edit !== null) };
}
