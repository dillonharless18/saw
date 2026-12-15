import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { untilShownAsEdited } from "./testing/projectTitle";
import { renderLoaded, renderLoadedInMix } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { theSongMap } from "./testing/songMap";
import { declares } from "./testing/themeRules";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const withTheMap: ProjectView = { ...project, clipsShown: true, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };

async function renderApp(start: ProjectView = withTheMap) {
  const bridge = createFakeBridge(start);
  await (start.arrangement === "mix" ? renderLoadedInMix : renderLoaded)(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const divider = () => screen.getByRole("separator", { name: "Resize song map" });

const heightShown = () => Number(divider().getAttribute("aria-valuenow"));

const heightOnScreen = () => (divider().closest(".workspace") as HTMLElement).style.getPropertyValue("--song-map-height");

async function drag(from: number, to: number) {
  await act(async () => {
    fireEvent.mouseDown(divider(), { button: 0, clientY: from });
  });
  await act(async () => {
    fireEvent.mouseMove(window, { buttons: 1, clientY: to });
  });
  await act(async () => {
    fireEvent.mouseUp(window, { button: 0, clientY: to });
  });
}

describe("dragging the song map's bottom edge", () => {
  it("offers a divider right below the song map, across the window, at its height and limits", async () => {
    await renderApp();

    expect(divider().previousElementSibling).toBe(theSongMap());
    expect(divider().getAttribute("aria-orientation")).toBe("horizontal");
    expect([heightShown(), divider().getAttribute("aria-valuemin"), divider().getAttribute("aria-valuemax")]).toEqual([132, "56", "360"]);
    expect(heightOnScreen()).toBe("132px");
    expect(declares(".song-map", "max-height", "var\\(--song-map-height, 132px\\)")).toBe(true);
  });

  it("grows the map as the pointer drags down, and keeps its height with the project once let go, with no undo step", async () => {
    const app = await renderApp();

    await act(async () => {
      fireEvent.mouseDown(divider(), { button: 0, clientY: 200 });
    });
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, clientY: 260 });
    });
    expect(heightOnScreen()).toBe("192px");
    expect(app.bridge.songMapHeightCalls).toEqual([]);
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, clientY: 260 });
    });

    expect(app.bridge.songMapHeightCalls).toEqual([192]);
    expect(app.bridge.paneWidthsCalls).toEqual([]);
    await untilShownAsEdited();
    expect(heightShown()).toBe(192);
  });

  it("drags from the height it keeps, not the shorter one a song with few rows draws, so a drag down never lowers it", async () => {
    const app = await renderApp();
    theSongMap().getBoundingClientRect = () => ({ ...new DOMRect(0, 0, 600, 60), toJSON: () => ({}) });

    await drag(200, 220);

    expect(app.bridge.songMapHeightCalls).toEqual([152]);
  });

  it("gives way before the editor's least height in a short window, the piano roll and Mix's strips each keeping it", async () => {
    await renderApp();

    expect((divider().closest(".workspace") as HTMLElement).style.getPropertyValue("--editor-least")).toBe("240px");
    expect(declares(".song-map", "flex", "0 1 auto")).toBe(true);
    expect(declares(".song-map", "min-height", "0")).toBe(true);
    expect(declares(".mixer", "min-height", "var\\(--editor-least, 0\\)")).toBe(true);
    expect(theSongMap().nextElementSibling?.nextElementSibling?.getAttribute("style")).toContain("min-height: var(--editor-least, 0)");
  });

  it("stops at its least and most height however far the drag goes", async () => {
    const app = await renderApp();

    await drag(200, 900);
    await waitFor(() => expect(heightShown()).toBe(360));
    await drag(500, 0);

    expect(app.bridge.songMapHeightCalls).toEqual([360, 56]);
  });

  it("puts the map back to its height as built on a double-click", async () => {
    const app = await renderApp({ ...withTheMap, songMapHeight: 300 });

    await app.user.dblClick(divider());

    expect(app.bridge.songMapHeightCalls).toEqual([132]);
    await waitFor(() => expect(heightShown()).toBe(132));
  });

  it("moves the edge from the keys once focused: up and down a step, Home and End to the least and most", async () => {
    const app = await renderApp();
    divider().focus();

    await app.user.keyboard("{ArrowDown}{ArrowDown}");
    await waitFor(() => expect(heightShown()).toBe(164));
    await app.user.keyboard("{ArrowUp}{Home}");
    await waitFor(() => expect(heightShown()).toBe(56));
    await app.user.keyboard("{ArrowRight}{End}");

    expect(app.bridge.songMapHeightCalls).toEqual([148, 164, 148, 56, 360]);
  });

  it("is there below the song map in Mix too", async () => {
    await renderApp({ ...withTheMap, songMapHeight: 240, arrangement: "mix" });

    expect(divider().previousElementSibling).toBe(theSongMap());
    expect(heightShown()).toBe(240);
  });

  it("is not there while the song map is hidden", async () => {
    await renderApp({ ...withTheMap, clipsShown: false });

    expect(screen.queryByRole("separator", { name: "Resize song map" })).toBeNull();
  });
});
