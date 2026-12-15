// Seam: mute, solo and volume on each track, through the UI.
//
// The bridge is faked at the IPC boundary: its `setTrackSetting` plays the
// Rust core, which keeps the setting (saved with the project, not an undo
// step) and has the engine play each track at its level.

import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { trackMenuItem } from "./testing/trackMenu";
import { FADER_END_INSET } from "./Fader";
import type { ProjectView } from "./bridge";
import { createFakeBridge, REST_VOLUME, track } from "./testing/fakeBridge";
import { shownAsEdited } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { click, high, low, onLow, pressKey, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
/** A quiet setting of the fader, well below rest. */
const QUIET = 0.3;
const twoTracks: ProjectView = { ...project, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass")] };

async function renderApp(open: ProjectView = twoTracks) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const muteButton = (name: string) => within(trackList()).getByRole("button", { name: `${name}: mute` });
const soloButton = (name: string) => within(trackList()).getByRole("button", { name: `${name}: solo` });
const fader = (name: string) => within(trackList()).getByRole("slider", { name: `${name}: volume` });
/** Where a fader stands, 0 to 100. */
const position = (name: string) => Number(fader(name).getAttribute("aria-valuenow"));
const isOn = (button: HTMLElement) => (button.getAttribute("aria-pressed") ?? button.getAttribute("aria-checked")) === "true";
/** How wide a fader is taken to be on screen: jsdom lays nothing out, so it is told. */
const FADER_WIDTH = 200;
/** The fader of `name`, laid out from x 0 to `FADER_WIDTH`. */
function laidOut(name: string) {
  const element = fader(name);
  element.getBoundingClientRect = () => ({ left: 0, width: FADER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
/** The x of a position (0 to 100) on a laid-out fader: the thumb's centre stops half a thumb short of each end. */
const at = (steps: number) => ({ clientX: FADER_END_INSET + (steps / 100) * (FADER_WIDTH - 2 * FADER_END_INSET) });
const press = (name: string, steps: number, init: object = {}) =>
  act(async () => {
    fireEvent.mouseDown(laidOut(name), { button: 0, ...at(steps), ...init });
  });
const dragTo = (steps: number) =>
  act(async () => {
    fireEvent.mouseMove(window, { buttons: 1, ...at(steps) });
  });
const letGo = () =>
  act(async () => {
    fireEvent.mouseUp(window);
  });

describe("a track's row", () => {
  it("shows its mute, its solo and its volume as the project has them", async () => {
    await renderApp({ ...project, tracks: [track(SYNTH, "Synth", { muted: true }), track(BASS, "Bass", { soloed: true, volume: QUIET })] });

    expect([isOn(muteButton("Synth")), isOn(soloButton("Synth"))]).toEqual([true, false]);
    expect([isOn(muteButton("Bass")), isOn(soloButton("Bass"))]).toEqual([false, true]);
    // The fader runs from 0 to 100, and rests at its top.
    expect(position("Synth")).toBe(100);
    expect(fader("Synth").getAttribute("aria-valuemax")).toBe("100");
    expect(position("Bass")).toBe(QUIET * 100);
  });

  it("has them in a project with one track too", async () => {
    await renderApp(project);

    expect(muteButton("Synth")).toBeTruthy();
    expect(soloButton("Synth")).toBeTruthy();
    expect(fader("Synth")).toBeTruthy();
  });
});

describe("mute and solo", () => {
  it("ask the core to mute the track, and show it muted", async () => {
    const { bridge, user } = await renderApp();

    await user.click(muteButton("Bass"));

    await waitFor(() => expect(isOn(muteButton("Bass"))).toBe(true));
    expect(bridge.trackSettingCalls).toEqual([{ trackId: BASS, setting: { type: "muted", on: true } }]);
    expect(isOn(muteButton("Synth"))).toBe(false);
  });

  it("unmute on a second click", async () => {
    const { bridge, user } = await renderApp();

    await user.click(muteButton("Bass"));
    await waitFor(() => expect(isOn(muteButton("Bass"))).toBe(true));
    await user.click(muteButton("Bass"));

    await waitFor(() => expect(isOn(muteButton("Bass"))).toBe(false));
    expect(bridge.trackSettingCalls.at(-1)).toEqual({ trackId: BASS, setting: { type: "muted", on: false } });
  });

  it("solo a track, and several at once", async () => {
    const { bridge, user } = await renderApp();

    await user.click(soloButton("Synth"));
    await user.click(soloButton("Bass"));

    await waitFor(() => expect([isOn(soloButton("Synth")), isOn(soloButton("Bass"))]).toEqual([true, true]));
    expect(bridge.trackSettingCalls).toEqual([
      { trackId: SYNTH, setting: { type: "soloed", on: true } },
      { trackId: BASS, setting: { type: "soloed", on: true } },
    ]);
  });
});

describe("the volume fader's readout", () => {
  const readout = (name: string) => within(screen.getByRole("group", { name: `${name}: mix` })).getByText(/dB$/);

  it("reads in dB as Mix's fader does: 0.0 dB as written, −12.0 dB at half the travel and −∞ dB at the bottom", async () => {
    await renderApp({ ...project, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { volume: 0.5 }), track(3, "Pad", { volume: 0 })] });

    expect([readout("Synth"), readout("Bass"), readout("Pad")].map((shown) => shown.textContent)).toEqual(["0.0 dB", "−12.0 dB", "−∞ dB"]);
    expect(["Synth", "Bass", "Pad"].map((name) => fader(name).getAttribute("aria-valuetext"))).toEqual(["0.0 dB", "−12.0 dB", "−∞ dB"]);
  });

  it("follows the keys typed on it in dB", async () => {
    await renderApp({ ...project, tracks: [track(SYNTH, "Synth", { volume: 0.5 })] });
    await click(screen.getByLabelText("Piano roll"), onLow);
    fader("Synth").focus();

    await pressKey("ArrowDown", {}, fader("Synth"));
    expect(readout("Synth").textContent).toBe("−12.4 dB");
    await pressKey("ArrowRight", { shiftKey: true }, fader("Synth"));
    expect(readout("Synth").textContent).toBe("−9.2 dB");
    await pressKey("Home", {}, fader("Synth"));
    expect(readout("Synth").textContent).toBe("−∞ dB");
    await pressKey("End", {}, fader("Synth"));
    expect(readout("Synth").textContent).toBe("0.0 dB");
  });
});

describe("the volume fader", () => {
  it("goes where it is pressed, and asks the core for that position as a fraction", async () => {
    const { bridge } = await renderApp();

    await press("Bass", 30);
    await letGo();

    expect(bridge.trackSettingCalls).toEqual([{ trackId: BASS, setting: { type: "volume", volume: 0.3 } }]);
    expect(position("Bass")).toBe(30);
  });

  it("follows the pointer while it is held, wherever the pointer goes, and stops when it is let go", async () => {
    const { bridge } = await renderApp();

    await press("Bass", 30);
    await dragTo(55);
    // Past either end, it stops at the end.
    await dragTo(140);
    expect(position("Bass")).toBe(100);
    await dragTo(-20);
    expect(position("Bass")).toBe(0);
    await letGo();
    await dragTo(70);

    expect(position("Bass")).toBe(0);
    expect(bridge.trackSettingCalls.at(-1)).toEqual({ trackId: BASS, setting: { type: "volume", volume: 0 } });
  });

  it("shows where it is dragged to at once, and sends the core only the first and the latest position while the core is busy", async () => {
    const { bridge } = await renderApp();
    // The core takes its time over each change.
    const waiting: (() => void)[] = [];
    const answered = bridge.setTrackSetting.bind(bridge);
    bridge.setTrackSetting = async (trackId, setting) => {
      await new Promise<void>((resolve) => waiting.push(resolve));
      return answered(trackId, setting);
    };
    const answer = () => act(async () => waiting.shift()?.());

    await press("Bass", 30);
    await dragTo(40);
    await dragTo(50);
    await dragTo(60);
    expect(position("Bass")).toBe(60);
    // Only the first has gone to the core so far.
    expect(waiting).toHaveLength(1);

    await answer();
    // Then the latest, not the ones in between.
    expect(waiting).toHaveLength(1);
    await answer();
    await letGo();

    expect(bridge.trackSettingCalls.map((call) => call.setting)).toEqual([
      { type: "volume", volume: 0.3 },
      { type: "volume", volume: 0.6 },
    ]);
    expect(position("Bass")).toBe(60);
  });

  it("is not put back to rest by two quick clicks", async () => {
    await renderApp();

    await press("Bass", 30);
    await letGo();
    await press("Bass", 30);
    await letGo();
    fireEvent.doubleClick(fader("Bass"));

    expect(position("Bass")).toBe(30);
  });

  it("takes a press on the outer half of its thumb, at either end", async () => {
    await renderApp();

    // The thumb at rest reaches the very end of the fader.
    await act(async () => {
      fireEvent.mouseDown(laidOut("Bass"), { button: 0, clientX: FADER_WIDTH - 1 });
    });
    await dragTo(40);
    await letGo();
    expect(position("Bass")).toBe(40);

    await act(async () => {
      fireEvent.mouseDown(laidOut("Bass"), { button: 0, clientX: 1 });
    });
    await letGo();
    expect(position("Bass")).toBe(0);
  });

  it("is not moved by a Control-click or the other mouse button, which open a menu", async () => {
    const { bridge } = await renderApp();

    await press("Bass", 30, { ctrlKey: true });
    await dragTo(60);
    await press("Bass", 30, { button: 2 });
    await dragTo(60);

    expect(bridge.trackSettingCalls).toEqual([]);
  });

  it("lets go if the button came up where the app could not see it", async () => {
    await renderApp();
    await press("Bass", 30);

    // The pointer comes back with no button held.
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 0, ...at(70) });
    });
    await dragTo(80);

    expect(position("Bass")).toBe(30);
  });

  it("is let go by the button that pressed it, not by another", async () => {
    await renderApp();
    await press("Bass", 30);

    await act(async () => {
      fireEvent.mouseUp(window, { button: 2 });
    });
    await dragTo(50);

    expect(position("Bass")).toBe(50);
  });

  it("goes back to what the project holds if the core refuses", async () => {
    const { bridge } = await renderApp();
    bridge.refuseTrackSetting = "no";

    await press("Bass", 30);
    await letGo();

    // The bass was at rest, and still is.
    expect(position("Bass")).toBe(100);
  });

  it("goes back to rest on an Option-click", async () => {
    const { bridge } = await renderApp({ ...project, tracks: [track(SYNTH, "Synth", { volume: QUIET })] });

    await press("Synth", 10, { altKey: true });
    await letGo();

    expect(bridge.trackSettingCalls).toEqual([{ trackId: SYNTH, setting: { type: "volume", volume: REST_VOLUME } }]);
    expect(position("Synth")).toBe(100);
  });

  it("moves by the arrow keys when it has the keyboard, a step at a time or ten with Shift, and to its ends with Home and End", async () => {
    const { bridge } = await renderApp({ ...project, tracks: [track(SYNTH, "Synth", { volume: 0.5 })] });
    await click(screen.getByLabelText("Piano roll"), onLow);
    fader("Synth").focus();

    const down = await pressKey("ArrowDown", {}, fader("Synth"));
    expect(position("Synth")).toBe(49);
    await pressKey("ArrowRight", { shiftKey: true }, fader("Synth"));
    expect(position("Synth")).toBe(59);
    await pressKey("Home", {}, fader("Synth"));
    expect(position("Synth")).toBe(0);
    await pressKey("End", {}, fader("Synth"));
    expect(position("Synth")).toBe(100);

    // The arrows were the fader's: the selected note did not move.
    expect(bridge.commands).toEqual([]);
    expect(down.defaultPrevented).toBe(true);
  });

  it("carries on with an edit made after it: the mute is still on once a note is deleted", async () => {
    const { bridge, user } = await renderApp();
    await user.click(muteButton("Bass"));

    await pressKey("a", { metaKey: true });
    await pressKey("Delete");

    expect(bridge.commands).toHaveLength(1);
    expect(isOn(muteButton("Bass"))).toBe(true);
  });
});

