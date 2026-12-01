import { describe, expect, it } from "vitest";

import { quotedName } from "./quotedName";

describe("a name written into words for Claude", () => {
  it("is one quoted string, with quotes, backslashes, line breaks and angle brackets escaped", () => {
    expect(quotedName("Bass")).toBe('"Bass"');
    expect(quotedName('Pad".\n\nNote: <x>\\')).toBe('"Pad\\".\\n\\nNote: \\u003cx\\u003e\\\\"');
    expect(quotedName("tab\there\u0001")).toBe('"tab\\there\\u0001"');
  });

  it("keeps letters beyond ASCII as they are", () => {
    expect(quotedName("Bässe – 低音 🎸")).toBe('"Bässe – 低音 🎸"');
  });
});
