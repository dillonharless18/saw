import { isAudioTrack, type FoundPlugin, type HandStep, type PluginsView, type Sound, type SoundView, type TrackView } from "./bridge";

export const RESCAN_PLUGINS = "rescan plugins";
const PLUGIN = "plugin:";

export type SoundChoice = { kind: "sound"; sound: Sound } | { kind: "plugin"; id: string } | { kind: "rescan" };

export const soundValue = (sound: Sound) => sound;

export const pluginValue = (id: string) => `${PLUGIN}${id}`;

export const valueOf = (track: Pick<TrackView, "sound" | "plugin">) =>
  track.plugin === null ? soundValue(track.sound) : pluginValue(track.plugin);

export function choiceOf(value: string): SoundChoice {
  if (value.startsWith(PLUGIN)) return { kind: "plugin", id: value.slice(PLUGIN.length) };
  if (value === RESCAN_PLUGINS) return { kind: "rescan" };
  return { kind: "sound", sound: value };
}

export const pluginLabel = (plugin: FoundPlugin) => `${plugin.name} (${plugin.maker})`;

export const pluginName = (track: Pick<TrackView, "plugin">, plugins: PluginsView) =>
  plugins.found.find((plugin) => plugin.id === track.plugin)?.name ?? track.plugin ?? "";

export const pluginAndSound = (track: Pick<TrackView, "plugin" | "pluginSound">, plugins: PluginsView) =>
  track.pluginSound === null ? pluginName(track, plugins) : `${pluginName(track, plugins)} · ${track.pluginSound}`;

export const pluginAndSoundSpoken = (track: Pick<TrackView, "plugin" | "pluginSound">, plugins: PluginsView) =>
  track.pluginSound === null ? pluginName(track, plugins) : `${pluginName(track, plugins)}, on the sound ${track.pluginSound}`;

export const showsPluginByName = (track: Pick<TrackView, "plugin">, soundMenus: boolean) => !soundMenus && track.plugin !== null;

export const soundOf = (track: Pick<TrackView, "sound">, sounds: readonly SoundView[]) => sounds.find((sound) => sound.id === track.sound);

export const soundNameOf = (track: Pick<TrackView, "sound">, sounds: readonly SoundView[]) => soundOf(track, sounds)?.name ?? track.sound;

export const editsSoundSettings = (track: Pick<TrackView, "plugin" | "soundSettings">) => track.plugin === null && track.soundSettings !== null;

export type SoundLine = "audio" | "menu" | "pluginName" | "soundName";

export function soundLineOf(track: Pick<TrackView, "sound" | "plugin" | "soundSettings">, soundMenus: boolean): SoundLine {
  if (isAudioTrack(track)) return "audio";
  if (showsPluginByName(track, soundMenus)) return "pluginName";
  return !soundMenus && editsSoundSettings(track) ? "soundName" : "menu";
}

export const showsChange = (line: SoundLine) => line === "pluginName" || line === "soundName";

export const isAnotherChoice = (track: Pick<TrackView, "sound" | "plugin">, value: string) => value !== valueOf(track);

export type PluginState = "running" | "starting" | "late" | "missing";

export interface ListedAs {
  starting: boolean;
  missing: boolean;
  late: boolean;
}

export function pluginStateFrom({ starting, missing, late }: ListedAs): PluginState {
  if (starting) return "starting";
  if (!missing) return "running";
  return late ? "late" : "missing";
}

export function pluginStateOf(track: Pick<TrackView, "id" | "plugin">, plugins: PluginsView): PluginState {
  if (track.plugin === null) return "running";
  return pluginStateFrom({ starting: plugins.starting.includes(track.id), missing: plugins.missing.includes(track.id), late: plugins.slowToStart.includes(track.id) });
}

export type NotRunning = Exclude<PluginState, "running">;

export const NOT_RUNNING_WORD: Record<NotRunning, string> = { starting: "starting…", late: "didn't start", missing: "missing" };

export const NOT_RUNNING_SPOKEN: Record<NotRunning, string> = { starting: "starting", late: "did not start", missing: "missing" };

export const ANSWER_ITS_WINDOW =
  "A plugin that shows a window of its own while it loads, such as an update prompt, waits for your answer there. Restart it, then answer that window.";

const labelledAs = (label: string, state: PluginState) => (state === "running" ? label : `${label} (${NOT_RUNNING_WORD[state]})`);

export interface PluginOption {
  id: string;
  label: string;
}

export function pluginOptions(track: Pick<TrackView, "id" | "plugin">, plugins: PluginsView): PluginOption[] {
  const state = pluginStateOf(track, plugins);
  const found = plugins.found.map((plugin) => ({
    id: plugin.id,
    label: plugin.id === track.plugin ? labelledAs(pluginLabel(plugin), state) : pluginLabel(plugin),
  }));
  const own = track.plugin;
  if (own === null || found.some((option) => option.id === own)) return found;
  return [...found, { id: own, label: labelledAs(own, state) }];
}

export const pluginsLine = (plugins: PluginsView): string | null => {
  if (plugins.scanning) return "Looking for plugins…";
  return plugins.found.length === 0 ? "No plugins found" : null;
};

export function soundPicked(track: Pick<TrackView, "id" | "plugin">, sound: Sound): HandStep {
  const command = { type: "setTrackSound", trackId: track.id, sound } as const;
  if (track.plugin === null) return { type: "command", command };
  return { type: "commands", commands: [{ type: "setTrackPlugin", trackId: track.id, pluginId: null }, command] };
}

export const pluginPicked = (track: Pick<TrackView, "id">, id: string): HandStep => ({
  type: "command",
  command: { type: "setTrackPlugin", trackId: track.id, pluginId: id },
});
