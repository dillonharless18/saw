import { curveValueAt } from "./automation";
import type { EffectControl, EffectKnobsView, EffectStrip, FoundEffect, KnobView, ProjectView, Tick } from "./bridge";
import { valueAt } from "./knobScale";
import { sameStrip } from "./strips";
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

const SWITCHES_AT_MOST = 3;

const isChoice = (control: EffectControl) => control.valueNames.length > 0;

const isDrawnAsSwitches = (control: EffectControl): boolean => isChoice(control) && control.valueNames.length <= SWITCHES_AT_MOST;

export interface DrawnRow<Control extends EffectControl = EffectControl> {
  row: number;
  switches: Control[];
  knobs: Control[];
}

export function drawnRows<Control extends EffectControl>(controls: readonly Control[]): DrawnRow<Control>[] {
  const rows = [...new Set(controls.map((control) => control.row))].sort((one, other) => one - other);
  return rows.map((row) => {
    const inRow = controls.filter((control) => control.row === row);
    return { row, switches: inRow.filter(isDrawnAsSwitches), knobs: inRow.filter((control) => !isDrawnAsSwitches(control)) };
  });
}

export function knobOf(control: EffectControl): DrawnKnobScale {
  if (isChoice(control)) {
    return { min: 0, max: control.valueNames.length - 1, value: Math.round(control.value), rest: control.rest, readout: (step) => control.valueNames[step] ?? "", sent: (step) => step };
  }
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

export const knobsAt = (effectKnobs: readonly EffectKnobsView[] | undefined, at: DrawnAt): KnobView[] =>
  effectKnobs?.find((effect) => sameStrip(effect.of, at.of) && effect.place === at.place)?.knobs ?? [];

export function curveDriven(knobs: readonly KnobView[], control: number, playheadTick: Tick): number | null {
  const knob = knobs.find((each) => each.id === control);
  const position = knob ? curveValueAt(knob.curve, playheadTick) : null;
  return knob && position !== null ? valueAt(knob, position) : null;
}

export interface FollowedControl extends EffectControl {
  byCurve: boolean;
}

export const followed = (controls: readonly EffectControl[], knobs: readonly KnobView[], playheadTick: Tick): FollowedControl[] =>
  controls.map((control) => {
    const driven = curveDriven(knobs, control.id, playheadTick);
    return driven === null ? { ...control, byCurve: false } : { ...control, value: driven, byCurve: true };
  });

export const FOLLOWS_ITS_CURVE = "follows its curve";

const FREE_TO_TURN = "";

export const followsCaption = (control: FollowedControl) => (control.byCurve ? FOLLOWS_ITS_CURVE : FREE_TO_TURN);

export const knobColumns = (rows: readonly DrawnRow[]): number => Math.max(1, ...rows.map((row) => row.knobs.length));

export const followsItsCurve = (name: string) => `${name} follows its curve: edit or clear the curve to change it.`;

export const followsItsCurveHere = (name: string) => (readout: string) => `${name} follows its curve: ${readout} here. Edit or clear the curve to change it.`;
