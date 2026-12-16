import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { BusView, PluginsView, ProjectView } from "./bridge";
import { bus, createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoadedInMix } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const DRUMS = 20;
const VERB = 21;

const withBuses = (buses: BusView[], snareGoesTo: number | null = null): ProjectView => ({
  ...project,
  arrangement: "mix",
  buses,
  tracks: [track(1, "Synth"), track(2, "Snare", { outputBus: snareGoesTo })],
});

async function renderApp(start: ProjectView) {
  const bridge = createFakeBridge(start);
  await renderLoadedInMix(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const strip = (name: string) => within(screen.getByRole("group", { name: `${name} strip` }));
const outMenu = (track: string) => strip(track).getByRole("combobox", { name: `${track}: output` }) as HTMLSelectElement;
const outChoices = (track: string) => within(outMenu(track)).getAllByRole("option").map((option) => option.textContent);
const busesGroup = () => within(screen.getByRole("group", { name: "Buses" }));
const busStrips = () => busesGroup().queryAllByRole("group", { name: / strip$/ }).map((group) => group.getAttribute("aria-label"));

describe("buses in Mix", () => {
  it("shows each bus as a strip in a Buses group after the tracks, naming the tracks that feed it", async () => {
    await renderApp(withBuses([bus(DRUMS, "Drums"), bus(VERB, "Verb")], DRUMS));

    expect(busStrips()).toEqual(["Drums strip", "Verb strip"]);
    const tracksEnd = screen.getByRole("group", { name: "Snare strip" });
    expect(tracksEnd.compareDocumentPosition(screen.getByRole("group", { name: "Buses" })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(strip("Drums").getByText("from Snare")).toBeTruthy();
    expect(strip("Verb").getByText("No track goes here")).toBeTruthy();
    expect(strip("Drums").getByRole("slider", { name: "Drums: volume" })).toBeTruthy();
    expect(strip("Drums").getByRole("slider", { name: "Drums: pan" })).toBeTruthy();
    expect(strip("Drums").getByRole("slider", { name: "Drums: reverb send" })).toBeTruthy();
    expect(strip("Drums").getByText("Master")).toBeTruthy();
  });

  it("makes an empty bus from + Bus as one hand step", async () => {
    const { bridge, user } = await renderApp(withBuses([bus(DRUMS, "Drums")]));

    await user.click(busesGroup().getByRole("button", { name: "+ Bus" }));

    expect(bridge.newBusCalls).toEqual([[]]);
    expect(busStrips()).toEqual(["Drums strip", "Bus 1 strip"]);
  });

  it("makes an empty bus from Track ▸ New Bus", async () => {
    const { bridge } = await renderApp(withBuses([]));

    await act(async () => bridge.chooseFromTheTrackMenu({ type: "newBus" }));

    expect(bridge.newBusCalls).toEqual([[]]);
  });
});

describe("a track's Out menu", () => {
  it("lists Master, each bus in order, then New Bus…, showing where the track goes now", async () => {
    await renderApp(withBuses([bus(DRUMS, "Drums"), bus(VERB, "Verb")], DRUMS));

    expect(outChoices("Synth")).toEqual(["Master", "Drums", "Verb", "New Bus…"]);
    expect(outMenu("Synth").selectedOptions[0].textContent).toBe("Master");
    expect(outMenu("Snare").selectedOptions[0].textContent).toBe("Drums");
  });

  it("shows a track going to a bus in the bus colour, and one going to Master plainly", async () => {
    await renderApp(withBuses([bus(DRUMS, "Drums")], DRUMS));

    expect(outMenu("Snare").classList.contains("is-to-bus")).toBe(true);
    expect(outMenu("Synth").classList.contains("is-to-bus")).toBe(false);
    expect(outMenu("Snare").title).toContain("Snare goes to Drums");
  });

  it("routes the track to a bus picked, and back to Master", async () => {
    const { bridge, user } = await renderApp(withBuses([bus(DRUMS, "Drums")]));

    await user.selectOptions(outMenu("Synth"), "Drums");
    expect(bridge.commands).toEqual([{ type: "routeTrack", trackId: 1, busId: DRUMS }]);
    expect(strip("Drums").getByText("from Synth")).toBeTruthy();

    await user.selectOptions(outMenu("Synth"), "Master");
    expect(bridge.commands.at(-1)).toEqual({ type: "routeTrack", trackId: 1, busId: null });
  });

  it("makes a bus and routes the track to it from New Bus…, in one step", async () => {
    const { bridge, user } = await renderApp(withBuses([]));

    await user.selectOptions(outMenu("Snare"), "New Bus…");

    expect(bridge.newBusCalls).toEqual([[2]]);
    expect(bridge.commands).toEqual([]);
    expect(outMenu("Snare").selectedOptions[0].textContent).toBe("Bus 1");
    expect(strip("Bus 1").getByText("from Snare")).toBeTruthy();
  });
});

describe("renaming and deleting a bus", () => {
  it("renames a bus by double-clicking its name", async () => {
    const { bridge, user } = await renderApp(withBuses([bus(DRUMS, "Drums")]));

    await user.dblClick(strip("Drums").getByRole("button", { name: "Drums" }));
    const box = screen.getByRole("textbox", { name: "Bus name" });
    await user.clear(box);
    await user.type(box, "Kit{Enter}");

    expect(bridge.commands).toEqual([{ type: "renameBus", busId: DRUMS, name: "Kit" }]);
    await waitFor(() => expect(busStrips()).toEqual(["Kit strip"]));
  });

  it("leaves a bus named as it was when the name is kept or Escape is pressed", async () => {
    const { bridge, user } = await renderApp(withBuses([bus(DRUMS, "Drums")]));

    await user.dblClick(strip("Drums").getByRole("button", { name: "Drums" }));
    await user.keyboard("{Enter}");
    await user.dblClick(strip("Drums").getByRole("button", { name: "Drums" }));
    await user.type(screen.getByRole("textbox", { name: "Bus name" }), "x{Escape}");

    expect(bridge.commands).toEqual([]);
  });

  it("renames from the menu a right-click opens", async () => {
    const { bridge, user } = await renderApp(withBuses([bus(DRUMS, "Drums")]));

    fireEvent.contextMenu(strip("Drums").getByRole("button", { name: "Drums" }));
    await user.click(screen.getByRole("menuitem", { name: "Rename" }));
    const box = screen.getByRole("textbox", { name: "Bus name" });
    await user.clear(box);
    await user.type(box, "Kit{Enter}");

    expect(bridge.commands).toEqual([{ type: "renameBus", busId: DRUMS, name: "Kit" }]);
  });

  it("deletes a bus from its menu, and its tracks go back to Master", async () => {
    const { bridge, user } = await renderApp(withBuses([bus(DRUMS, "Drums")], DRUMS));

    fireEvent.contextMenu(strip("Drums").getByRole("button", { name: "Drums" }));
    await user.click(screen.getByRole("menuitem", { name: "Delete" }));

    expect(bridge.commands).toEqual([{ type: "removeBus", busId: DRUMS }]);
    await waitFor(() => expect(busStrips()).toEqual([]));
    expect(outMenu("Snare").selectedOptions[0].textContent).toBe("Master");
  });
});

describe("a bus strip's controls", () => {
  it("sets the bus's mute and solo outside the undo history", async () => {
    const { bridge, user } = await renderApp(withBuses([bus(DRUMS, "Drums")]));

    await user.click(strip("Drums").getByRole("button", { name: "Drums: mute" }));
    await user.click(strip("Drums").getByRole("button", { name: "Drums: solo" }));

    expect(bridge.busSettingCalls).toEqual([
      { busId: DRUMS, setting: { type: "muted", on: true } },
      { busId: DRUMS, setting: { type: "soloed", on: true } },
    ]);
    expect(strip("Drums").getByRole("button", { name: "Drums: solo" }).getAttribute("aria-pressed")).toBe("true");
    expect(bridge.commands).toEqual([]);
  });

  it("puts the bus's fader back at rest on an Option-click, as its setting", async () => {
    const { bridge } = await renderApp(withBuses([bus(DRUMS, "Drums", { volume: 0.5 })]));

    await act(async () => {
      fireEvent.mouseDown(strip("Drums").getByRole("slider", { name: "Drums: volume" }), { button: 0, altKey: true });
    });

    expect(bridge.busSettingCalls).toEqual([{ busId: DRUMS, setting: { type: "volume", volume: 1 } }]);
  });

  it("sends the bus's pan and reverb send as undo steps", async () => {
    const { bridge } = await renderApp(withBuses([bus(DRUMS, "Drums", { pan: 10, reverbSend: 5 })]));

    await act(async () => {
      fireEvent.keyDown(strip("Drums").getByRole("slider", { name: "Drums: pan" }), { key: "ArrowRight" });
    });
    await act(async () => {
      fireEvent.keyDown(strip("Drums").getByRole("slider", { name: "Drums: reverb send" }), { key: "ArrowRight" });
    });

    expect(bridge.commands).toEqual([
      { type: "setBusPan", busId: DRUMS, pan: 11 },
      { type: "setBusSend", busId: DRUMS, send: 6 },
    ]);
  });

  it("lists the bus's own sends and offers the buses it may send to", async () => {
    await renderApp(withBuses([bus(DRUMS, "Drums", { sends: [{ busId: VERB, amount: 40, curve: [] }] }), bus(VERB, "Verb")]));

    expect(Number(strip("Drums").getByRole("slider", { name: "Drums: send to Verb" }).getAttribute("aria-valuenow"))).toBe(40);
  });

  it("shows its meter at the level the bus is heard at", async () => {
    const { bridge } = await renderApp(withBuses([bus(DRUMS, "Drums")]));

    act(() => bridge.emitBusLevels([{ bus: DRUMS, level: 1, clipped: false }]));

    expect(strip("Drums").getByRole("meter", { name: "Drums: level" }).getAttribute("aria-valuenow")).toBe("0");
  });
});

describe("a bus strip's effects", () => {
  const LOWPASS = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter" } as const;
  const lowpassMissingOnVerb: PluginsView = {
    scanning: false,
    found: [],
    effects: [LOWPASS],
    missing: [],
    missingEffects: [{ of: { strip: "bus", bus: VERB }, effect: 0 }],
    slowToStart: [],
    starting: [],
  };

  it("says when an effect is missing on that bus alone, not on another bus through the same effect", async () => {
    const throughLowpass = { effects: [LOWPASS.id], effectsOn: [true] };
    const { bridge } = await renderApp(withBuses([bus(DRUMS, "Drums", throughLowpass), bus(VERB, "Verb", throughLowpass)]));
    act(() => bridge.changePlugins(lowpassMissingOnVerb));

    await waitFor(() => strip("Verb").getByRole("status", { name: "Verb: effect 1, AULowpass (Apple), missing" }));
    expect(strip("Drums").queryByRole("status", { name: "Drums: effect 1, AULowpass (Apple), missing" })).toBeNull();
    strip("Drums").getByRole("button", { name: "Drums: open effect 1, AULowpass (Apple)" });
  });
});

describe("a bus kept heard by a solo", () => {
  it("shows its S on in the lighter look, saying which track keeps it heard", async () => {
    await renderApp(withBuses([bus(DRUMS, "Drums", { keptHeardBy: ["Snare"] })], DRUMS));

    const solo = strip("Drums").getByRole("button", { name: "Drums: solo" });
    expect(solo.classList.contains("is-implied")).toBe(true);
    expect(solo.getAttribute("aria-pressed")).toBe("false");
    expect(solo.title).toMatch(/^On because Snare is soloed\. Solo Drums/);
  });

  it("names every soloed track keeping it heard", async () => {
    await renderApp(withBuses([bus(DRUMS, "Drums", { keptHeardBy: ["Synth", "Snare", "Keys"] })]));

    expect(strip("Drums").getByRole("button", { name: "Drums: solo" }).title).toMatch(/^On because Synth, Snare and Keys are soloed\./);
  });

  it("shows a bus soloed itself fully on, and one no solo reaches plainly off", async () => {
    await renderApp(withBuses([bus(DRUMS, "Drums", { soloed: true, keptHeardBy: [] }), bus(VERB, "Verb")]));

    expect(strip("Drums").getByRole("button", { name: "Drums: solo" }).classList.contains("is-implied")).toBe(false);
    expect(strip("Drums").getByRole("button", { name: "Drums: solo" }).getAttribute("aria-pressed")).toBe("true");
    expect(strip("Verb").getByRole("button", { name: "Verb: solo" }).classList.contains("is-implied")).toBe(false);
  });
});

describe("a bus's menu", () => {
  it("opens from the bus's name, not from its other controls", async () => {
    await renderApp(withBuses([bus(DRUMS, "Drums")]));

    fireEvent.contextMenu(strip("Drums").getByRole("slider", { name: "Drums: volume" }));
    expect(screen.queryByRole("menu", { name: "Drums" })).toBeNull();

    fireEvent.contextMenu(strip("Drums").getByRole("button", { name: "Drums" }));
    expect(screen.getByRole("menu", { name: "Drums" })).toBeTruthy();
  });
});
