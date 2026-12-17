import type { EffectStrip, PluginNotRunning, PluginsView } from "./bridge";

export type NotRunning = PluginNotRunning["state"];

export type PluginState = "running" | NotRunning;

const stripKey = (strip: EffectStrip): string => {
  if (strip.strip === "track") return `track ${strip.track}`;
  if (strip.strip === "bus") return `bus ${strip.bus}`;
  return "master";
};

export const sameStrip = (one: EffectStrip, other: EffectStrip): boolean => stripKey(one) === stripKey(other);

export const pluginStateAt = (plugins: PluginsView, of: EffectStrip, effect?: number): PluginState =>
  plugins.notRunning.find((listed) => listed.effect === effect && sameStrip(listed.of, of))?.state ?? "running";
