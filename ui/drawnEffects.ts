import type { EffectControl, EffectStrip, ProjectView } from "./bridge";

export const SAWS_REVERB = "saw:reverb";
export const DRAWN_EFFECT_NOT_CHANGED = "Could not change the effect";

export interface DrawnAt {
  of: EffectStrip;
  place: number;
}

type Strips = Pick<ProjectView, "tracks" | "buses" | "masterEffects">;

function effectsOf(whole: Strips, of: EffectStrip): readonly string[] {
  if (of.strip === "master") return whole.masterEffects;
  if (of.strip === "track") return whole.tracks.find((track) => track.id === of.track)?.effects ?? [];
  return whole.buses.find((bus) => bus.id === of.bus)?.effects ?? [];
}

export const effectIdAt = (whole: Strips | null, at: DrawnAt): string | undefined => (whole ? effectsOf(whole, at.of)[at.place] : undefined);

const DRAWN_NAMES: ReadonlyMap<string, string> = new Map([[SAWS_REVERB, "Reverb"]]);

export const isDrawnBySaw = (id: string | undefined): boolean => id !== undefined && DRAWN_NAMES.has(id);

export function stripNameOf(whole: Strips | null, of: EffectStrip): string {
  if (of.strip === "master") return "Master";
  if (of.strip === "track") return whole?.tracks.find((track) => track.id === of.track)?.name ?? "";
  return whole?.buses.find((bus) => bus.id === of.bus)?.name ?? "";
}

export const drawnWindowTitle = (whole: Strips | null, at: DrawnAt): string => `${stripNameOf(whole, at.of)}: ${DRAWN_NAMES.get(effectIdAt(whole, at) ?? "") ?? ""}`;

export const controlReadout = (control: Pick<EffectControl, "unit">) => (value: number) => `${value}${control.unit}`;
