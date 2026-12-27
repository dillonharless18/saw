import { describe, expect, it } from "vitest";

import TOOL_TABLES from "../../crates/saw-core/src/tool_input/tools.json";
import PLACEHOLDER_CASES from "../../crates/saw-core/tests/placeholder_cases.json";
import { createFakeBridge } from "../testing/fakeBridge";
import { askedOf, everyListedOperation, fieldsReadFor, idsWithNames, LEAVE_VOLUME, listedFields, listedOperations, NO_SOUND, notesToTransform, propertiesOf, saidOf, type ToolName, UNCHANGED } from "./toolRequests";

interface PlaceholderCase {
  readonly tool: ToolName;
  readonly sent: unknown;
  readonly fields: unknown;
}

const refusalOf = (checked: object) => ("refusal" in checked ? checked.refusal : null);

describe("the fields the page hands the core", () => {
  it("are the fields as given, a field left out staying out", () => {
    expect(fieldsReadFor("read_region", { start_bar: 2, end_bar: 5 })).toEqual({ start_bar: 2, end_bar: 5 });
    expect(fieldsReadFor("write_notes", { track: "Synth", extend: true })).toEqual({ track: "Synth", extend: true, variation: null });
  });

  it("are no fields at all for an input that is none", () => {
    expect(fieldsReadFor("read_region", undefined)).toEqual({});
    expect(fieldsReadFor("read_region", null)).toEqual({});
  });

  it("say null for a field a strict tool leaves alone with 0, -1, empty or blank text, or unchanged", () => {
    expect(fieldsReadFor("change_clip", { operation: "split", track: "Synth", bar: 3, name: "  ", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "", seconds: -1 })).toEqual({
      operation: "split",
      track: "Synth",
      bar: 3,
      name: null,
      to_bar: null,
      start_bar: null,
      end_bar: null,
      to_track: null,
      seconds: null,
    });
    expect(fieldsReadFor("mix_track", { track: "Bass", volume: -1 })).toMatchObject({ volume: null });
    expect(fieldsReadFor("set_project", { key_root: "unchanged", key_scale: "unchanged", tempo_bpm: 0 })).toMatchObject({
      key_root: null,
      key_scale: null,
      tempo_bpm: null,
    });
    expect(fieldsReadFor("change_track", { operation: "rename", sound: "none" })).toMatchObject({ sound: null });
  });

  it("keep a value that only looks like leaving alone in a field that does not take it so", () => {
    expect(fieldsReadFor("write_notes", { track: "", notes: "" })).toMatchObject({ track: "", notes: "" });
    expect(fieldsReadFor("copy_bars", { times: 0 })).toMatchObject({ times: 0 });
  });

  it('say a switch as true for "on", false for "off" and null for "unchanged" or left out', () => {
    expect(fieldsReadFor("mix_track", { track: "Bass", muted: "on", soloed: "off" })).toMatchObject({ muted: true, soloed: false });
    expect(fieldsReadFor("mix_track", { track: "Bass", muted: "unchanged" })).toMatchObject({ muted: null, soloed: null });
    expect(fieldsReadFor("set_notes_behind", { all: "on", on_others: "off", others_here: "unchanged" })).toMatchObject({
      all: true,
      on_others: false,
      others_here: null,
    });
    expect(fieldsReadFor("set_view", { key_snap: "off" })).toMatchObject({ key_snap: false });
    expect(fieldsReadFor("set_view", { metronome: "on" })).toMatchObject({ metronome: true });
    expect(fieldsReadFor("set_view", { count_in: "off" })).toMatchObject({ count_in: false });
    expect(fieldsReadFor("set_view", { record_snap: "on" })).toMatchObject({ record_snap: true });
    expect(fieldsReadFor("set_view", { clips_strip: "off" })).toMatchObject({ clips_strip: false });
    expect(fieldsReadFor("set_view", { sound_menus: "on" })).toMatchObject({ sound_menus: true });
  });

  it("keep a switch that is not one of its words as it is, for the core to refuse", () => {
    expect(fieldsReadFor("mix_track", { track: "Bass", muted: "yes" })).toMatchObject({ muted: "yes" });
  });

  it.each(PLACEHOLDER_CASES as readonly PlaceholderCase[])("are what the core reads from $tool $sent", ({ tool, sent, fields }) => {
    expect(fieldsReadFor(tool, sent)).toEqual(fields);
  });

  it("leave a field alone with the words the tools' descriptions give for it", () => {
    expect(TOOL_TABLES.mix_track.unused.volume).toBe(LEAVE_VOLUME);
    expect(TOOL_TABLES.change_track.unused.sound).toBe(NO_SOUND);
    expect(TOOL_TABLES.set_project.unused.key_root).toBe(UNCHANGED);
    expect(TOOL_TABLES.set_view.unused.grid).toBe(UNCHANGED);
  });
});

