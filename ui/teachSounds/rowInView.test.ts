import { describe, expect, it } from "vitest";

import { scrollTopShowingARowThatGainedAHit } from "./rowInView";

const ROWS = ["clave", "cowbell", "crash", "open hat", "closed hat", "snare", "rim", "kick"];
const TWO_ROWS_HIGH = { scrollHeight: 208, clientHeight: 52 };
const AT_THE_FOOT = { ...TWO_ROWS_HIGH, scrollTop: 156 };

describe("where the rows scroll to when a row gains a hit", () => {
  it("brings a row above the view to the view's top", () => {
    expect(scrollTopShowingARowThatGainedAHit(ROWS, ["kick"], ["kick", "cowbell"], AT_THE_FOOT)).toBe(26);
  });

  it("brings a row below the view to the view's foot", () => {
    expect(scrollTopShowingARowThatGainedAHit(ROWS, ["cowbell"], ["cowbell", "snare"], { ...TWO_ROWS_HIGH, scrollTop: 0 })).toBe(104);
  });

  it("stays put when the row is already in view", () => {
    expect(scrollTopShowingARowThatGainedAHit(ROWS, ["kick"], ["kick", "rim"], AT_THE_FOOT)).toBe(156);
  });

  it("starts from the foot when the view was scrolled past it, as a page that has not been laid out reports", () => {
    expect(scrollTopShowingARowThatGainedAHit(ROWS, [], ["kick", "snare"], { ...TWO_ROWS_HIGH, scrollTop: 208 })).toBe(130);
    expect(scrollTopShowingARowThatGainedAHit(ROWS, [], ["kick"], { ...TWO_ROWS_HIGH, scrollTop: 208 })).toBe(156);
  });

  it("stays put when no row gained a hit, a row that lost its hits included", () => {
    expect(scrollTopShowingARowThatGainedAHit(ROWS, ["kick", "cowbell"], ["kick"], AT_THE_FOOT)).toBe(156);
    expect(scrollTopShowingARowThatGainedAHit(ROWS, ["kick"], ["kick"], AT_THE_FOOT)).toBe(156);
  });
});
