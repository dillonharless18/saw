import { describe, expect, it } from "vitest";

import type { ToolCall } from "../model/provider";
import { describeToolCall } from "./toolActivity";

const call = (name: string, input: unknown): ToolCall => ({ id: "t1", name, input });

describe("what the panel says Claude is doing while a tool runs", () => {
  it("names the bars Claude reads", () => {
    expect(describeToolCall(call("read_region", { start_bar: 1, end_bar: 4 }))).toBe("Reading bars 1 to 4…");
  });

  it("names the bars Claude writes", () => {
    expect(describeToolCall(call("write_notes", { start_bar: 5, end_bar: 8, notes: "" }))).toBe("Writing notes for bars 5 to 8…");
  });

  it("says a transform of the selection changes the selected notes", () => {
    expect(describeToolCall(call("transform_notes", { target: "selection", start_bar: null }))).toBe("Changing the selected notes…");
  });

  it("names the bars of a transform of a track", () => {
    expect(describeToolCall(call("transform_notes", { target: "track", start_bar: 2, end_bar: 3 }))).toBe(
      "Changing the notes in bars 2 to 3…",
    );
  });

  it("names one bar copied once", () => {
    expect(describeToolCall(call("copy_bars", { from_start_bar: 1, from_end_bar: 1, to_start_bar: 2, times: 1 }))).toBe(
      "Copying bar 1 to bar 2…",
    );
  });

  it("names a range of bars copied, and how many times when it is more than once", () => {
    expect(describeToolCall(call("copy_bars", { from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 3 }))).toBe(
      "Copying bars 1 to 4 to bar 5, 3 times…",
    );
  });

  it("says the project, the tracks or the view is changing", () => {
    expect(describeToolCall(call("set_project", {}))).toBe("Changing the project…");
    expect(describeToolCall(call("change_track", {}))).toBe("Changing the tracks…");
    expect(describeToolCall(call("set_view", {}))).toBe("Changing the view…");
    expect(describeToolCall(call("set_notes_behind", {}))).toBe("Changing the view…");
  });

  it("names the track whose mix is set", () => {
    expect(describeToolCall(call("mix_track", { track: "Bass" }))).toBe("Setting how Bass is heard…");
  });

  it("names a tool it does not know", () => {
    expect(describeToolCall(call("play", {}))).toBe("Using play…");
    expect(describeToolCall(call("toString", {}))).toBe("Using toString…");
  });

  it("describes a call that came with no input", () => {
    expect(describeToolCall(call("set_project", null))).toBe("Changing the project…");
  });
});
