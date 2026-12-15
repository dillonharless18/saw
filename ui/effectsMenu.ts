import type { HandStep, PluginsView, TrackView } from "./bridge";
import { RESCAN_PLUGINS, pluginLabel } from "./soundMenu";

export const NO_EFFECT_PICKED = "";

export type EffectChoice = { kind: "effect"; id: string } | { kind: "rescan" } | { kind: "none" };

export function effectChoiceOf(value: string): EffectChoice {
  if (value === RESCAN_PLUGINS) return { kind: "rescan" };
  if (value === NO_EFFECT_PICKED) return { kind: "none" };
  return { kind: "effect", id: value };
}

export interface EffectOption {
  id: string;
  label: string;
}

export const effectOptions = (plugins: PluginsView): EffectOption[] => plugins.effects.map((effect) => ({ id: effect.id, label: pluginLabel(effect) }));

export const effectsLine = (plugins: PluginsView): string | null => {
  if (plugins.scanning) return "Looking for plugins…";
  return plugins.effects.length === 0 ? "No effects found" : null;
};

export interface EffectOnATrack {
  place: number;
  label: string;
  missing: boolean;
  on: boolean;
}

const labelOf = (id: string, plugins: PluginsView) => {
  const found = plugins.effects.find((effect) => effect.id === id);
  return found === undefined ? id : pluginLabel(found);
};

export const effectLinesOf = (track: Pick<TrackView, "id" | "effects" | "effectsOn">, plugins: PluginsView): EffectOnATrack[] =>
  track.effects.map((id, place) => ({
    place,
    label: labelOf(id, plugins),
    missing: plugins.missingEffects.some((missing) => missing.track === track.id && missing.effect === place),
    on: track.effectsOn[place] ?? true,
  }));

export const effectAdded = (track: Pick<TrackView, "id">, id: string): HandStep => ({
  type: "command",
  command: { type: "addTrackEffect", trackId: track.id, pluginId: id },
});

export const effectMoved = (from: Pick<TrackView, "id">, place: number, onto: Pick<TrackView, "id" | "effects">): HandStep => ({
  type: "command",
  command: { type: "moveTrackEffect", trackId: from.id, place, toTrackId: onto.id, toPlace: onto.effects.length - (onto.id === from.id ? 1 : 0) },
});

export const effectSwitched = (track: Pick<TrackView, "id">, place: number, on: boolean): HandStep => ({
  type: "command",
  command: { type: "switchTrackEffect", trackId: track.id, place, on },
});

export const effectRemoved = (track: Pick<TrackView, "id">, place: number): HandStep => ({
  type: "command",
  command: { type: "removeTrackEffect", trackId: track.id, place },
});
