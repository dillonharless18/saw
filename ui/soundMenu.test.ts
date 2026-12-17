import { describe, expect, it } from "vitest";

import type { PluginsView } from "./bridge";
import { RESCAN_PLUGINS, choiceOf, pluginOptions, pluginStateOf, pluginsLine, pluginValue, soundPicked, soundValue, valueOf } from "./soundMenu";

const DLS = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };
const CHOIR = "au:aumu:choi:none";
const found: PluginsView = { scanning: false, found: [DLS], effects: [], notRunning: [] };

describe("the sound menu", () => {
  it("holds a track's plugin when it has one, and its built-in sound when not", () => {
    expect(valueOf({ sound: "synth", plugin: null })).toBe("synth");
    expect(valueOf({ sound: "synth", plugin: DLS.id })).toBe("plugin:au:aumu:dls :appl");
  });

  it("reads back what was picked, a plugin's id keeping its colons", () => {
    expect(choiceOf(soundValue("bass"))).toEqual({ kind: "sound", sound: "bass" });
    expect(choiceOf(pluginValue(DLS.id))).toEqual({ kind: "plugin", id: DLS.id });
    expect(choiceOf(RESCAN_PLUGINS)).toEqual({ kind: "rescan" });
  });

  it("lists the plugins found by name and maker", () => {
    expect(pluginOptions({ id: 1, plugin: null }, found)).toEqual([{ id: DLS.id, label: "DLSMusicDevice (Apple)" }]);
  });

  it("marks a track's own plugin as starting, or as not started in time, in place of missing", () => {
    expect(pluginOptions({ id: 1, plugin: DLS.id }, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, state: "late" }] })).toEqual([{ id: DLS.id, label: "DLSMusicDevice (Apple) (didn't start)" }]);
    expect(pluginOptions({ id: 1, plugin: CHOIR }, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, state: "starting" }] }).at(-1)).toEqual({ id: CHOIR, label: `${CHOIR} (starting…)` });
  });

  it("tells a track's plugin running, starting, late or missing, as listed for the track itself", () => {
    const track = { id: 1, plugin: CHOIR };
    expect(pluginStateOf(track, found)).toBe("running");
    expect(pluginStateOf({ id: 1, plugin: null }, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, state: "missing" }] })).toBe("running");
    expect(pluginStateOf(track, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, state: "missing" }] })).toBe("missing");
    expect(pluginStateOf(track, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, state: "late" }] })).toBe("late");
    expect(pluginStateOf(track, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, state: "starting" }] })).toBe("starting");
    expect(pluginStateOf(track, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, effect: 0, state: "missing" }] })).toBe("running");
    expect(pluginStateOf(track, { ...found, notRunning: [{ of: { strip: "track", track: 2 }, state: "missing" }] })).toBe("running");
  });

  it("lists a track's own plugin even when the scan did not find it, marked missing once it fails to load", () => {
    expect(pluginOptions({ id: 1, plugin: CHOIR }, found).at(-1)).toEqual({ id: CHOIR, label: CHOIR });
    expect(pluginOptions({ id: 1, plugin: CHOIR }, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, state: "missing" }] }).at(-1)).toEqual({ id: CHOIR, label: `${CHOIR} (missing)` });
    expect(pluginOptions({ id: 1, plugin: DLS.id }, { ...found, notRunning: [{ of: { strip: "track", track: 1 }, state: "missing" }] })).toEqual([{ id: DLS.id, label: "DLSMusicDevice (Apple) (missing)" }]);
  });

  it("says when a scan is running or found nothing", () => {
    expect(pluginsLine({ ...found, scanning: true })).toBe("Looking for plugins…");
    expect(pluginsLine({ ...found, found: [] })).toBe("No plugins found");
    expect(pluginsLine(found)).toBeNull();
  });

  it("picks a built-in sound in one step that also clears the track's plugin", () => {
    expect(soundPicked({ id: 2, plugin: null }, "bass")).toEqual({ type: "command", command: { type: "setTrackSound", trackId: 2, sound: "bass" } });
    expect(soundPicked({ id: 2, plugin: DLS.id }, "bass")).toEqual({
      type: "commands",
      commands: [
        { type: "setTrackPlugin", trackId: 2, pluginId: null },
        { type: "setTrackSound", trackId: 2, sound: "bass" },
      ],
    });
  });
});