describe("the input as the agent said it", () => {
  it("is its JSON, or undefined for none", () => {
    expect(saidOf({ start_bar: 0, end_bar: 2 })).toBe('{"start_bar":0,"end_bar":2}');
    expect(saidOf(undefined)).toBe("undefined");
  });
});

describe("asking the core what a tool call asks for", () => {
  it("hands it the fields read and the input as said, and gives back its request", async () => {
    const bridge = createFakeBridge();
    const input = { operation: "split", track: "Synth", bar: 3, name: "", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "" };

    expect(await askedOf(bridge, "change_clip", input)).toEqual({ type: "split", track: "Synth", bar: 3 });
    expect(bridge.toolRequestCalls).toEqual([{ tool: "change_clip", fields: fieldsReadFor("change_clip", input), said: JSON.stringify(input) }]);
  });

  it("passes on the core's refusal", async () => {
    await expect(askedOf(createFakeBridge(), "read_region", { start_bar: 0, end_bar: 2 })).rejects.toBe(
      'INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got {"start_bar":0,"end_bar":2}',
    );
  });
});

describe("the notes transform_notes acts on", () => {
  const TRANSPOSE = { type: "transpose", semitones: 7 } as const;
  const SELECTED = [{ clipId: 1, noteId: 2 }];
  const summary = "The synth up a fifth.";

  it("are the bars of the track the core read, with the pitches named and its summary", () => {
    expect(notesToTransform({ target: "bars", track: "Drums", startBar: 2, endBar: 3, pitches: "closed-hat, open-hat", transforms: [TRANSPOSE], extend: false, summary }, SELECTED, null)).toEqual({
      request: { notes: null, track: "Drums", startBar: 2, endBar: 3, pitches: "closed-hat, open-hat", transforms: [TRANSPOSE], into: null, summary },
    });
  });

  it("are a copy of the notes selected, for the selection, with its summary", () => {
    const checked = notesToTransform({ target: "selection", transforms: [TRANSPOSE], extend: true, summary }, SELECTED, 4);
    expect(checked).toEqual({ request: { notes: SELECTED, track: null, startBar: null, endBar: null, pitches: null, transforms: [TRANSPOSE], into: 4, summary } });
    expect("request" in checked && checked.request.notes).not.toBe(SELECTED);
  });

  it("are refused, saying to name bars, for the selection when nothing is selected", () => {
    expect(refusalOf(notesToTransform({ target: "selection", transforms: [TRANSPOSE], extend: false, summary }, [], null))).toBe(
      'INVALID_INPUT: nothing is selected, so there is no selection to transform. Use target "bars" with a track and a range of bars.',
    );
  });
});

describe("a list of what the core has, for the model", () => {
  it("says each one's word with its name", () => {
    expect(idsWithNames([{ id: "major", name: "Major" }, { id: "dorian", name: "Dorian" }])).toBe("major (Major), dorian (Dorian)");
  });
});

describe("a tool's fields and operations, as the core lists them", () => {
  const form = { type: "integer" };

  it("give a tool's properties in the core's order, whatever order the forms are written in", () => {
    expect(Object.keys(propertiesOf("read_region", { end_bar: form, start_bar: form }))).toEqual(["start_bar", "end_bar"]);
    expect(listedFields("read_region")).toEqual(["start_bar", "end_bar"]);
  });

  it("refuse to build a tool missing a form for a field the core lists", () => {
    expect(() => propertiesOf("read_region", { start_bar: form })).toThrow('read_region\'s fields are not as the core lists them: not listed [], missing ["end_bar"]');
  });

  it("refuse to build a tool with a form for a field the core does not list", () => {
    expect(() => propertiesOf("read_region", { start_bar: form, end_bar: form, bars: form })).toThrow('not listed ["bars"], missing []');
  });

  it("are none for a tool with no operation field", () => {
    expect(listedOperations("mix_track")).toEqual([]);
    expect(listedOperations("change_track")).toContain("set_pan");
  });
});

describe("a table with an entry for each of a tool's operations", () => {
  const everySetAsideOperation = Object.fromEntries(listedOperations("set_aside_proposals").map((operation) => [operation, operation]));

  it("is handed back as it is when it has every operation the core lists", () => {
    expect(everyListedOperation("the test's", "set_aside_proposals", everySetAsideOperation)).toBe(everySetAsideOperation);
  });

  it("is refused when it misses an operation the core lists, saying whose table it is", () => {
    const { bring_back: _, ...missing } = everySetAsideOperation;
    expect(() => everyListedOperation("the test's", "set_aside_proposals", missing)).toThrow(
      'the test\'s set_aside_proposals operations are not as the core lists them: not listed [], missing ["bring_back"]',
    );
  });

  it("is refused when it has an operation the core does not list", () => {
    expect(() => everyListedOperation("the test's", "set_aside_proposals", { ...everySetAsideOperation, sing: "sing" })).toThrow('not listed ["sing"], missing []');
  });
});
