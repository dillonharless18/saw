import { describe, expect, it } from "vitest";

import { mixCheckAsked } from "./mixCheck";

describe("what Claude asks a mix check for", () => {
  it("takes bars and a target", () => {
    expect(mixCheckAsked({ start_bar: 3, end_bar: 8, target: "k14" })).toEqual({ request: { startBar: 3, endBar: 8, target: "k14" } });
    expect(mixCheckAsked({ start_bar: 0, end_bar: 0, target: "streaming" })).toEqual({ request: { startBar: 0, endBar: 0, target: "streaming" } });
  });

  it("refuses bars out of order, one bar of 0, or a target it doesn't know, saying what it takes", () => {
    expect(mixCheckAsked({ start_bar: 8, end_bar: 3, target: "streaming" })).toMatchObject({ refusal: expect.stringContaining("end_bar must not come before start_bar") });
    expect(mixCheckAsked({ start_bar: 0, end_bar: 3, target: "streaming" })).toMatchObject({ refusal: expect.stringContaining("must both be bars counted from 1, or both 0 for the whole song") });
    expect(mixCheckAsked({ start_bar: 1, end_bar: 3, target: "loud" })).toMatchObject({ refusal: expect.stringContaining("streaming, broadcast, k20, k14, k12") });
  });
});
