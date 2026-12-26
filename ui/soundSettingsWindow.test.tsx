import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { SLIDER_END_INSET } from "./Slider";
import type { LiveSetting, ProjectView, SoundSettings } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { SOUNDS } from "./testing/fakeSounds";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const FLUTE = 1;
const DRUMS = 2;
const KEYS = 3;
const SLIDER_WIDTH = 214;
const flute = SOUNDS.find((sound) => sound.id === "flute")?.defaults as SoundSettings;

const band = (fluteSettings: SoundSettings = flute, soundMenus = false): ProjectView => ({
  ...project,
  soundMenus,
  tracks: [
    track(FLUTE, "Flute", { sound: "flute", soundSettings: fluteSettings }),
    track(DRUMS, "Drums", { sound: "drums" }),
    track(KEYS, "Keys", { plugin: "com.example.keys" }),
  ],
});

async function renderApp(open: ProjectView = band()) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const theWindow = () => screen.getByRole("dialog", { name: "Flute: sound settings" });
const noWindow = () => screen.queryByRole("dialog", { name: "Flute: sound settings" });
const slider = (label: string) => within(theWindow()).getByRole("slider", { name: `Flute: ${label}` });
const defaultButton = (label: string) => within(theWindow()).getByRole("button", { name: `${label}: back to default` }) as HTMLButtonElement;
const wholeDefault = () => within(theWindow()).getByRole("button", { name: "Back to default" }) as HTMLButtonElement;

function laidOut(element: HTMLElement) {
  element.getBoundingClientRect = () => ({ left: 0, width: SLIDER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
const at = (position: number, steps: number) => ({
  clientX: SLIDER_END_INSET + (position / steps) * (SLIDER_WIDTH - 2 * SLIDER_END_INSET),
});

async function dragBreathThrough(...percents: number[]) {
  const [first, ...rest] = percents;
  await act(async () => {
    fireEvent.mouseDown(laidOut(slider("Breath")), { button: 0, ...at(first, 100) });
  });
  for (const percent of rest) {
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, ...at(percent, 100) });
    });
  }
  await act(async () => {
    fireEvent.mouseUp(window, { button: 0 });
  });
}

const breathsSent = (calls: LiveSetting[]) => calls.map((call) => (call.type === "soundSettings" ? call.settings?.breath : null));

async function openByName(user: ReturnType<typeof userEvent.setup>) {
  await user.click(within(trackList()).getByRole("button", { name: "Flute: edit sound Flute" }));
  return theWindow();
}

describe("opening a track's sound settings", () => {
  it("opens from the sound's name button, which keeps Change beside it, as a plugin track's does", async () => {
    const { user } = await renderApp();

    expect(noWindow()).toBeNull();
    expect(within(trackList()).getByRole("combobox", { name: "Flute: change sound" })).toBeTruthy();
    const opened = await openByName(user);

    expect(opened.getAttribute("aria-modal")).toBe("false");
    expect(within(opened).getByRole("heading").textContent).toBe("Flute: Flute");
    expect(slider("Breath").getAttribute("aria-valuetext")).toBe("5%");
    expect(slider("Attack").getAttribute("aria-valuetext")).toBe("50 ms");
    expect((within(opened).getByRole("combobox", { name: "Flute: wave" }) as HTMLSelectElement).value).toBe("fm");
  });

  it("opens from Edit sound under the sound menu, in the Sound menus way", async () => {
    const { user } = await renderApp(band(flute, true));

    expect(within(trackList()).queryByRole("button", { name: "Flute: edit sound Flute" })).toBeNull();
    await user.click(within(trackList()).getByRole("button", { name: "Flute: edit sound" }));

    expect(theWindow()).toBeTruthy();
  });

  it("is not offered on a drum kit, which keeps its menu, nor on a plugin track", async () => {
    await renderApp(band(flute, false));
    expect(within(trackList()).getByRole("combobox", { name: "Drums: sound" })).toBeTruthy();
    expect(within(trackList()).queryByRole("button", { name: /^Drums: edit sound/ })).toBeNull();
    expect(within(trackList()).queryByRole("button", { name: /^Keys: edit sound/ })).toBeNull();
    cleanup();

    await renderApp(band(flute, true));
    expect(within(trackList()).queryByRole("button", { name: "Drums: edit sound" })).toBeNull();
    expect(within(trackList()).queryByRole("button", { name: "Keys: edit sound" })).toBeNull();
  });

  it("closes from its close button", async () => {
    const { user } = await renderApp();
    await openByName(user);

    await user.click(within(theWindow()).getByRole("button", { name: "Close the sound settings" }));

    expect(noWindow()).toBeNull();
  });

  it("takes the keys when it opens, and closes on Escape", async () => {
    const { user } = await renderApp();
    const opened = await openByName(user);

    expect(document.activeElement).toBe(opened);
    await user.keyboard("{Escape}");

    expect(noWindow()).toBeNull();
  });

  it("goes away when the track no longer plays a SAW sound with settings, and stays away when undo brings the sound back", async () => {
    const { bridge, user } = await renderApp();
    await openByName(user);

    bridge.respond = () => ({ project: { ...band(), tracks: band().tracks.map((t) => (t.id === FLUTE ? { ...t, sound: "drums", soundSettings: null } : t)) }, notes: [] });
    await user.selectOptions(within(trackList()).getByRole("combobox", { name: "Flute: change sound" }), "drums");
    await waitFor(() => expect(noWindow()).toBeNull());
    bridge.respondHistory = () => ({ project: band(), notes: [] });
    await user.keyboard("{Meta>}z{/Meta}");

    await waitFor(() => expect(within(trackList()).getByRole("button", { name: "Flute: edit sound Flute" })).toBeTruthy());
    expect(bridge.undoCalls).toBe(1);
    expect(noWindow()).toBeNull();
  });

  it("follows the project, so an undo shows in it at once", async () => {
    const { bridge, user } = await renderApp(band({ ...flute, breath: 0.4 }));
    await openByName(user);
    expect(slider("Breath").getAttribute("aria-valuetext")).toBe("40%");

    bridge.respondHistory = () => ({ project: band(), notes: [] });
    await user.keyboard("{Meta>}z{/Meta}");

    await waitFor(() => expect(slider("Breath").getAttribute("aria-valuetext")).toBe("5%"));
  });
});

