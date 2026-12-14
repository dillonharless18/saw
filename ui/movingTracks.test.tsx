import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const [DRUMS, BASS, KEYS, PAD] = [1, 2, 3, 4];
const ROW_HEIGHT = 100;
const fourTracks: ProjectView = {
  ...project,
  tracks: [track(DRUMS, "Drums"), track(BASS, "Bass"), track(KEYS, "Keys"), track(PAD, "Pad")],
  notes: [],
};

async function renderApp() {
  const bridge = createFakeBridge(fourTracks);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const nameOf = (name: string) => within(trackList()).getByRole("button", { name });
const names = () => [...trackList().querySelectorAll("button.track")].map((button) => button.textContent);
const rows = () => [...trackList().querySelectorAll<HTMLElement>("li.track-row")];
const rowOf = (name: string) => nameOf(name).closest("li") as HTMLElement;

function layRowsOut() {
  rows().forEach((row, place) => {
    row.getBoundingClientRect = () => ({ top: place * ROW_HEIGHT, height: ROW_HEIGHT, left: 0, width: 200 }) as DOMRect;
  });
}

const middleOfRow = (place: number) => place * ROW_HEIGHT + ROW_HEIGHT / 2;

function grab(name: string) {
  layRowsOut();
  const head = rowOf(name).querySelector(".track-head") as HTMLElement;
  const at = middleOfRow(rows().indexOf(rowOf(name)));
  fireEvent.mouseDown(head, { button: 0, clientX: 20, clientY: at });
}

const dragTo = (clientY: number) => fireEvent.mouseMove(window, { buttons: 1, clientX: 20, clientY });
const drop = (clientY: number) => fireEvent.mouseUp(window, { button: 0, clientX: 20, clientY });

describe("dragging a track up or down the track list", () => {
  it("shows a line where it will land, and dropping it there moves it", async () => {
    const { bridge } = await renderApp();

    grab("Pad");
    dragTo(middleOfRow(0) - 10);

    expect(rowOf("Pad").classList).toContain("is-moving");
    expect(rowOf("Drums").classList).toContain("drops-above");
    drop(middleOfRow(0) - 10);

    await waitFor(() => expect(bridge.commands).toEqual([{ type: "moveTrack", trackId: PAD, place: 0 }]));
    await waitFor(() => expect(names()).toEqual(["Pad", "Drums", "Bass", "Keys"]));
    expect(rows().some((row) => row.className.includes("drops-") || row.className.includes("is-moving"))).toBe(false);
  });

  it("moves a track down past the last one, with the line under it", async () => {
    const { bridge } = await renderApp();

    grab("Drums");
    dragTo(middleOfRow(3) + 10);
    expect(rowOf("Pad").classList).toContain("drops-below");
    drop(middleOfRow(3) + 10);

    await waitFor(() => expect(bridge.commands).toEqual([{ type: "moveTrack", trackId: DRUMS, place: 3 }]));
    await waitFor(() => expect(names()).toEqual(["Bass", "Keys", "Pad", "Drums"]));
  });

  it("sends nothing when it is dropped where it was, or the drag is called off with Escape", async () => {
    const { bridge } = await renderApp();

    grab("Bass");
    dragTo(middleOfRow(1) + 20);
    expect(rows().some((row) => row.className.includes("drops-"))).toBe(false);
    drop(middleOfRow(1) + 20);

    grab("Bass");
    dragTo(middleOfRow(3) + 10);
    fireEvent.keyDown(window, { key: "Escape" });
    drop(middleOfRow(3) + 10);

    expect(bridge.commands).toEqual([]);
    expect(names()).toEqual(["Drums", "Bass", "Keys", "Pad"]);
  });

  it("still shows the track on a click that does not move", async () => {
    const { bridge, user } = await renderApp();

    await user.click(nameOf("Keys"));

    expect(bridge.commands).toEqual([]);
    expect(within(trackList()).getByRole("button", { current: true }).textContent).toBe("Keys");
  });
});

describe("moving a track from the keyboard", () => {
  it("moves the focused track one place with Option and an arrow, keeping the keys on it", async () => {
    const { bridge, user } = await renderApp();
    nameOf("Keys").focus();

    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    await waitFor(() => expect(names()).toEqual(["Drums", "Keys", "Bass", "Pad"]));
    expect(document.activeElement).toBe(nameOf("Keys"));

    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    await waitFor(() => expect(names()).toEqual(["Drums", "Bass", "Keys", "Pad"]));

    expect(bridge.commands).toEqual([
      { type: "moveTrack", trackId: KEYS, place: 1 },
      { type: "moveTrack", trackId: KEYS, place: 2 },
    ]);
    expect(document.activeElement).toBe(nameOf("Keys"));
  });

  it("keeps Option and an arrow on the track's name, so the app's own Option-arrow (louder selected notes) never sees it", async () => {
    await renderApp();
    const reachedTheApp: string[] = [];
    const listen = (event: KeyboardEvent) => reachedTheApp.push(event.key);
    window.addEventListener("keydown", listen);

    fireEvent.keyDown(nameOf("Keys"), { key: "ArrowUp", altKey: true });
    fireEvent.keyDown(nameOf("Keys"), { key: "F2" });

    window.removeEventListener("keydown", listen);
    expect(reachedTheApp).toEqual(["F2"]);
  });

  it("goes nowhere past the top or the bottom", async () => {
    const { bridge, user } = await renderApp();

    nameOf("Drums").focus();
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    nameOf("Pad").focus();
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");

    expect(bridge.commands).toEqual([]);
  });

  it("says how to move it in the name's title", async () => {
    await renderApp();

    expect(nameOf("Bass").title).toContain("Drag it, or press ⌥↑ or ⌥↓, to move it up or down the tracks.");
    expect(nameOf("Bass").getAttribute("aria-keyshortcuts")).toBe("F2 Alt+ArrowUp Alt+ArrowDown Shift+F10 ContextMenu");
  });
});
