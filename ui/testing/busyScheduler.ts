import { onTestFinished, vi } from "vitest";

const nowBeforeAnyMock = performance.now.bind(performance);
const MORE_THAN_ONE_SCHEDULER_SLICE_MS = 10;

export function runOutEverySchedulerSliceAtOnce() {
  let skipped = 0;
  const clock = vi.spyOn(performance, "now").mockImplementation(() => nowBeforeAnyMock() + (skipped += MORE_THAN_ONE_SCHEDULER_SLICE_MS));
  onTestFinished(() => clock.mockRestore());
}
