import type { EffectStrip, PluginNotRunning, PluginsView } from "./bridge";
import { sameStrip } from "./strips";

export type NotRunning = PluginNotRunning["state"];

export type PluginState = "running" | NotRunning;

export const pluginStateAt = (plugins: PluginsView, of: EffectStrip, effect?: number): PluginState =>
  plugins.notRunning.find((listed) => listed.effect === effect && sameStrip(listed.of, of))?.state ?? "running";
