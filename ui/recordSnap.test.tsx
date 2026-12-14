import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { pressKey, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const SIXTEENTH = 240;
const EIGHTH = 480;
const QUARTER = 960;

const snapSwitch = () => screen.getByRole("button", { name: "Snap" });
const pressed = () => snapSwitch().getAttribute("aria-pressed");
const grid = () => screen.getByLabelText("Grid");

async function renderApp(start: ProjectView = project) {
  const bridge = createFakeBridge(start);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

describe("the Snap switch", () => {
  it("is off in a project that has not turned it on, and sends no step", async () => {
    const { bridge } = await renderApp();

    expect(pressed()).toBe("false");
    expect(snapSwitch().title).toBe("Snap off: a recording keeps its timing as played");
    expect(bridge.gridSteps).toEqual([]);
  });

  it("turning it on sends the Grid step, and it is not an edit", async () => {
    const { bridge, user } = await renderApp();

    await user.click(snapSwitch());

    expect(bridge.recordSnapCalls).toEqual([true]);
    await waitFor(() => expect(pressed()).toBe("true"));
    expect(snapSwitch().title).toBe("Snap on: each pass recorded lands its notes' starts on the Grid step");
    await waitFor(() => expect(bridge.gridSteps).toEqual([SIXTEENTH]));
    expect(bridge.commands).toEqual([]);
  });

  it("changing the Grid while it is on sends the new step", async () => {
    const { bridge, user } = await renderApp({ ...project, recordSnap: true });
    expect(bridge.gridSteps).toEqual([SIXTEENTH]);

    await user.selectOptions(grid(), String(EIGHTH));
    await waitFor(() => expect(bridge.gridSteps).toEqual([SIXTEENTH, EIGHTH]));
    await user.selectOptions(grid(), String(QUARTER));

    await waitFor(() => expect(bridge.gridSteps).toEqual([SIXTEENTH, EIGHTH, QUARTER]));
  });

  it("sends the Grid a project was saved with when it opens with Snap on", async () => {
    const { bridge } = await renderApp({ ...project, recordSnap: true, gridTicks: EIGHTH });

    expect(bridge.gridSteps).toEqual([EIGHTH]);
  });

  it("changing the Grid while it is off sends nothing", async () => {
    const { bridge, user } = await renderApp();

    await user.selectOptions(grid(), String(EIGHTH));

    expect(bridge.gridSteps).toEqual([]);
  });

  it("turning it off sends no step and leaves the switch off", async () => {
    const { bridge, user } = await renderApp({ ...project, recordSnap: true });

    await user.click(snapSwitch());

    expect(bridge.recordSnapCalls).toEqual([false]);
    await waitFor(() => expect(pressed()).toBe("false"));
    expect(bridge.gridSteps).toEqual([SIXTEENTH]);
  });

  it("has no key: S does not switch it", async () => {
    const { bridge } = await renderApp();

    await pressKey("s");

    expect(bridge.recordSnapCalls).toEqual([]);
  });
});
