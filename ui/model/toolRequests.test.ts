import { describe, expect, it } from "vitest";

import { readRegionRequest } from "./toolRequests";

const refusalOf = (checked: object) => ("refusal" in checked ? checked.refusal : null);

describe("what read_region's input asks for", () => {
  it("is the range of bars it names", () => {
    expect(readRegionRequest({ start_bar: 2, end_bar: 5 })).toEqual({ request: { startBar: 2, endBar: 5 } });
  });

  it("is refused, quoting the input, unless both ends are bar numbers the core's bar count holds", () => {
    expect(refusalOf(readRegionRequest({ start_bar: 0, end_bar: 2 }))).toBe(
      'INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got {"start_bar":0,"end_bar":2}',
    );
    expect(refusalOf(readRegionRequest({ start_bar: 1, end_bar: 0x1_0000_0000 }))).not.toBeNull();
    expect(refusalOf(readRegionRequest({ start_bar: 1, end_bar: 0xffff_ffff }))).toBeNull();
    expect(refusalOf(readRegionRequest(undefined))).toBe("INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got undefined");
  });
});
