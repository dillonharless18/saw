import { describe, expect, it } from "vitest";

import { PRICES_READ_ON } from "./prices";
import { NO_TOKENS, NOTHING_SPENT, NOTHING_SPENT_IN_CHAT, costOf, spentAfter, spentInChatAfter, tokenTotal, type CallUsage, type TokenUse } from "./usage";

const MILLION = 1_000_000;

const tokens = (some: Partial<TokenUse>): TokenUse => ({ ...NO_TOKENS, ...some });

const onOpus55 = (some: Partial<TokenUse>): CallUsage => ({ model: "claude-opus-5-5", tokens: tokens(some) });

describe("what a call costs", () => {
  it.each([
    ["input", { input: MILLION }, 4],
    ["a write to the 5-minute cache", { cacheWritten5m: MILLION }, 5],
    ["a write to the 1-hour cache", { cacheWritten1h: MILLION }, 8],
    ["a cache read", { cacheRead: MILLION }, 0.2],
    ["output", { output: MILLION }, 20],
  ])("prices a million tokens of %s on Opus 5.5 at its published rate", (_kind, some, dollars) => {
    expect(costOf(onOpus55(some))).toBeCloseTo(dollars, 10);
  });

  it("says the prices were read on the day the 5.6 models were added", () => {
    expect(PRICES_READ_ON).toBe("2026-12-21");
  });

  it("prices Opus 5.6 at Opus 5.5's published rates", () => {
    const every = tokens({ input: MILLION, cacheWritten5m: MILLION, cacheWritten1h: MILLION, cacheRead: MILLION, output: MILLION });
    expect(costOf({ model: "claude-opus-5-6", tokens: every })).toBeCloseTo(4 + 5 + 8 + 0.2 + 20, 10);
  });

  it("adds every kind of token in one call", () => {
    const call = onOpus55({ input: 1_000, cacheWritten5m: 2_000, cacheWritten1h: 45_000, cacheRead: 100_000, output: 3_000 });
    expect(costOf(call)).toBeCloseTo((1_000 * 4 + 2_000 * 5 + 45_000 * 8 + 100_000 * 0.2 + 3_000 * 20) / MILLION, 10);
  });

  it.each(["claude-opus-5", "claude-opus-4-8"])("prices a fallback on %s at that model's rates", (model) => {
    const call: CallUsage = { model, tokens: tokens({ input: MILLION, cacheWritten1h: MILLION, cacheRead: MILLION, output: MILLION }) };
    expect(costOf(call)).toBeCloseTo(5 + 10 + 0.5 + 25, 10);
  });

  it.each([
    ["claude-sonnet-5-6", 2 + 2.5 + 4 + 0.1 + 10],
    ["claude-sonnet-5-5", 2 + 2.5 + 4 + 0.1 + 10],
    ["claude-sonnet-5", 2 + 2.5 + 4 + 0.2 + 10],
  ])("prices a million tokens of each kind on %s at its published rates", (model, dollars) => {
    const call: CallUsage = { model, tokens: tokens({ input: MILLION, cacheWritten5m: MILLION, cacheWritten1h: MILLION, cacheRead: MILLION, output: MILLION }) };
    expect(costOf(call)).toBeCloseTo(dollars, 10);
  });

  const onHaiku55 = (some: Partial<TokenUse>): CallUsage => ({ model: "claude-haiku-5-5", tokens: tokens(some) });

  it("prices Haiku 5.5 at its rates for a prompt of up to 100,000 tokens", () => {
    const call = onHaiku55({ input: 10_000, cacheWritten5m: 10_000, cacheWritten1h: 30_000, cacheRead: 50_000, output: 1_000 });
    expect(costOf(call)).toBeCloseTo((10_000 * 0.1 + 10_000 * 0.125 + 30_000 * 0.2 + 50_000 * 0.01 + 1_000 * 0.5) / MILLION, 10);
  });

  it("prices Haiku 5.5 at its higher rates once the prompt, cache reads and writes included, is over 100,000 tokens", () => {
    const call = onHaiku55({ input: 1, cacheWritten5m: 10_000, cacheWritten1h: 40_000, cacheRead: 50_000, output: 1_000 });
    expect(costOf(call)).toBeCloseTo((1 * 0.5 + 10_000 * 0.625 + 40_000 * 1 + 50_000 * 0.05 + 1_000 * 2.5) / MILLION, 10);
  });

  it("knows no price for a model it has no rates for", () => {
    expect(costOf({ model: "claude-unheard-of", tokens: tokens({ input: 10 }) })).toBeNull();
  });
});