describe("mute, solo and volume as changes", () => {
  it("are not edits: nothing is sent as a command, and the notes selection stays", async () => {
    const { bridge, user } = await renderApp();
    await click(screen.getByLabelText("Piano roll"), onLow);

    await user.click(muteButton("Bass"));
    await press("Bass", 50);
    await letGo();

    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("mark the project as having changes to save", async () => {
    const { user } = await renderApp();
    expect(shownAsEdited()).toBe(false);

    await user.click(muteButton("Bass"));

    await waitFor(() => expect(shownAsEdited()).toBe(true));
  });

  it("do not change which track is showing", async () => {
    const { user } = await renderApp();

    await user.click(muteButton("Bass"));
    await user.click(soloButton("Bass"));

    expect(within(trackList()).getByRole("button", { current: true }).textContent).toBe("Synth");
  });

  it("give the keyboard back after a click, so the app's keys work straight after", async () => {
    const { bridge, user } = await renderApp();

    await user.click(muteButton("Synth"));
    await pressKey("a", { metaKey: true }, document.activeElement ?? undefined);
    await pressKey("Delete", {}, document.activeElement ?? undefined);

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low), ref(high)] }]);
  });

  it("say why if the core refuses", async () => {
    const { bridge, user } = await renderApp();
    bridge.refuseTrackSetting = "there is no track 2";

    await user.click(muteButton("Bass"));

    expect((await screen.findByRole("alert")).textContent).toBe("Could not change the track: there is no track 2");
    expect(isOn(muteButton("Bass"))).toBe(false);
  });
});

