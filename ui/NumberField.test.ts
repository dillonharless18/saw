import { describe, expect, it } from "vitest";

import { stepFrom, stillAhead } from "./NumberField";

describe("a number field's steps sent ahead of the core", () => {
  it("steps from the core's value when nothing is waiting for an answer", () => {
    expect(stepFrom(50, [])).toBe(50);
  });

  it("steps from the last value sent while the core has not answered", () => {
    expect(stepFrom(50, [60, 70])).toBe(70);
  });

  it("keeps the values sent after the one the core now shows", () => {
    expect(stillAhead([60, 70, 60], 60)).toEqual([70, 60]);
  });

  it("drops every value up to one the core shows after several answers at once", () => {
    expect(stillAhead([60, 70, 60], 70)).toEqual([60]);
  });

  it("drops them all when the core shows a value it was not sent, such as an undo's", () => {
    expect(stillAhead([60, 70], 50)).toEqual([]);
  });

  it("drops them all when the core shows no value", () => {
    expect(stillAhead([60], null)).toEqual([]);
  });
});
