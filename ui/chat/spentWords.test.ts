import { describe, expect, it } from "vitest";

import { NO_TOKENS, NOTHING_SPENT, type Spent } from "../model/usage";
import { dollarsWorded, spentBreakdown, spentSummary } from "./spentWords";

const spent = (some: Partial<Spent>): Spent => ({ ...NOTHING_SPENT, ...some });

describe("how what Claude spent is worded", () => {
  it.each([
    [0, "$0.00"],
    [0.004, "under $0.01"],
    [0.01, "$0.01"],
    [0.314, "$0.31"],
    [12.5, "$12.50"],
    [1234.5, "$1,234.50"],
  ])("words %d dollars as %s", (dollars, words) => {
    expect(dollarsWorded(dollars)).toBe(words);
  });

  it("sums every token into one line with the dollars", () => {
    const tokens = { input: 300, cacheWritten5m: 0, cacheWritten1h: 45_000, cacheRead: 6_000, output: 1_045 };
    expect(spentSummary("This chat", spent({ tokens, dollars: 0.314 }))).toBe("This chat: 52,345 tokens · $0.31");
  });

  it("says one token in the singular", () => {
    expect(spentSummary("This chat", spent({ tokens: { ...NO_TOKENS, output: 1 } }))).toBe("This chat: 1 token · $0.00");
  });

  it("says when the dollars leave out a call it had no price for", () => {
    expect(spentSummary("This session", spent({ tokens: { ...NO_TOKENS, output: 10 }, dollars: 0.02, unpriced: true }))).toBe(
      "This session: 10 tokens · $0.02 and some unpriced",
    );
  });

  it("breaks the tokens down by kind, cache written at each lifetime", () => {
    const tokens = { input: 300, cacheWritten5m: 20, cacheWritten1h: 45_000, cacheRead: 6_000, output: 1_045 };
    expect(spentBreakdown(spent({ tokens }))).toEqual([
      ["Input", "300"],
      ["Cache written, 5 minutes", "20"],
      ["Cache written, 1 hour", "45,000"],
      ["Cache read", "6,000"],
      ["Output and thinking", "1,045"],
    ]);
  });
});
