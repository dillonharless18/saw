import { describe, expect, it } from "vitest";
import { callsThrough } from "./useLatest";

describe("calls through the latest value", () => {
  it("call each function of whatever the value is now, with the arguments given", () => {
    const latest = { current: { named: (name: string) => `first ${name}`, count: () => 1 } };
    const calls = callsThrough(latest);
    latest.current = { named: (name: string) => `second ${name}`, count: () => 2 };
    expect(calls.named("Keys")).toBe("second Keys");
    expect(calls.count()).toBe(2);
    expect(Object.keys(calls)).toEqual(["named", "count"]);
  });
});
