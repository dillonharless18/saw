import { describe, expect, it } from "vitest";

import { createFakeBridge } from "../testing/fakeBridge";
import { readRegionTool } from "./tools";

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
