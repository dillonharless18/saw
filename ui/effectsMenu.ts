import { EFFECT_KINDS, type BusView, type EditCommand, type EffectKind, type EffectPlace, type EffectStrip, type FoundEffect, type HandStep, type PluginsView, type ProjectView, type TrackView } from "./bridge";
import { busStrip } from "./busActions";
import { RESCAN_PLUGINS, pluginLabel, type PluginState } from "./soundMenu";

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
  state: PluginState;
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

const stripKey = (strip: EffectStrip): string => {
  if (strip.strip === "track") return `track ${strip.track}`;
  if (strip.strip === "bus") return `bus ${strip.bus}`;
  return "master";
};

const sameStrip = (one: EffectStrip, other: EffectStrip): boolean => stripKey(one) === stripKey(other);

const listsThe = (places: readonly EffectPlace[], strip: EffectStrip, place: number): boolean =>
  places.some((listed) => sameStrip(listed.of, strip) && listed.effect === place);

export function effectStateOf(plugins: PluginsView, strip: EffectStrip, place: number): PluginState {
  if (listsThe(plugins.startingEffects, strip, place)) return "starting";
  if (!listsThe(plugins.missingEffects, strip, place)) return "running";
  return listsThe(plugins.slowEffects, strip, place) ? "late" : "missing";
}

const placedEffectsOf = (effects: readonly string[], effectsOn: readonly boolean[], plugins: PluginsView, strip: EffectStrip): PlacedEffect[] =>
  effects.map((id, place) => ({
    place,
    label: labelOf(id, plugins),
    state: effectStateOf(plugins, strip, place),
    on: effectsOn[place] ?? true,
  }));

export const trackStrip = (track: Pick<TrackView, "id">): EffectStrip => ({ strip: "track", track: track.id });

export const MASTER_STRIP: EffectStrip = { strip: "master" };

export const trackChainOf = (track: Pick<TrackView, "id" | "name" | "effects" | "effectsOn">, plugins: PluginsView): EffectChain => ({
  name: track.name,
  effects: placedEffectsOf(track.effects, track.effectsOn, plugins, trackStrip(track)),
});

export const busChainOf = (bus: Pick<BusView, "id" | "name" | "effects" | "effectsOn">, plugins: PluginsView): EffectChain => ({
  name: bus.name,
  effects: placedEffectsOf(bus.effects, bus.effectsOn, plugins, busStrip(bus)),
});

const effectCommand = (command: EditCommand): HandStep => ({ type: "command", command });

export const effectAdded = (of: EffectStrip, id: string): HandStep => effectCommand({ type: "addEffect", of, pluginId: id });

export const effectMovedLast = (of: EffectStrip, place: number, onto: EffectStrip, effectsOnto: number): HandStep =>
  effectCommand({ type: "moveEffect", of, place, onto, toPlace: effectsOnto - (sameStrip(of, onto) ? 1 : 0) });

export const effectSwitched = (of: EffectStrip, place: number, on: boolean): HandStep => effectCommand({ type: "switchEffect", of, place, on });

export const effectRemoved = (of: EffectStrip, place: number): HandStep => effectCommand({ type: "removeEffect", of, place });

const MASTER = "Master";

export const masterChainOf = (project: Pick<ProjectView, "masterEffects" | "masterEffectsOn">, plugins: PluginsView): EffectChain => ({
  name: MASTER,
  effects: placedEffectsOf(project.masterEffects, project.masterEffectsOn, plugins, MASTER_STRIP),
});
