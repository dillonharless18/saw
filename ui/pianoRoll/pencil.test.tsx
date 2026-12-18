import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, drag, GRID_STEP, GUTTER, high, low, onLow, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { PENCIL_CURSOR } from "./cursor";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const emptyCell = { clientX: GUTTER + 250, clientY: 230 };
const threeStepsOn = { clientX: GUTTER + 310, clientY: 230 };
const pencilButton = () => screen.getByRole("button", { name: "Pencil" });
const pencilIsOn = () => pencilButton().getAttribute("aria-pressed") === "true";

async function renderApp() {
  const bridge = createFakeBridge(project);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas, user: userEvent.setup() };
}

describe("turning the pencil on and off", () => {
  it("starts off, and P turns it on and off again", async () => {
    await renderApp();
    expect(pencilIsOn()).toBe(false);

    await pressKey("p");
    expect(pencilIsOn()).toBe(true);

    await pressKey("p");
    expect(pencilIsOn()).toBe(false);
  });

  it("types a P in a text field and leaves the pencil off", async () => {
    const { user } = await renderApp();
    const chatBox = (await screen.findByLabelText("Ask Claude")) as HTMLTextAreaElement;

    await user.click(chatBox);
    await user.keyboard("p");

    expect(chatBox.value).toBe("p");
    expect(pencilIsOn()).toBe(false);
  });

  it("is not toggled by ⌘P or any other modified P", async () => {
    await renderApp();

    for (const modifier of ["metaKey", "shiftKey", "altKey", "ctrlKey"]) {
      await pressKey("p", { [modifier]: true });
      expect(pencilIsOn()).toBe(false);
    }
  });

  it("is toggled by the toolbar button, which shows it pressed", async () => {
    const { user } = await renderApp();

    await user.click(pencilButton());
    expect(pencilIsOn()).toBe(true);

    await user.click(pencilButton());
    expect(pencilIsOn()).toBe(false);
  });

  it("is turned off by Escape", async () => {
    await renderApp();
    await pressKey("p");

    await pressKey("Escape");

    expect(pencilIsOn()).toBe(false);
  });
});

describe("drawing with the pencil", () => {
  it("draws one note a grid step long at the snapped cell clicked", async () => {
    const { bridge, canvas } = await renderApp();
    await pressKey("p");

    await click(canvas, emptyCell, { detail: 1 });

    expect(bridge.commands).toEqual([
      { type: "addNote", trackId: 1, pitch: 60, startTick: 2_400, durationTicks: GRID_STEP, velocity: 100 },
    ]);
  });

  it("draws one note three steps long for a drag over three steps", async () => {
    const { bridge, canvas } = await renderApp();
    await pressKey("p");

    await drag(canvas, emptyCell, threeStepsOn);

    expect(bridge.commands).toEqual([
      { type: "addNote", trackId: 1, pitch: 60, startTick: 2_400, durationTicks: 3 * GRID_STEP, velocity: 100 },
    ]);
  });

  it("moves a note pressed on, as without the pencil", async () => {
    const { bridge, canvas } = await renderApp();
    await pressKey("p");

    await drag(canvas, onLow, { clientX: onLow.clientX + 30, clientY: onLow.clientY });

    expect(bridge.commands).toEqual([{ type: "moveNotes", notes: [ref(low)], deltaTicks: GRID_STEP, deltaPitch: 0 }]);
  });

  it("stays on after drawing, until it is turned off", async () => {
    const { bridge, canvas } = await renderApp();
    await pressKey("p");

    await click(canvas, emptyCell, { detail: 1 });
    await click(canvas, threeStepsOn, { detail: 1 });
    await pressKey("p");
    await click(canvas, emptyCell, { detail: 1 });

    expect(bridge.commands.map((command) => command.type)).toEqual(["addNote", "addNote"]);
  });
});

describe("the cursor, with the pointer held still over the roll", () => {
  async function restOn(canvas: HTMLElement, at: object) {
    await act(async () => {
      fireEvent.mouseMove(canvas, at);
    });
  }

  it("becomes the pencil when P picks it up, and the crosshair when P or Escape puts it down", async () => {
    const { canvas } = await renderApp();
    await restOn(canvas, emptyCell);
    expect(canvas.style.cursor).toBe("crosshair");

    await pressKey("p");
    expect(canvas.style.cursor).toBe(PENCIL_CURSOR);

    await pressKey("p");
    expect(canvas.style.cursor).toBe("crosshair");

    await pressKey("p");
    expect(canvas.style.cursor).toBe(PENCIL_CURSOR);
    await pressKey("Escape");
    expect(canvas.style.cursor).toBe("crosshair");
  });

  it("matches what is under the pointer when a drag ends", async () => {
    const { bridge, canvas } = await renderApp();
    const dropped = { clientX: onLow.clientX + 30, clientY: onLow.clientY };
    bridge.respond = () => ({ project: { ...project, notes: [{ ...low, startTick: low.startTick + GRID_STEP }, high] }, notes: [] });

    await drag(canvas, onLow, dropped);

    await waitFor(() => expect(canvas.style.cursor).toBe("grab"));
  });

  it("becomes the grab hand when a box drawn from empty grid is let go over a note", async () => {
    const { canvas } = await renderApp();
    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...emptyCell });
    });
    await act(async () => {
      fireEvent.mouseMove(window, onLow);
    });
    await act(async () => {
      fireEvent.mouseUp(window, onLow);
    });

    expect(canvas.style.cursor).toBe("grab");
  });

  it("becomes the crosshair when the note under it is deleted from the keyboard", async () => {
    const { bridge, canvas } = await renderApp();
    bridge.respond = () => ({ project: { ...project, notes: [high] }, notes: [] });
    await click(canvas, onLow);
    await restOn(canvas, onLow);
    expect(canvas.style.cursor).toBe("grab");

    await pressKey("Delete");

    await waitFor(() => expect(canvas.style.cursor).toBe("crosshair"));
  });
});
