import { describe, expect, it } from "vitest";

import { copyBarsRequest, readRegionRequest, transformNotesRequest, writeNotesRequest } from "./toolRequests";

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

describe("what copy_bars' input asks for", () => {
  const COPY = { track: "Synth", every_track: false, from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 3, variation: "", extend: false };

  it("is the copy it names, on one track, with no label for an empty one", () => {
    expect(copyBarsRequest(COPY)).toEqual({
      request: { track: "Synth", fromStartBar: 1, fromEndBar: 4, toStartBar: 5, times: 3, variation: null, extend: false },
    });
  });

  it("is on no one track when every track is said outright, with a trimmed label and whether to extend", () => {
    expect(copyBarsRequest({ ...COPY, track: "", every_track: true, variation: " 2 ", extend: true })).toMatchObject({
      request: { track: null, variation: "2", extend: true },
    });
  });

  it("is refused for a track left out without every track said, or a track named with it", () => {
    expect(refusalOf(copyBarsRequest({ ...COPY, track: "" }))).toMatch(/^INVALID_INPUT: copy_bars needs track \(its name\)/);
    expect(refusalOf(copyBarsRequest({ ...COPY, every_track: true }))).not.toBeNull();
    expect(refusalOf(copyBarsRequest({ ...COPY, every_track: "yes" }))).not.toBeNull();
  });

  it("is refused for no copies or more than a project has bars", () => {
    expect(refusalOf(copyBarsRequest({ ...COPY, times: 0 }))).not.toBeNull();
    expect(refusalOf(copyBarsRequest({ ...COPY, times: 999 }))).toBeNull();
    expect(refusalOf(copyBarsRequest({ ...COPY, times: 1000 }))).not.toBeNull();
  });
});

describe("what transform_notes' input asks for", () => {
  const UNUSED = { track: "", start_bar: 0, end_bar: 0, semitones: 0, step: "none", count: 0, velocity: 0, percent: 0 };
  const SELECTED = [{ clipId: 1, noteId: 2 }];

  it("is the operation over the bars of a track it names", () => {
    expect(transformNotesRequest({ ...UNUSED, target: "bars", track: "Synth", start_bar: 2, end_bar: 3, operation: "transpose", semitones: 7 }, [])).toEqual({
      request: { notes: null, track: "Synth", startBar: 2, endBar: 3, transform: { type: "transpose", semitones: 7 } },
    });
  });

  it("is the operation over a copy of the notes selected, whatever bars it also names", () => {
    const checked = transformNotesRequest({ ...UNUSED, target: "selection", track: "Synth", start_bar: 1, end_bar: 2, operation: "set_velocity", velocity: 90 }, SELECTED);
    expect(checked).toEqual({
      request: { notes: SELECTED, track: null, startBar: null, endBar: null, transform: { type: "setVelocity", velocity: 90 } },
    });
    expect("request" in checked && checked.request.notes).not.toBe(SELECTED);
  });

  it("is refused, saying to name bars, when it is to act on the selection and nothing is selected", () => {
    expect(refusalOf(transformNotesRequest({ ...UNUSED, target: "selection", operation: "transpose", semitones: 1 }, []))).toBe(
      'INVALID_INPUT: nothing is selected, so there is no selection to transform. Use target "bars" with a track and a range of bars.',
    );
  });

  it("is refused, saying every operation, for a target or an operation it cannot make sense of", () => {
    for (const wrong of [{ target: "bars" }, { target: "everything" }, { operation: "transpose", semitones: 0 }, { operation: "tidy" }]) {
      expect(refusalOf(transformNotesRequest({ ...UNUSED, target: "selection", operation: "transpose", semitones: 1, ...wrong }, SELECTED)), JSON.stringify(wrong)).toMatch(
        /^INVALID_INPUT: transform_notes needs target .* operation with its own value: transpose with semitones/,
      );
    }
  });
});
