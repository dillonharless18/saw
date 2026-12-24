import { getConfig } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { A_BUSY_MACHINE_CATCHES_UP_MS, A_TEST_OUTLASTS_ITS_WAITS_MS } from "./busyMachine";

describe("the time limits a busy Mac needs", () => {
  it("lets every Testing Library wait run as long as a busy machine needs", () => {
    expect(getConfig().asyncUtilTimeout).toBe(A_BUSY_MACHINE_CATCHES_UP_MS);
  });

  it("ends a wait before its test, so a wait that runs out names what it waited for", () => {
    expect(A_BUSY_MACHINE_CATCHES_UP_MS).toBeLessThan(A_TEST_OUTLASTS_ITS_WAITS_MS);
  });

  it("gives each test the longer limit", ({ task }) => {
    expect(task.timeout).toBe(A_TEST_OUTLASTS_ITS_WAITS_MS);
  });
});
