import { cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import { runOutEverySchedulerSliceAtOnce } from "./busyScheduler";
import { createFakeBridge } from "./fakeBridge";
import { renderLoaded } from "./renderLoaded";
import { click, onLow, project, useFixedRollSize } from "./rollFixture";

beforeEach(useFixedRollSize);
beforeEach(runOutEverySchedulerSliceAtOnce);
afterEach(cleanup);
afterEach(() => {
  vi.restoreAllMocks();
});

describe("renderLoaded, on a machine too busy for React's scheduler to keep up", () => {
  it("hands back a roll that takes a press at once, however busy the machine", async () => {
    const canvas = await renderLoaded(<App bridge={createFakeBridge(project)} />);

    await click(canvas, onLow);

    expect(screen.getByText("1 note selected")).toBeTruthy();
  });
});
