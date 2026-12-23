import type { EffectControl, EffectStrip, FoundEffect, ProjectView } from "./bridge";
import { FREQUENCY_STEPS, frequencyReadout, hzAtStep, isFrequency, stepOfHz } from "./frequencyScale";

export const SAWS_REVERB = "saw:reverb";
export const SAWS_FILTER = "saw:filter";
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

export type ListedEffects = readonly Pick<FoundEffect, "id" | "name" | "drawn">[];

const drawnNamed = (effects: ListedEffects, id: string | undefined) => effects.find((effect) => effect.drawn && effect.id === id)?.name;

export const isDrawnBySaw = (effects: ListedEffects, id: string | undefined): boolean => drawnNamed(effects, id) !== undefined;

export function stripNameOf(whole: Strips | null, of: EffectStrip): string {
  if (of.strip === "master") return "Master";
  if (of.strip === "track") return whole?.tracks.find((track) => track.id === of.track)?.name ?? "";
  return whole?.buses.find((bus) => bus.id === of.bus)?.name ?? "";
}

export const drawnWindowTitle = (whole: Strips | null, effects: ListedEffects, at: DrawnAt): string => `${stripNameOf(whole, at.of)}: ${drawnNamed(effects, effectIdAt(whole, at)) ?? ""}`;

export interface DrawnKnobScale {
  min: number;
  max: number;
  value: number;
  rest: number;
  readout(step: number): string;
  sent(step: number): number;
}

export function knobOf(control: EffectControl): DrawnKnobScale {
  if (!isFrequency(control)) {
    return { min: control.least, max: control.most, value: control.value, rest: control.rest, readout: (step) => `${step}${control.unit}`, sent: (step) => step };
  }
  return {
    min: 0,
    max: FREQUENCY_STEPS,
    value: stepOfHz(control, control.value),
    rest: stepOfHz(control, control.rest),
    readout: frequencyReadout(control),
    sent: (step) => hzAtStep(control, step),
  };
}
