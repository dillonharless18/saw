import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { untilShownAsEdited } from "./testing/projectTitle";
import { renderLoaded, renderLoadedInMix } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const twoTracks = { ...project, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };

async function renderApp(start = twoTracks) {
  const bridge = createFakeBridge(start);
  await (start.arrangement === "mix" ? renderLoadedInMix : renderLoaded)(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const divider = (name: "Resize track list" | "Resize chat") => screen.getByRole("separator", { name });

const widthShown = (name: "Resize track list" | "Resize chat") => Number(divider(name).getAttribute("aria-valuenow"));

const paneWidthOnScreen = (variable: "--track-list-width" | "--chat-width") =>
  (divider("Resize chat").parentElement as HTMLElement).style.getPropertyValue(variable);

async function drag(name: "Resize track list" | "Resize chat", from: number, to: number) {
  await act(async () => {
    fireEvent.mouseDown(divider(name), { button: 0, clientX: from });
  });
  await act(async () => {
    fireEvent.mouseMove(window, { buttons: 1, clientX: to });
  });
  await act(async () => {
    fireEvent.mouseUp(window, { button: 0, clientX: to });
  });
}

describe("dragging a side pane's edge", () => {
  it("offers a divider on the track list's right edge and on the chat's left edge, each at its pane's width and limits", async () => {
    await renderApp();

    expect(divider("Resize track list").getAttribute("aria-orientation")).toBe("vertical");
    expect([widthShown("Resize track list"), divider("Resize track list").getAttribute("aria-valuemin"), divider("Resize track list").getAttribute("aria-valuemax")]).toEqual([280, "200", "480"]);
    expect([widthShown("Resize chat"), divider("Resize chat").getAttribute("aria-valuemin"), divider("Resize chat").getAttribute("aria-valuemax")]).toEqual([340, "280", "600"]);
    expect(paneWidthOnScreen("--track-list-width")).toBe("280px");
    expect(paneWidthOnScreen("--chat-width")).toBe("340px");
  });

  it("widens the pane as the pointer drags, and keeps the width with the project once let go, with no undo step", async () => {
    const app = await renderApp();

    await act(async () => {
      fireEvent.mouseDown(divider("Resize track list"), { button: 0, clientX: 300 });
    });
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, clientX: 340 });
    });
    expect(paneWidthOnScreen("--track-list-width")).toBe("320px");
    expect(app.bridge.paneWidthsCalls).toEqual([]);
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, clientX: 340 });
    });

    expect(app.bridge.paneWidthsCalls).toEqual([{ trackList: 320, chat: 340 }]);
    await untilShownAsEdited();
    expect(widthShown("Resize track list")).toBe(320);
  });

  it("sends nothing for a drag that ends where it began, and still follows the project's widths after", async () => {
    const app = await renderApp();

    await act(async () => {
      fireEvent.mouseDown(divider("Resize track list"), { button: 0, clientX: 300 });
    });
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, clientX: 340 });
    });
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, clientX: 300 });
    });
    await act(async () => {
      fireEvent.mouseUp(window, { button: 0, clientX: 300 });
    });
    expect(app.bridge.paneWidthsCalls).toEqual([]);

    divider("Resize chat").focus();
    await app.user.keyboard("{End}");

    await waitFor(() => expect(widthShown("Resize chat")).toBe(600));
    expect(widthShown("Resize track list")).toBe(280);
    expect(paneWidthOnScreen("--track-list-width")).toBe("280px");
  });

  it("widens the chat as its edge drags left", async () => {
    const app = await renderApp();

    await drag("Resize chat", 900, 800);

    expect(app.bridge.paneWidthsCalls).toEqual([{ trackList: 280, chat: 440 }]);
    await waitFor(() => expect(paneWidthOnScreen("--chat-width")).toBe("440px"));
  });

  it("stops each pane at its least and most width however far the drag goes", async () => {
    const app = await renderApp();

    await drag("Resize track list", 300, 1200);
    await waitFor(() => expect(widthShown("Resize track list")).toBe(480));
    await drag("Resize chat", 900, 1200);

    expect(app.bridge.paneWidthsCalls).toEqual([
      { trackList: 480, chat: 340 },
      { trackList: 480, chat: 280 },
    ]);
  });

  it("puts the pane back to its default width on a double-click", async () => {
    const app = await renderApp({ ...twoTracks, paneWidths: { trackList: 400, chat: 500 } });

    await app.user.dblClick(divider("Resize chat"));

    expect(app.bridge.paneWidthsCalls).toEqual([{ trackList: 400, chat: 340 }]);
    await waitFor(() => expect(widthShown("Resize chat")).toBe(340));
  });

  it("moves the edge from the keys once focused: the arrows a step, Home and End to the least and most", async () => {
    const app = await renderApp();
    divider("Resize track list").focus();

    await app.user.keyboard("{ArrowRight}{ArrowRight}");
    await waitFor(() => expect(widthShown("Resize track list")).toBe(312));
    await app.user.keyboard("{End}");
    await waitFor(() => expect(widthShown("Resize track list")).toBe(480));
    divider("Resize chat").focus();
    await app.user.keyboard("{ArrowLeft}");

    expect(app.bridge.paneWidthsCalls).toEqual([
      { trackList: 296, chat: 340 },
      { trackList: 312, chat: 340 },
      { trackList: 480, chat: 340 },
      { trackList: 480, chat: 356 },
    ]);
  });

  it("shows only the chat's divider in Mix, which has no track list", async () => {
    await renderApp({ ...twoTracks, arrangement: "mix" });

    expect(screen.queryByRole("separator", { name: "Resize track list" })).toBeNull();
    expect(divider("Resize chat")).not.toBeNull();
  });
});
