import { describe, expect, it } from "vitest";

import { readRegionRequest, writeNotesRequest } from "./toolRequests";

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

describe("what write_notes' input asks for", () => {
  const WRITE = { track: "Synth", start_bar: 1, end_bar: 2, notes: "1.1.000 C4 1/4 v100", variation: "", extend: false };

  it("is the write it names, with no label for an empty or blank one, and whether to extend", () => {
    expect(writeNotesRequest(WRITE)).toEqual({
      request: { track: "Synth", startBar: 1, endBar: 2, notes: "1.1.000 C4 1/4 v100", variation: null, extend: false },
    });
    expect(writeNotesRequest({ ...WRITE, variation: "  " })).toMatchObject({ request: { variation: null } });
    expect(writeNotesRequest({ ...WRITE, variation: null, extend: undefined })).toMatchObject({ request: { variation: null, extend: false } });
  });

  it("trims a label, and keeps the extend it is given", () => {
    expect(writeNotesRequest({ ...WRITE, variation: " sparser ", extend: true })).toMatchObject({
      request: { variation: "sparser", extend: true },
    });
  });

  it("is refused when a field is not what it takes", () => {
    for (const wrong of [{ track: 3 }, { notes: null }, { start_bar: 0 }, { end_bar: 1.5 }, { variation: 2 }, { extend: "yes" }]) {
      expect(refusalOf(writeNotesRequest({ ...WRITE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: write_notes needs track \(text\)/);
    }
  });
});
