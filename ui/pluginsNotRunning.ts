import type { EffectSlot, EffectStrip, PluginNotRunning, PluginsView } from "./bridge";
import { sameStrip } from "./strips";

export type NotRunning = PluginNotRunning["state"];

export type PluginState = "running" | NotRunning;

export const pluginStateAt = (plugins: PluginsView, of: EffectStrip, effect?: number): PluginState =>
  plugins.notRunning.find((listed) => listed.effect === effect && sameStrip(listed.of, of))?.state ?? "running";

const isTheEffect = (listed: PluginNotRunning, of: EffectStrip, place: number, slot: EffectSlot | undefined) =>
  listed.slot === undefined ? listed.effect === place && sameStrip(listed.of, of) : listed.slot === slot;

export const effectStateAt = (plugins: PluginsView, of: EffectStrip, place: number, slot: EffectSlot | undefined): PluginState =>
  plugins.notRunning.find((listed) => isTheEffect(listed, of, place, slot))?.state ?? "running";
