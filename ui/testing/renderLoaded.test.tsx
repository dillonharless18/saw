// Seam: the setup UI tests share, on a machine too busy for React to keep up.
//
// React does work that starts outside `act` on its scheduler, in slices of
// 5 ms by performance.now. Here every slice runs out at once, so any of that
// work still pending when the test presses the roll is pending every time,
// not only on a loaded machine.

import { cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import { createFakeBridge } from "./fakeBridge";
import { renderLoaded } from "./renderLoaded";
import { click, onLow, project, useFixedRollSize } from "./rollFixture";

// Taken once, at load: read in beforeEach it could be a clock already mocked.
const realNow = performance.now.bind(performance);

beforeEach(useFixedRollSize);
beforeEach(() => {
  let lost = 0;
  vi.spyOn(performance, "now").mockImplementation(() => realNow() + (lost += 10));
});
afterEach(cleanup);
afterEach(() => {
  vi.restoreAllMocks();
});

describe("rendering the app for a test", () => {
  it("hands back a roll that takes a press at once, however busy the machine", async () => {
    const canvas = await renderLoaded(<App bridge={createFakeBridge(project)} />);

    await click(canvas, onLow);

    expect(screen.getByText("1 note selected")).toBeTruthy();
  });
});