describe("what a chat has spent", () => {
  it("starts at nothing", () => {
    expect(NOTHING_SPENT).toEqual({ tokens: NO_TOKENS, dollars: 0, unpriced: false });
    expect(tokenTotal(NOTHING_SPENT.tokens)).toBe(0);
  });

  it("adds up the tokens and the dollars of every call, call by call", () => {
    const first = onOpus55({ cacheWritten1h: 45_000, output: 500 });
    const second = onOpus55({ input: 300, cacheRead: 45_000, output: 1_200 });
    const fallback: CallUsage = { model: "claude-opus-5", tokens: tokens({ input: 46_000, output: 800 }) };

    const spent = spentAfter(spentAfter(NOTHING_SPENT, [first]), [second, fallback]);

    expect(spent.tokens).toEqual(tokens({ input: 46_300, cacheWritten1h: 45_000, cacheRead: 45_000, output: 2_500 }));
    expect(spent.dollars).toBeCloseTo(costOf(first)! + costOf(second)! + costOf(fallback)!, 10);
    expect(spent.unpriced).toBe(false);
  });

  it("counts every token in the total, cache included", () => {
    expect(tokenTotal(tokens({ input: 1, cacheWritten5m: 2, cacheWritten1h: 3, cacheRead: 4, output: 5 }))).toBe(15);
  });

  it("counts the tokens of a call it cannot price, and says the dollars leave it out", () => {
    const spent = spentAfter(NOTHING_SPENT, [onOpus55({ output: 1_000 }), { model: "claude-unheard-of", tokens: tokens({ output: 1_000 }) }]);

    expect(spent.tokens.output).toBe(2_000);
    expect(spent.dollars).toBeCloseTo(0.02, 10);
    expect(spent.unpriced).toBe(true);
  });

  it("leaves what was spent alone when there are no calls", () => {
    const spent = spentAfter(NOTHING_SPENT, [onOpus55({ input: 5 })]);
    expect(spentAfter(spent, [])).toEqual(spent);
  });
});

describe("what bringing the earlier chat back cost", () => {
  const call = onOpus55({ input: 100, output: 10 });

  it("counts every call in the whole, and only the calls that bring the earlier chat back in what restoring it cost", () => {
    const restoring = spentInChatAfter(NOTHING_SPENT_IN_CHAT, [call], true);
    const asking = spentInChatAfter(restoring, [call], false);

    expect(asking.spent).toEqual(spentAfter(NOTHING_SPENT, [call, call]));
    expect(asking.restored).toEqual(spentAfter(NOTHING_SPENT, [call]));
  });

  it("spends nothing on restoring a chat that was never brought back", () => {
    expect(spentInChatAfter(NOTHING_SPENT_IN_CHAT, [call], false).restored).toEqual(NOTHING_SPENT);
  });
});

describe("a call Anthropic does not bill", () => {
  const unbilled: CallUsage = { ...onOpus55({ input: 12, cacheWritten1h: 45_000 }), unbilled: true };

  it("costs nothing", () => {
    expect(costOf(unbilled)).toBe(0);
  });

  it("still adds its tokens to what was spent", () => {
    const spent = spentAfter(NOTHING_SPENT, [unbilled]);
    expect(spent).toEqual({ tokens: tokens({ input: 12, cacheWritten1h: 45_000 }), dollars: 0, unpriced: false });
  });
});
