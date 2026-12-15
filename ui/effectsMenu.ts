import { EFFECT_KINDS, type EditCommand, type EffectKind, type FoundEffect, type HandStep, type PluginsView, type ProjectView, type TrackView } from "./bridge";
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

export interface EffectGroup {
  kind: EffectKind;
  effects: EffectOption[];
}

const UNKNOWN_KIND: EffectKind = "Other";

const kindOf = (effect: FoundEffect): EffectKind => EFFECT_KINDS.find((kind) => kind === effect.kind) ?? UNKNOWN_KIND;

export const effectGroups = (plugins: PluginsView): EffectGroup[] =>
  EFFECT_KINDS.map((kind) => ({
    kind,
    effects: plugins.effects.filter((effect) => kindOf(effect) === kind).map((effect) => ({ id: effect.id, label: pluginLabel(effect) })),
  })).filter((group) => group.effects.length > 0);

export const effectsLine = (plugins: PluginsView): string | null => {
  if (plugins.scanning) return "Looking for plugins…";
  return plugins.effects.length === 0 ? "No effects found" : null;
};

export interface PlacedEffect {
  place: number;
  label: string;
  missing: boolean;
  on: boolean;
}

export interface EffectChain {
  name: string;
  effects: PlacedEffect[];
}

const labelOf = (id: string, plugins: PluginsView) => {
  const found = plugins.effects.find((effect) => effect.id === id);
  return found === undefined ? id : pluginLabel(found);
};

const placedEffectsOf = (effects: readonly string[], effectsOn: readonly boolean[], plugins: PluginsView, isMissing: (place: number) => boolean): PlacedEffect[] =>
  effects.map((id, place) => ({
    place,
    label: labelOf(id, plugins),
    missing: isMissing(place),
    on: effectsOn[place] ?? true,
  }));

export const trackChainOf = (track: Pick<TrackView, "id" | "name" | "effects" | "effectsOn">, plugins: PluginsView): EffectChain => ({
  name: track.name,
  effects: placedEffectsOf(track.effects, track.effectsOn, plugins, (place) =>
    plugins.missingEffects.some((missing) => missing.track === track.id && missing.effect === place),
  ),
});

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

export const MASTER = "Master";

export const masterChainOf = (project: Pick<ProjectView, "masterEffects" | "masterEffectsOn">, plugins: PluginsView): EffectChain => ({
  name: MASTER,
  effects: placedEffectsOf(project.masterEffects, project.masterEffectsOn, plugins, (place) => plugins.missingMasterEffects.includes(place)),
});

const masterCommand = (command: EditCommand): HandStep => ({ type: "command", command });

export const masterEffectAdded = (id: string): HandStep => masterCommand({ type: "addMasterEffect", pluginId: id });

export const masterEffectMovedLast = (place: number, chain: EffectChain): HandStep =>
  masterCommand({ type: "moveMasterEffect", place, toPlace: chain.effects.length - 1 });

export const masterEffectSwitched = (place: number, on: boolean): HandStep => masterCommand({ type: "switchMasterEffect", place, on });

export const masterEffectRemoved = (place: number): HandStep => masterCommand({ type: "removeMasterEffect", place });
