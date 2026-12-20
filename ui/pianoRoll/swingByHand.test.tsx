import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, GRID_STEP, high, low, onHigh, onLow, pressKey, project, ref, setTheGrid, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(bridge = createFakeBridge(project)) {
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas };
}

const swung = (notes: NoteView[], percent: number, stepTicks = GRID_STEP) => ({ type: "swingNotes", notes: notes.map(ref), stepTicks, percent });

const percentBox = () => screen.getByLabelText("Swing percent") as HTMLInputElement;

async function type(into: HTMLInputElement, text: string, key = "Enter") {
  await act(async () => {
    fireEvent.change(into, { target: { value: text } });
    fireEvent.keyDown(into, { key });
  });
}

describe("swinging the selection by hand", () => {
  it("opens with Shift-Q beside Q and swings the selected notes on the Grid's step", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await click(canvas, onHigh, { shiftKey: true });

    const event = await pressKey("Q", { shiftKey: true });

    expect(event.defaultPrevented).toBe(true);
    expect(bridge.commands).toEqual([]);
    expect(percentBox().value).toBe("60");
    await type(percentBox(), "67");
    expect(bridge.commands).toEqual([swung([low, high], 67)]);
    expect(screen.queryByRole("dialog", { name: "Swing" })).toBeNull();
  });

  it("remembers the percent for the next swing", async () => {
    const { canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });
    await type(percentBox(), "54");

    await pressKey("Q", { shiftKey: true });

    expect(percentBox().value).toBe("54");
  });

  it("closes with Escape and swings nothing", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });

    await type(percentBox(), "70", "Escape");

    expect(screen.queryByRole("dialog", { name: "Swing" })).toBeNull();
    expect(bridge.commands).toEqual([]);
  });

  it("swings nothing at a percent outside 50 to 75, and says what it takes", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await pressKey("Q", { shiftKey: true });

    await type(percentBox(), "80");

    expect(bridge.commands).toEqual([]);
    expect(screen.getByText(/A whole percent from 50 \(straight\) to 75/)).toBeTruthy();
  });

  it("says to set the Grid to 1/8 or 1/16 when it is on another step, and swings nothing", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);
    await setTheGrid(960);
    await pressKey("Q", { shiftKey: true });

    await type(percentBox(), "60");

    expect(bridge.commands).toEqual([]);
    expect(screen.getByText(/set the Grid to 1\/8 or 1\/16 first/)).toBeTruthy();
  });

  it("does nothing with no selection", async () => {
    const { bridge } = await renderApp();

    const event = await pressKey("Q", { shiftKey: true });

    expect(event.defaultPrevented).toBe(false);
    expect(screen.queryByRole("dialog", { name: "Swing" })).toBeNull();
    expect(bridge.commands).toEqual([]);
  });
});
