import type { EffectSlotId, EffectStrip, PluginNotRunning, PluginsView } from "./bridge";
import { sameStrip } from "./strips";

export type NotRunning = PluginNotRunning["state"];

export type PluginState = "running" | NotRunning;

export const instrumentStateOf = (plugins: PluginsView, of: EffectStrip): PluginState =>
  plugins.notRunning.find((listed) => listed.effect === undefined && sameStrip(listed.of, of))?.state ?? "running";

const toldBySlot = (plugins: PluginsView, slot: EffectSlotId | undefined) => (slot === undefined ? undefined : plugins.notRunning.find((listed) => listed.slot === slot));

const toldByPlace = (plugins: PluginsView, of: EffectStrip, place: number) =>
  plugins.notRunning.find((listed) => listed.slot === undefined && listed.effect === place && sameStrip(listed.of, of));

export const effectStateAt = (plugins: PluginsView, of: EffectStrip, place: number, slot: EffectSlotId | undefined): PluginState =>
  (toldBySlot(plugins, slot) ?? toldByPlace(plugins, of, place))?.state ?? "running";
