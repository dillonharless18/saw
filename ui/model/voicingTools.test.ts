import { describe, expect, it } from "vitest";
import { chartInNumbersTool, rewriteChordsTool, suggestSubstitutionsTool, voiceChordsTool, writeFromNumbersTool } from "./tools";

describe("the voicing and rewriting tools", () => {
  it("change nothing outright, ask for every field, and name the method only when asked why", () => {
    const unused = { writeNotes: async () => Promise.reject(new Error("unused")) };
    for (const tool of [voiceChordsTool(unused, () => null, () => {}), suggestSubstitutionsTool(() => null), rewriteChordsTool(unused, () => null, () => {})]) {
      expect(tool.spec.strict).toBe(false);
      expect(tool.spec.description).toContain("only when the user asks why");
      const schema = tool.spec.inputSchema as { properties: Record<string, unknown>; required: string[] };
      expect(schema.required.sort()).toEqual(Object.keys(schema.properties).sort());
    }
  });

  it("are refused while no project is open", async () => {
    await expect(suggestSubstitutionsTool(() => null).run({ track: "Keys", start_bar: 0, end_bar: 0 })).rejects.toThrow("No project is open.");
  });
});

describe("the number chart tools", () => {
  it("change nothing outright and ask for every field", () => {
    const unused = { writeNotes: async () => Promise.reject(new Error("unused")) };
    for (const tool of [chartInNumbersTool(() => null), writeFromNumbersTool(unused, () => null, () => {})]) {
      expect(tool.spec.strict).toBe(false);
      const schema = tool.spec.inputSchema as { properties: Record<string, unknown>; required: string[] };
      expect(schema.required.sort()).toEqual(Object.keys(schema.properties).sort());
    }
  });
});
