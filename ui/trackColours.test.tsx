import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { TRACK_COLOURS, colourWords } from "./trackColours";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { openTrackMenu } from "./testing/trackMenu";
import { rowOf as songMapRowOf } from "./testing/songMap";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const twoTracks: ProjectView = { ...project, tracks: [track(SYNTH, "Synth", { colour: "blue" }), track(BASS, "Bass", { sound: "bass", colour: "red" })] };

async function renderApp(start: ProjectView = twoTracks) {
  const bridge = createFakeBridge(start);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const mixer = () => screen.queryByRole("region", { name: "Mixer" });
const strip = (name: string) => within(mixer()!).getByRole("group", { name: `${name} strip` });

async function inMix(app: Awaited<ReturnType<typeof renderApp>>) {
  act(() => app.bridge.chooseArrangementFromMenu("mix"));
  await waitFor(() => expect(mixer()).not.toBeNull());
}

const colourItems = (menu: HTMLElement) => within(within(menu).getByRole("group", { name: "Colour" })).getAllByRole("menuitemradio");

const colourDrawn = (element: Element) => (element as HTMLElement).style.getPropertyValue("--track-colour");

const tracksNav = () => screen.getByRole("navigation", { name: "Tracks" });
const headOf = (name: string) => within(tracksNav()).getByRole("button", { name }).closest("li")!;

describe("the Colour section of a track's right-click menu in the track list", () => {
  it("offers the eight colours in turn, with the track's own ticked", async () => {
    await renderApp();

    const items = colourItems(openTrackMenu("Bass"));

    expect(items.map((item) => item.textContent)).toEqual(TRACK_COLOURS.map(colourWords));
    expect(items.filter((item) => item.getAttribute("aria-checked") === "true").map((item) => item.textContent)).toEqual(["Red"]);
  });

  it("picks a colour as one edit, closes the menu and draws the head in it", async () => {
    const app = await renderApp();

    fireEvent.click(colourItems(openTrackMenu("Synth")).find((item) => item.textContent === "Teal")!);

    await waitFor(() => expect(app.bridge.commands).toEqual([{ type: "setTrackColour", trackId: SYNTH, colour: "teal" }]));
    expect(screen.queryByRole("menu", { name: "Synth" })).toBeNull();
    await waitFor(() => expect(colourDrawn(headOf("Synth"))).toBe("var(--track-teal)"));
  });
});

describe("a Mix strip's right-click menu", () => {
  it("picks the track's colour as one edit and draws the bar above the name in it", async () => {
    const app = await renderApp();
    await inMix(app);

    fireEvent.contextMenu(strip("Bass"));
    const menu = screen.getByRole("menu", { name: "Bass" });
    fireEvent.click(colourItems(menu).find((item) => item.textContent === "Green")!);

    await waitFor(() => expect(app.bridge.commands).toEqual([{ type: "setTrackColour", trackId: BASS, colour: "green" }]));
    await waitFor(() => expect(colourDrawn(strip("Bass"))).toBe("var(--track-green)"));
  });

  it("opens from the keys on the strip too", async () => {
    const app = await renderApp();
    await inMix(app);

    fireEvent.keyDown(within(strip("Synth")).getByRole("button", { name: "Synth" }), { key: "F10", shiftKey: true });

    expect(colourItems(screen.getByRole("menu", { name: "Synth" }))).toHaveLength(TRACK_COLOURS.length);
  });
});

describe("where a track's colour is drawn", () => {
  it("is the track head, the Mix strip and the song map's row", async () => {
    const app = await renderApp();
    expect(colourDrawn(headOf("Bass"))).toBe("var(--track-red)");

    await inMix(app);

    expect(colourDrawn(strip("Bass"))).toBe("var(--track-red)");
    expect(colourDrawn(songMapRowOf("Bass"))).toBe("var(--track-red)");
  });

  it("is the clips in the editor's clip strip, in the shown track's colour", async () => {
    await renderApp();

    const lane = screen.getByRole("list", { name: "Clips" });

    expect(colourDrawn(lane.closest(".roll-column")!)).toBe("var(--track-blue)");
  });
});

describe("a refused colour", () => {
  it("stays when a setting whose refusal begins with the same words then goes through", async () => {
    const app = await renderApp();
    app.bridge.respond = () => {
      throw new Error("the project is read-only");
    };
    fireEvent.click(colourItems(openTrackMenu("Synth")).find((item) => item.textContent === "Teal")!);
    await waitFor(() => expect(screen.queryByRole("alert")?.textContent).toBe("Could not change the track's colour: the project is read-only"));

    await app.user.click(within(screen.getByRole("group", { name: "Record from" })).getByRole("button", { name: "Voice" }));

    await waitFor(() => expect(app.bridge.recordInputCalls).toEqual(["voice"]));
    await waitFor(() => expect(within(screen.getByRole("group", { name: "Record from" })).getByRole("button", { name: "Voice" }).getAttribute("aria-pressed")).toBe("true"));
    expect(screen.queryByRole("alert")?.textContent).toBe("Could not change the track's colour: the project is read-only");
  });
});
