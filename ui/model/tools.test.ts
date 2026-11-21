import { describe, expect, it } from "vitest";

import { createFakeBridge } from "../testing/fakeBridge";
import { readRegionTool, writeNotesTool } from "./tools";

describe("the read_region tool", () => {
  it("reads the bars the model names", async () => {
    const bridge = createFakeBridge();
    const text = await readRegionTool(bridge).run({ start_bar: 1, end_bar: 2 });
    expect(bridge.regionCalls).toEqual([{ startBar: 1, endBar: 2 }]);
    expect(text).toBe("notes in bars 1 to 2");
  });

  it("refuses input that is not two whole bar numbers, without calling the core", async () => {
    const bridge = createFakeBridge();
    const tool = readRegionTool(bridge);
    await expect(tool.run({ start_bar: 1 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ start_bar: "1", end_bar: 2 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ start_bar: 1.5, end_bar: 2 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run(null)).rejects.toThrow("INVALID_INPUT");
    // Values the core's bar count cannot hold would fail in transit with no useful message.
    await expect(tool.run({ start_bar: -1, end_bar: 2 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ start_bar: 1, end_bar: 2 ** 40 })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.regionCalls).toEqual([]);
  });

  it("passes on the core's explanation of a bad range", async () => {
    const bridge = createFakeBridge();
    bridge.region = () => {
      // Tauri rejects with the command's error string.
      throw "bad bar range: start_bar 3, end_bar 2.";
    };
    await expect(readRegionTool(bridge).run({ start_bar: 3, end_bar: 2 })).rejects.toThrow(
      "bad bar range: start_bar 3, end_bar 2.",
    );
  });

  it("has a schema strict tool use accepts", () => {
    const { inputSchema } = readRegionTool(createFakeBridge()).spec;
    expect(inputSchema).toMatchObject({ required: ["start_bar", "end_bar"], additionalProperties: false });
  });
});

describe("the write_notes tool", () => {
  const INPUT = { track: "Synth", start_bar: 1, end_bar: 2, notes: "1.1.000 C4 1/4 v100" };

  it("proposes the notes, reports the proposal to the app and the summary to the model", async () => {
    const bridge = createFakeBridge();
    const proposed: (number | undefined)[] = [];
    const tool = writeNotesTool(bridge, (project) => proposed.push(project.proposal?.id));

    const result = await tool.run(INPUT);

    expect(bridge.writeCalls).toEqual([
      { track: "Synth", startBar: 1, endBar: 2, notes: "1.1.000 C4 1/4 v100", variation: null, into: null },
    ]);
    expect(result).toBe("Proposed 0 notes.");
    expect(proposed).toEqual([1]);
  });

  it("refuses malformed input without calling the core", async () => {
    const bridge = createFakeBridge();
    const tool = writeNotesTool(bridge, () => {});
    await expect(tool.run({ ...INPUT, track: 1 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ ...INPUT, notes: ["1.1.000 C4 1/4 v100"] })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ ...INPUT, start_bar: 0 })).rejects.toThrow("INVALID_INPUT");
    await expect(tool.run({ track: "Synth", notes: "" })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.writeCalls).toEqual([]);
  });

  it("passes on the core's explanation of bad notes and proposes nothing", async () => {
    const bridge = createFakeBridge();
    bridge.refuseWrite = "line 1 `1.1.000 H4 1/4 v100`: pitch `H4` is not a note name";
    const proposed: unknown[] = [];
    const tool = writeNotesTool(bridge, (project) => proposed.push(project));

    await expect(tool.run(INPUT)).rejects.toThrow("pitch `H4` is not a note name");
    expect(proposed).toEqual([]);
  });

  it("sends a labelled variation into the proposal already written for this question", async () => {
    const bridge = createFakeBridge();
    let answering: number | null = null;
    const tool = writeNotesTool(bridge, (project) => (answering = project.proposal?.id ?? null), {
      answering: () => answering,
      open: () => null,
    });

    await tool.run({ ...INPUT, variation: "busy" });
    await tool.run({ ...INPUT, variation: " sparse " });

    expect(bridge.writeCalls.map((w) => [w.variation, w.into])).toEqual([
      ["busy", null],
      ["sparse", 1],
    ]);
    expect(bridge.openProposal?.variations.map((v) => v.label)).toEqual(["busy", "sparse"]);
  });

  it("adds a variation to the set already open when asked to extend it", async () => {
    const bridge = createFakeBridge();
    const openBefore = 7; // a set from an earlier question
    const tool = writeNotesTool(bridge, () => {}, { answering: () => null, open: () => openBefore });

    await tool.run({ ...INPUT, variation: "4", extend: true });
    await tool.run({ ...INPUT, variation: "5", extend: false });

    expect(bridge.writeCalls.map((w) => [w.variation, w.into])).toEqual([
      ["4", openBefore],
      ["5", null],
    ]);
  });

  it("ignores extend for a write with no label, and when nothing is open", async () => {
    const bridge = createFakeBridge();
    const open = writeNotesTool(bridge, () => {}, { answering: () => null, open: () => 7 });
    const nothingOpen = writeNotesTool(bridge, () => {}, { answering: () => null, open: () => null });

    await open.run({ ...INPUT, variation: null, extend: true });
    await nothingOpen.run({ ...INPUT, variation: "4", extend: true });

    expect(bridge.writeCalls.map((w) => [w.variation, w.into])).toEqual([
      [null, null],
      ["4", null],
    ]);
  });

  it("refuses an extend that is not true or false", async () => {
    const bridge = createFakeBridge();
    const tool = writeNotesTool(bridge, () => {});
    await expect(tool.run({ ...INPUT, variation: "4", extend: "yes" })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.writeCalls).toEqual([]);
  });

  it("starts a new proposal for an unlabelled write, even while answering with one open", async () => {
    const bridge = createFakeBridge();
    const tool = writeNotesTool(bridge, () => {}, { answering: () => 1, open: () => 1 });

    await tool.run({ ...INPUT, variation: null });

    expect(bridge.writeCalls[0]).toMatchObject({ variation: null, into: null });
  });

  it("refuses a label that is not text", async () => {
    const bridge = createFakeBridge();
    const tool = writeNotesTool(bridge, () => {});
    await expect(tool.run({ ...INPUT, variation: 2 })).rejects.toThrow("INVALID_INPUT");
    expect(bridge.writeCalls).toEqual([]);

    // An empty label is how a model often says "none": a plain write.
    await tool.run({ ...INPUT, variation: "  " });
    expect(bridge.writeCalls[0]).toMatchObject({ variation: null, into: null });
  });

  it("accepts an empty string, which clears the bars", async () => {
    const bridge = createFakeBridge();
    await writeNotesTool(bridge, () => {}).run({ ...INPUT, notes: "" });
    expect(bridge.writeCalls[0].notes).toBe("");
  });
});
