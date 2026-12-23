import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { AUDIO, type FoundEffect, type PluginsView, type ProjectView, type TrackView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const LOWPASS: FoundEffect = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter", drawn: false };
const DELAY: FoundEffect = { id: "au:aufx:dely:appl", name: "AUDelay", maker: "Apple", kind: "Delay", drawn: false };
const PLATE: FoundEffect = { id: "au:aufx:Plat:ACME", name: "Plate", maker: "ACME", kind: "Reverb", drawn: false };
const HALL: FoundEffect = { id: "au:aufx:Hall:ACME", name: "Hall", maker: "ACME", kind: "Reverb", drawn: false };
const TAPE: FoundEffect = { id: "au:aufx:Tape:ACME", name: "Tape", maker: "ACME", kind: "Other", drawn: false };
const NOT_INSTALLED = "au:aufx:vrb1:none";
const NEW = "{Meta>}n{/Meta}";
const UNDO = "{Meta>}z{/Meta}";
const found: PluginsView = { scanning: false, found: [], effects: [LOWPASS, DELAY], notRunning: [] };
const track = project.tracks[0];

const withTrack = (changed: Partial<TrackView>): ProjectView => ({
  ...project,
  tracks: project.tracks.map((each, index) => (index === 0 ? { ...each, ...changed } : each)),
});

const through = (...effects: string[]) => withTrack({ effects, effectsOn: effects.map(() => true) });

async function renderApp(open: ProjectView = project, plugins: PluginsView = found) {
  const bridge = createFakeBridge(open);
  bridge.pluginsView = plugins;
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const effectsMenu = () => screen.getByRole("combobox", { name: `${track.name}: add an effect` }) as HTMLSelectElement;
const menuLines = () => [...effectsMenu().querySelectorAll("option")].map((option) => option.textContent);
const menuGroups = () =>
  [...effectsMenu().querySelectorAll("optgroup")].map((group) => [group.label, [...group.querySelectorAll("option")].map((option) => option.textContent)]);
const effectsList = () => screen.getByRole("list", { name: `${track.name}: effects` });
const effectLines = () => within(effectsList()).getAllByRole("listitem");
const button = (name: string) => screen.getByRole("button", { name: `${track.name}: ${name}` });

describe("the Effects menu on a track's row", () => {
  it("lists the effects the scan found grouped by kind, then Rescan plugins, under a heading that adds nothing", async () => {
    await renderApp();

    expect(menuLines()).toEqual(["Effects…", "AUDelay (Apple)", "AULowpass (Apple)", "Rescan plugins"]);
    expect(menuGroups()).toEqual([
      ["Delay", ["AUDelay (Apple)"]],
      ["Filter", ["AULowpass (Apple)"]],
    ]);
    expect(effectsMenu().value).toBe("");
  });

  it("shows each kind that has effects as a group in the kinds' order, Other last, each effect by name and maker", async () => {
    await renderApp(project, { ...found, effects: [TAPE, PLATE, LOWPASS, HALL, DELAY] });

    expect(menuGroups()).toEqual([
      ["Delay", ["AUDelay (Apple)"]],
      ["Reverb", ["Plate (ACME)", "Hall (ACME)"]],
      ["Filter", ["AULowpass (Apple)"]],
      ["Other", ["Tape (ACME)"]],
    ]);
  });

  it("adds the effect picked at the end of the track's chain as one edit that one undo takes back, and goes back to its heading", async () => {
    const { bridge, user } = await renderApp(through(LOWPASS.id));

    await user.selectOptions(effectsMenu(), "AUDelay (Apple)");

    expect(bridge.commands).toEqual([{ type: "addEffect", of: { strip: "track", track: track.id }, pluginId: DELAY.id }]);
    expect(bridge.batches).toEqual([]);
    expect(effectsMenu().value).toBe("");
    await user.keyboard(UNDO);
    expect(bridge.undoCalls).toBe(1);
  });

  it("says while a scan runs, or when none was found, and rescans from the menu", async () => {
    const { bridge, user } = await renderApp(project, { ...found, effects: [] });
    expect(menuLines()).toEqual(["Effects…", "No effects found", "Rescan plugins"]);

    await user.selectOptions(effectsMenu(), "Rescan plugins");

    expect(bridge.rescanPluginsCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
    await waitFor(() => expect(menuLines()).toEqual(["Effects…", "Looking for plugins…", "Rescan plugins"]));
  });

  it("is on an audio track's row too", async () => {
    const vocals: TrackView = { ...track, id: 99, name: "Vocals", sound: AUDIO, clips: [] };
    await renderApp({ ...project, tracks: [...project.tracks, vocals] });

    const menu = screen.getByRole("combobox", { name: "Vocals: add an effect" });
    expect([...menu.querySelectorAll("option")].map((option) => option.textContent)).toContain("AULowpass (Apple)");
  });
});

describe("the effects on a track", () => {
  it("are listed in order by name, each with Open and Remove", async () => {
    await renderApp(through(LOWPASS.id, DELAY.id));

    expect(effectLines().map((line) => line.querySelector(".track-effect-name")?.textContent)).toEqual(["AULowpass (Apple)", "AUDelay (Apple)"]);
    expect(button("open effect 2, AUDelay (Apple)")).toBeTruthy();
    expect(button("remove effect 1, AULowpass (Apple)")).toBeTruthy();
  });

  it("are not listed on a track with none", async () => {
    await renderApp();

    expect(screen.queryByRole("list", { name: `${track.name}: effects` })).toBeNull();
  });

  it("open each in its own window by its place", async () => {
    const { bridge, user } = await renderApp(through(LOWPASS.id, DELAY.id));

    await user.click(button("open effect 2, AUDelay (Apple)"));

    expect(bridge.openEffectWindowCalls).toEqual([[{ strip: "track", track: track.id }, 1]]);
  });

  it("say why a window cannot open", async () => {
    const { bridge, user } = await renderApp(through(DELAY.id));
    bridge.openEffectWindow = async () => {
      throw "The effect's window could not open: this Audio Unit offers no window";
    };

    await user.click(button("open effect 1, AUDelay (Apple)"));

    expect(await screen.findByRole("alert")).toHaveProperty("textContent", "The effect's window could not open: this Audio Unit offers no window");
  });

  it("come off one at a time by place, each as one edit that one undo takes back, even where one plugin is there twice", async () => {
    const { bridge, user } = await renderApp(through(DELAY.id, DELAY.id));

    await user.click(button("remove effect 2, AUDelay (Apple)"));

    expect(bridge.commands).toEqual([{ type: "removeEffect", of: { strip: "track", track: track.id }, place: 1 }]);
    expect(bridge.batches).toEqual([]);
    await user.keyboard(UNDO);
    expect(bridge.undoCalls).toBe(1);
  });

  it("each have a lit On switch, and one switched off is dimmed with its switch unlit", async () => {
    await renderApp(withTrack({ effects: [LOWPASS.id, DELAY.id], effectsOn: [true, false] }));

    expect(button("switch effect 1, AULowpass (Apple)").getAttribute("aria-pressed")).toBe("true");
    expect(button("switch effect 2, AUDelay (Apple)").getAttribute("aria-pressed")).toBe("false");
    expect(effectLines().map((line) => line.classList.contains("is-off"))).toEqual([false, true]);
    expect(button("switch effect 2, AUDelay (Apple)").title).toBe("AUDelay (Apple) is off: Synth is heard without it, and as late as with it. Click to switch it on.");
  });

  it("switch off and on by place, each as one edit that one undo takes back", async () => {
    const off = withTrack({ effects: [LOWPASS.id, DELAY.id], effectsOn: [true, false] });
    const { bridge, user } = await renderApp(off);

    await user.click(button("switch effect 1, AULowpass (Apple)"));
    await user.click(button("switch effect 2, AUDelay (Apple)"));

    expect(bridge.commands).toEqual([
      { type: "switchEffect", of: { strip: "track", track: track.id }, place: 0, on: false },
      { type: "switchEffect", of: { strip: "track", track: track.id }, place: 1, on: true },
    ]);
    expect(bridge.batches).toEqual([]);
    await user.keyboard(UNDO);
    expect(bridge.undoCalls).toBe(1);
  });

  it("show one that is missing as missing, in place of Open, and keep its Remove", async () => {
    const { bridge } = await renderApp(through(NOT_INSTALLED, DELAY.id));
    expect(button(`open effect 1, ${NOT_INSTALLED}`)).toBeTruthy();

    act(() => bridge.changePlugins({ ...found, notRunning: [{ of: { strip: "track", track: track.id }, effect: 0, state: "missing" }] }));

    const missing = await screen.findByRole("status", { name: `${track.name}: effect 1, ${NOT_INSTALLED}, missing` });
    expect(missing.textContent).toBe("Missing");
    expect(missing.title).toMatch(/not installed or could not load/);
    expect(screen.queryByRole("button", { name: `${track.name}: open effect 1, ${NOT_INSTALLED}` })).toBeNull();
    expect(button(`remove effect 1, ${NOT_INSTALLED}`)).toBeTruthy();
    expect(button("open effect 2, AUDelay (Apple)")).toBeTruthy();
  });

  it("offer Restart beside one that is missing, which restarts its track's plugins", async () => {
    const { bridge, user } = await renderApp(through(NOT_INSTALLED, DELAY.id));
    act(() => bridge.changePlugins({ ...found, notRunning: [{ of: { strip: "track", track: track.id }, effect: 0, state: "missing" }] }));

    await user.click(await screen.findByRole("button", { name: `${track.name}: restart effect 1, ${NOT_INSTALLED}` }));

    expect(bridge.restartPluginCalls).toEqual([{ strip: "track", track: track.id }]);
  });

  it("say SAW is waiting for one still starting, that a window of its own may need an answer, and offer neither Open nor Restart", async () => {
    const { bridge } = await renderApp(through(LOWPASS.id, DELAY.id));
    act(() => bridge.changePlugins({ ...found, notRunning: [{ of: { strip: "track", track: track.id }, effect: 0, state: "starting" }] }));

    const starting = await screen.findByRole("status", { name: `${track.name}: effect 1, AULowpass (Apple), starting` });
    expect(starting.textContent).toBe("Starting…");
    expect(starting.title).toMatch(/SAW is waiting for AULowpass \(Apple\) to start.*window of its own.*waiting for your answer/);
    expect(screen.queryByRole("button", { name: `${track.name}: open effect 1, AULowpass (Apple)` })).toBeNull();
    expect(screen.queryByRole("button", { name: `${track.name}: restart effect 1, AULowpass (Apple)` })).toBeNull();
  });

  it("say one took too long to start, not that it is not installed, and offer Restart", async () => {
    const { bridge } = await renderApp(through(LOWPASS.id, DELAY.id));
    const late = { of: { strip: "track", track: track.id }, effect: 0 } as const;
    act(() => bridge.changePlugins({ ...found, notRunning: [{ ...late, state: "late" }] }));

    const shown = await screen.findByRole("status", { name: `${track.name}: effect 1, AULowpass (Apple), did not start` });
    expect(shown.textContent).toBe("Didn't start");
    expect(shown.title).toMatch(/took too long to start.*Restart it, then answer that window/);
    expect(shown.title).not.toMatch(/not installed/);
    expect(button("restart effect 1, AULowpass (Apple)")).toBeTruthy();
  });
});

describe("leaving a project whose only plugins are effects", () => {
  it("settles their windows first, so a change made there is counted", async () => {
    const { bridge, user } = await renderApp(through(DELAY.id));

    await user.keyboard(NEW);

    await waitFor(() => expect(bridge.settleBeforeLeavingCalls).toBe(1));
  });
});