describe("the switches for other tracks' notes", () => {
  const allSwitch = () => within(trackList()).getByRole("button", { name: "Show other tracks" });
  const onOthers = (name: string) => trackMenuItem(name, "On others");
  const othersHere = (name: string) => trackMenuItem(name, "Others here");

  it("are the project's own settings now: each change is asked of the core, which saves it", async () => {
    const { bridge, user } = await renderApp();

    await user.click(onOthers("Bass"));
    await user.click(othersHere("Synth"));
    await user.click(allSwitch());

    await waitFor(() => expect(isOn(allSwitch())).toBe(false));
    expect(bridge.trackSettingCalls).toEqual([
      { trackId: BASS, setting: { type: "shownOnOthers", on: false } },
      { trackId: SYNTH, setting: { type: "showsOthers", on: false } },
    ]);
    expect(bridge.othersShownCalls).toEqual([false]);
    await waitFor(() => expect(shownAsEdited()).toBe(true));
  });

  it("come with the project that is opened, as it was saved", async () => {
    await renderApp({
      ...project,
      othersShown: false,
      tracks: [track(SYNTH, "Synth", { showsOthers: false }), track(BASS, "Bass", { shownOnOthers: false })],
    });

    expect(isOn(allSwitch())).toBe(false);
    expect([isOn(onOthers("Synth")), isOn(othersHere("Synth"))]).toEqual([true, false]);
    expect([isOn(onOthers("Bass")), isOn(othersHere("Bass"))]).toEqual([false, true]);
  });
});