describe("moving a sound setting", () => {
  it("changes the sound as the slider moves, and the whole drag is one undo step", async () => {
    const { bridge, user } = await renderApp();
    await openByName(user);

    await dragBreathThrough(20, 30, 40);

    expect(breathsSent(bridge.dragCalls)).toEqual([0.2, 0.3, 0.4]);
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
    await waitFor(() => expect(slider("Breath").getAttribute("aria-valuetext")).toBe("40%"));
    expect(bridge.dragCalls.every((call) => call.type === "soundSettings" && call.trackId === FLUTE && call.settings?.attackS === flute.attackS)).toBe(true);
  });

  it("sends one step for an arrow key, as the other sliders do", async () => {
    const { bridge, user } = await renderApp();
    await openByName(user);

    await act(async () => {
      fireEvent.keyDown(slider("Breath"), { key: "ArrowRight" });
    });

    expect(bridge.commands).toEqual([{ type: "setSoundSettings", trackId: FLUTE, settings: { ...flute, breath: 0.06 } }]);
    expect(bridge.dragCalls).toEqual([]);
  });

  it("puts one setting back to its default, and the whole sound back to its defaults", async () => {
    const tweaked = { ...flute, breath: 0.4, attackS: 0.2 };
    const { bridge, user } = await renderApp(band(tweaked));
    await openByName(user);

    expect(defaultButton("Sustain").disabled).toBe(true);
    await user.click(defaultButton("Breath"));
    await user.click(wholeDefault());

    expect(bridge.commands).toEqual([
      { type: "setSoundSettings", trackId: FLUTE, settings: { ...tweaked, breath: flute.breath } },
      { type: "setSoundSettings", trackId: FLUTE, settings: null },
    ]);
    await waitFor(() => expect(wholeDefault().disabled).toBe(true));
    expect(slider("Breath").getAttribute("aria-valuetext")).toBe("5%");
  });

  it("says why when the core refuses a change, and keeps the settings as they were", async () => {
    const { bridge, user } = await renderApp();
    await openByName(user);
    bridge.respond = () => {
      throw "the breath is a number from 0 to 1";
    };

    await act(async () => {
      fireEvent.keyDown(slider("Breath"), { key: "ArrowRight" });
    });

    expect(await screen.findByText(/Could not change the sound\u2019s settings: the breath is a number from 0 to 1/)).toBeTruthy();
    await waitFor(() => expect(slider("Breath").getAttribute("aria-valuetext")).toBe("5%"));
  });

  it("picks another wave, with that wave's own settings to move", async () => {
    const { bridge, user } = await renderApp();
    await openByName(user);

    await user.selectOptions(within(theWindow()).getByRole("combobox", { name: "Flute: wave" }), "pulse");

    expect(bridge.commands).toEqual([{ type: "setSoundSettings", trackId: FLUTE, settings: { ...flute, wave: { type: "pulse", width: 0.5 } } }]);
    await waitFor(() => expect(slider("Width")).toBeTruthy());
    expect(within(theWindow()).queryByRole("slider", { name: "Flute: FM depth" })).toBeNull();
  });
});

describe("SAW while the sound settings window is in front", () => {
  it("plays and stops on Space, even with a slider in the window just moved", async () => {
    const { bridge, user } = await renderApp();
    await openByName(user);
    await dragBreathThrough(30);
    slider("Breath").focus();

    await user.keyboard(" ");
    await user.keyboard(" ");

    expect(bridge.toggleCalls).toBe(2);
  });

  it("keeps the File menu working", async () => {
    const { bridge, user } = await renderApp();
    await openByName(user);

    await act(async () => bridge.chooseFromFileMenu("save"));

    expect(bridge.saveCalls.length).toBe(1);
    expect(theWindow()).toBeTruthy();
  });

  it("leaves the rest of SAW in reach, so the play button still works", async () => {
    const { bridge, user } = await renderApp();
    await openByName(user);

    await user.click(screen.getByRole("button", { name: "Play" }));

    expect(bridge.toggleCalls).toBe(1);
  });
});
