import { describe, expect, it } from "vitest";

import PLACEHOLDERS from "../../crates/saw-core/src/tool_input/placeholders.json";
import PLACEHOLDER_CASES from "../../crates/saw-core/tests/placeholder_cases.json";
import { createFakeBridge } from "../testing/fakeBridge";
import { askedOf, fieldsReadFor, idsWithNames, LEAVE_VOLUME, NO_SOUND, notesToTransform, saidOf, type ToolName, UNCHANGED } from "./toolRequests";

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
    expect(fieldsReadFor("change_clip", { operation: "split", track: "Synth", bar: 3, name: "  ", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "" })).toEqual({
      operation: "split",
      track: "Synth",
      bar: 3,
      name: null,
      to_bar: null,
      start_bar: null,
      end_bar: null,
      to_track: null,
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
  });

  it("keep a switch that is not one of its words as it is, for the core to refuse", () => {
    expect(fieldsReadFor("mix_track", { track: "Bass", muted: "yes" })).toMatchObject({ muted: "yes" });
  });

  it.each(PLACEHOLDER_CASES as readonly PlaceholderCase[])("are what the core reads from $tool $sent", ({ tool, sent, fields }) => {
    expect(fieldsReadFor(tool, sent)).toEqual(fields);
  });

  it("leave a field alone with the words the tools' descriptions give for it", () => {
    expect(PLACEHOLDERS.mix_track.unused.volume).toBe(LEAVE_VOLUME);
    expect(PLACEHOLDERS.change_track.unused.sound).toBe(NO_SOUND);
    expect(PLACEHOLDERS.set_project.unused.key_root).toBe(UNCHANGED);
    expect(PLACEHOLDERS.set_view.unused.grid).toBe(UNCHANGED);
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

  it("are the bars of the track the core read, with its summary", () => {
    expect(notesToTransform({ target: "bars", track: "Synth", startBar: 2, endBar: 3, transform: TRANSPOSE, summary }, SELECTED)).toEqual({
      request: { notes: null, track: "Synth", startBar: 2, endBar: 3, transform: TRANSPOSE, summary },
    });
  });

  it("are a copy of the notes selected, for the selection, with its summary", () => {
    const checked = notesToTransform({ target: "selection", transform: TRANSPOSE, summary }, SELECTED);
    expect(checked).toEqual({ request: { notes: SELECTED, track: null, startBar: null, endBar: null, transform: TRANSPOSE, summary } });
    expect("request" in checked && checked.request.notes).not.toBe(SELECTED);
  });

  it("are refused, saying to name bars, for the selection when nothing is selected", () => {
    expect(refusalOf(notesToTransform({ target: "selection", transform: TRANSPOSE, summary }, []))).toBe(
      'INVALID_INPUT: nothing is selected, so there is no selection to transform. Use target "bars" with a track and a range of bars.',
    );
  });
});

describe("a list of what the core has, for the model", () => {
  it("says each one's word with its name", () => {
    expect(idsWithNames([{ id: "major", name: "Major" }, { id: "dorian", name: "Dorian" }])).toBe("major (Major), dorian (Dorian)");
  });
});
