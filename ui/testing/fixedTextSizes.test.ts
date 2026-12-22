import { describe, expect, it } from "vitest";

import { fixedTextPartsOf, overBudget, sizesByPart, type FixedTextBudget } from "./fixedTextSizes";

const tool = (name: string, description: string, deferred = false) => ({
  name,
  description,
  input_schema: { type: "object" },
  ...(deferred && { defer_loading: true }),
});

const BUDGET: FixedTextBudget = { total: 1_000, perTool: 200, ownCaps: { big: 400 } };

describe("the parts of the fixed text", () => {
  it("counts the system prompt up to and with its cached block, not the part after it that varies", () => {
    const parts = fixedTextPartsOf({ system: [{ text: "fixed", cache_control: {} }, { text: "varying" }] });

    expect(parts).toEqual([{ kind: "system prompt", name: "system prompt", characters: 5 }]);
  });

  it("counts the whole system prompt when it has no breakpoint", () => {
    expect(fixedTextPartsOf({ system: "all of it" })[0].characters).toBe(9);
    expect(fixedTextPartsOf({ system: [{ text: "one" }, { text: "two" }] })[0].characters).toBe(6);
  });

  it("counts each tool as the JSON sent, and leaves out a deferred tool", () => {
    const sent = tool("read", "Reads.");
    const parts = fixedTextPartsOf({ system: "", tools: [sent, tool("rare", "Seldom.", true)] });

    expect(parts.map((part) => part.name)).toEqual(["system prompt", "read"]);
    expect(parts[1].characters).toBe(JSON.stringify(sent).length);
  });
});

describe("what is over budget", () => {
  const part = (name: string, characters: number, kind: "tool" | "system prompt" = "tool") => ({ kind, name, characters });

  it("is nothing when the whole and every tool are within", () => {
    expect(overBudget([part("system prompt", 400, "system prompt"), part("a", 200), part("big", 400)], BUDGET)).toEqual([]);
  });

  it("names the whole when it passes the total", () => {
    expect(overBudget([part("system prompt", 1_001, "system prompt")], BUDGET)).toEqual(["all of it: 1,001 characters, budget 1,000"]);
  });

  it("names a tool past its cap, and a tool with its own cap against that cap", () => {
    expect(overBudget([part("a", 201), part("big", 401), part("system prompt", 300, "system prompt")], BUDGET)).toEqual([
      "tool a: 201 characters, cap 200",
      "tool big: 401 characters, cap 400",
    ]);
  });
});

describe("the sizes printed on failure", () => {
  it("lists them by part, largest first, with the total", () => {
    const listed = sizesByPart([
      { kind: "tool", name: "small", characters: 12 },
      { kind: "system prompt", name: "system prompt", characters: 69_249 },
      { kind: "tool", name: "set_view", characters: 15_402 },
    ]);

    expect(listed).toBe([" 69,249  system prompt", " 15,402  tool set_view", "     12  tool small", " 84,663  in all, 3 parts"].join("\n"));
  });
});
