import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { PluginsView, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const DLS = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };
const NOT_INSTALLED = "au:aumu:choi:none";
const found: PluginsView = { scanning: false, found: [DLS], effects: [], missing: [], missingEffects: [], missingMasterEffects: [] };
const track = project.tracks[0];

const playing = (plugin: string | null): ProjectView => ({
  ...project,
  soundMenus: true,
  tracks: project.tracks.map((each, index) => (index === 0 ? { ...each, plugin } : each)),
});

const withMenus: ProjectView = { ...project, soundMenus: true };

async function renderApp(open: ProjectView = withMenus, plugins: PluginsView = found) {
  const bridge = createFakeBridge(open);
  bridge.pluginsView = plugins;
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const soundMenu = () => screen.getByRole("combobox", { name: `${track.name}: sound` }) as HTMLSelectElement;
const pluginsGroup = () => soundMenu().querySelector("optgroup[label='Plugins']") as HTMLElement;
const pluginLines = () => [...pluginsGroup().querySelectorAll("option")].map((option) => option.textContent);

describe("picking a plugin for a track", () => {
  it("lists the plugins the scan found under Plugins, below the built-in sounds", async () => {
    await renderApp();

    expect(pluginLines()).toEqual(["DLSMusicDevice (Apple)", "Rescan plugins"]);
    expect(soundMenu().options[soundMenu().options.length - 1].parentElement).toBe(pluginsGroup());
  });

  it("sets the track's instrument as one edit", async () => {
    const { bridge, user } = await renderApp();

    await user.selectOptions(soundMenu(), "DLSMusicDevice (Apple)");

    expect(bridge.commands).toEqual([{ type: "setTrackPlugin", trackId: track.id, pluginId: DLS.id }]);
    expect(bridge.batches).toEqual([]);
  });

  it("clears the plugin when a built-in sound is picked, with the sound, as one edit", async () => {
    const { bridge, user } = await renderApp(playing(DLS.id));
    expect(soundMenu().value).toBe(`plugin:${DLS.id}`);
    const bass = project.sounds.find((sound) => sound.id === "bass");

    await user.selectOptions(soundMenu(), bass?.name ?? "");

    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([
      [
        { type: "setTrackPlugin", trackId: track.id, pluginId: null },
        { type: "setTrackSound", trackId: track.id, sound: "bass" },
      ],
    ]);
  });

  it("rescans from the menu without changing the track", async () => {
    const { bridge, user } = await renderApp();

    await user.selectOptions(soundMenu(), "Rescan plugins");

    expect(bridge.rescanPluginsCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
    expect(await within(pluginsGroup()).findByText("Looking for plugins…")).toBeTruthy();
    expect(soundMenu().value).toBe(track.sound);
  });

  it("shows what a finished scan found", async () => {
    const { bridge } = await renderApp(withMenus, { scanning: true, found: [], effects: [], missing: [], missingEffects: [], missingMasterEffects: [] });
    expect(pluginLines()).toEqual(["Looking for plugins…", "Rescan plugins"]);

    act(() => bridge.changePlugins(found));

    expect(pluginLines()).toEqual(["DLSMusicDevice (Apple)", "Rescan plugins"]);
  });

  it("keeps a finished scan's news over an older answer to the first ask", async () => {
    const bridge = createFakeBridge(withMenus);
    let answer: (plugins: PluginsView) => void = () => {};
    bridge.plugins = () => new Promise((resolve) => (answer = resolve));
    const provider = createScriptedProvider();
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);

    act(() => bridge.changePlugins(found));
    await act(async () => answer({ scanning: true, found: [], effects: [], missing: [], missingEffects: [], missingMasterEffects: [] }));

    expect(pluginLines()).toEqual(["DLSMusicDevice (Apple)", "Rescan plugins"]);
  });
});

describe("a plugin track's head", () => {
  it("puts Open plugin and Plugin missing on a line of their own, under the sound menu, so the menus line keeps its room for the plugin's name", async () => {
    const { bridge } = await renderApp(playing(NOT_INSTALLED));
    const open = screen.getByRole("button", { name: `${track.name}: open plugin` });
    expect(open.closest(".track-plugin-row")).not.toBeNull();
    expect(open.closest(".track-head")).toBeNull();
    expect(soundMenu().closest(".track-menus")).not.toBeNull();

    act(() => bridge.changePlugins({ ...found, missing: [track.id] }));

    const missing = await screen.findByRole("status", { name: `${track.name}: plugin missing` });
    expect(missing.closest(".track-plugin-row")).not.toBeNull();
    expect(missing.closest(".track-head")).toBeNull();
  });
});

describe("a missing plugin", () => {
  it("shows on its track in place of Open plugin, and stays the track's pick", async () => {
    const { bridge } = await renderApp(playing(NOT_INSTALLED));
    expect(screen.getByRole("button", { name: `${track.name}: open plugin` })).toBeTruthy();

    act(() => bridge.changePlugins({ ...found, missing: [track.id] }));

    await waitFor(() => expect(screen.getByRole("status", { name: `${track.name}: plugin missing` }).textContent).toBe("Plugin missing"));
    expect(screen.queryByRole("button", { name: `${track.name}: open plugin` })).toBeNull();
    expect(soundMenu().value).toBe(`plugin:${NOT_INSTALLED}`);
    expect(pluginLines()).toContain(`${NOT_INSTALLED} (missing)`);
  });
});

describe("changing a plugin track's sound, while it shows its plugin's name", () => {
  const byName = (plugin: string): ProjectView => ({ ...playing(plugin), soundMenus: false });
  const change = () => screen.getByRole("combobox", { name: `${track.name}: change sound` }) as HTMLSelectElement;

  it("clears the plugin when a built-in sound is picked in Change, with the sound, as one edit", async () => {
    const { bridge, user } = await renderApp(byName(DLS.id));
    const bass = project.sounds.find((sound) => sound.id === "bass");

    await user.selectOptions(change(), bass?.name ?? "");

    expect(bridge.batches).toEqual([
      [
        { type: "setTrackPlugin", trackId: track.id, pluginId: null },
        { type: "setTrackSound", trackId: track.id, sound: "bass" },
      ],
    ]);
  });

  it("rescans from Change without changing the track", async () => {
    const { bridge, user } = await renderApp(byName(DLS.id));

    await user.selectOptions(change(), "Rescan plugins");

    expect(bridge.rescanPluginsCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });

  it("shows a missing plugin as missing by its name, and Change still offers it", async () => {
    const { bridge } = await renderApp(byName(NOT_INSTALLED));

    act(() => bridge.changePlugins({ ...found, missing: [track.id] }));

    expect((await screen.findByRole("status", { name: `${track.name}: plugin ${NOT_INSTALLED} missing` })).textContent).toBe(`${NOT_INSTALLED} (missing)`);
    expect([...change().options].map((option) => option.textContent)).toContain(`${NOT_INSTALLED} (missing)`);
  });
});
