// Seam: mute, solo and volume on each track, through the UI.
//
// The bridge is faked at the IPC boundary: its `setTrackSetting` plays the
// Rust core, which keeps the setting (saved with the project, not an undo
// step) and has the engine play each track at its level.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge, REST_VOLUME, track } from "./testing/fakeBridge";
import { shownAsEdited } from "./testing/projectTitle";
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
  render(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const muteButton = (name: string) => within(trackList()).getByRole("button", { name: `${name}: mute` });
const soloButton = (name: string) => within(trackList()).getByRole("button", { name: `${name}: solo` });
const fader = (name: string) => within(trackList()).getByRole("slider", { name: `${name}: volume` }) as HTMLInputElement;
const isOn = (button: HTMLElement) => button.getAttribute("aria-pressed") === "true";
/** Move a fader to `position` (0 to 100), as dragging it does. */
const moveFader = (name: string, position: number) =>
  act(async () => {
    fireEvent.change(fader(name), { target: { value: String(position) } });
  });

describe("a track's row", () => {
  it("shows its mute, its solo and its volume as the project has them", async () => {
    await renderApp({ ...project, tracks: [track(SYNTH, "Synth", { muted: true }), track(BASS, "Bass", { soloed: true, volume: QUIET })] });

    expect([isOn(muteButton("Synth")), isOn(soloButton("Synth"))]).toEqual([true, false]);
    expect([isOn(muteButton("Bass")), isOn(soloButton("Bass"))]).toEqual([false, true]);
    // The fader runs from 0 to 100, and rests at its top.
    expect(fader("Synth").value).toBe("100");
    expect(fader("Synth").max).toBe("100");
    expect(fader("Bass").value).toBe(String(QUIET * 100));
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

    expect(bridge.trackSettingCalls).toEqual([{ trackId: BASS, setting: { type: "muted", on: true } }]);
    expect(isOn(muteButton("Bass"))).toBe(true);
    expect(isOn(muteButton("Synth"))).toBe(false);
  });

  it("unmute on a second click", async () => {
    const { bridge, user } = await renderApp();

    await user.click(muteButton("Bass"));
    await user.click(muteButton("Bass"));

    expect(bridge.trackSettingCalls.at(-1)).toEqual({ trackId: BASS, setting: { type: "muted", on: false } });
    expect(isOn(muteButton("Bass"))).toBe(false);
  });

  it("solo a track, and several at once", async () => {
    const { bridge, user } = await renderApp();

    await user.click(soloButton("Synth"));
    await user.click(soloButton("Bass"));

    expect(bridge.trackSettingCalls).toEqual([
      { trackId: SYNTH, setting: { type: "soloed", on: true } },
      { trackId: BASS, setting: { type: "soloed", on: true } },
    ]);
    expect([isOn(soloButton("Synth")), isOn(soloButton("Bass"))]).toEqual([true, true]);
  });
});

describe("the volume fader", () => {
  it("asks the core for the position it is moved to, as a fraction", async () => {
    const { bridge } = await renderApp();

    await moveFader("Bass", 30);

    expect(bridge.trackSettingCalls).toEqual([{ trackId: BASS, setting: { type: "volume", volume: 0.3 } }]);
    expect(fader("Bass").value).toBe("30");
  });

  it("shows where it was dragged to straight away, without waiting to hear back from the core", async () => {
    const { bridge } = await renderApp();
    // The core is slow to answer.
    let answer = () => {};
    const answered = bridge.setTrackSetting.bind(bridge);
    bridge.setTrackSetting = async (trackId, setting) => {
      await new Promise<void>((resolve) => (answer = resolve));
      return answered(trackId, setting);
    };

    fireEvent.pointerDown(fader("Bass"));
    fireEvent.change(fader("Bass"), { target: { value: "30" } });

    expect(fader("Bass").value).toBe("30");
    // Once it is let go and the core has answered, it shows what the core holds.
    fireEvent.pointerUp(fader("Bass"));
    await act(async () => answer());
    expect(fader("Bass").value).toBe("30");
  });

  it("carries on with an edit made after it: the mute is still on once a note is deleted", async () => {
    const { bridge, user } = await renderApp();
    await user.click(muteButton("Bass"));

    await pressKey("a", { metaKey: true });
    await pressKey("Delete");

    expect(bridge.commands).toHaveLength(1);
    expect(isOn(muteButton("Bass"))).toBe(true);
  });

  it("goes back to rest on a double-click", async () => {
    const { bridge, user } = await renderApp({ ...project, tracks: [track(SYNTH, "Synth", { volume: QUIET })] });

    await user.dblClick(fader("Synth"));

    expect(bridge.trackSettingCalls.at(-1)).toEqual({ trackId: SYNTH, setting: { type: "volume", volume: REST_VOLUME } });
    expect(fader("Synth").value).toBe("100");
  });

  it("keeps the arrow keys while it has the keyboard, and does not move the selected notes", async () => {
    const { bridge } = await renderApp();
    await click(screen.getByLabelText("Piano roll"), onLow);
    fader("Bass").focus();

    const event = await pressKey("ArrowUp", {}, fader("Bass"));

    expect(bridge.commands).toEqual([]);
    // Left to the slider, which moves itself.
    expect(event.defaultPrevented).toBe(false);
  });
});

describe("mute, solo and volume as changes", () => {
  it("are not edits: nothing is sent as a command, and the notes selection stays", async () => {
    const { bridge, user } = await renderApp();
    await click(screen.getByLabelText("Piano roll"), onLow);

    await user.click(muteButton("Bass"));
    await moveFader("Bass", 50);

    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("mark the project as having changes to save", async () => {
    const { user } = await renderApp();
    expect(shownAsEdited()).toBe(false);

    await user.click(muteButton("Bass"));

    expect(shownAsEdited()).toBe(true);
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

    expect(screen.getByRole("alert").textContent).toBe("Could not change the track: there is no track 2");
    expect(isOn(muteButton("Bass"))).toBe(false);
  });
});

describe("the switches for other tracks' notes", () => {
  const allSwitch = () => within(trackList()).getByRole("button", { name: "Show other tracks" });
  const onOthers = (name: string) => within(trackList()).getByRole("button", { name: `${name}: on others` });
  const othersHere = (name: string) => within(trackList()).getByRole("button", { name: `${name}: others here` });

  it("are the project's own settings now: each change is asked of the core, which saves it", async () => {
    const { bridge, user } = await renderApp();

    await user.click(onOthers("Bass"));
    await user.click(othersHere("Synth"));
    await user.click(allSwitch());

    expect(bridge.trackSettingCalls).toEqual([
      { trackId: BASS, setting: { type: "shownOnOthers", on: false } },
      { trackId: SYNTH, setting: { type: "showsOthers", on: false } },
    ]);
    expect(bridge.othersShownCalls).toEqual([false]);
    expect(shownAsEdited()).toBe(true);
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
