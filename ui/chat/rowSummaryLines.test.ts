import { describe, expect, it } from "vitest";

import { declares, rule } from "../testing/themeRules";

const CLOSED = ".proposal-row-summary-text";
const OPENED = ".proposal-row-summary.is-opened .proposal-row-summary-text";

describe("a track's summary on a proposal card", () => {
  it("wraps onto a second line, so a summary up to two lines shows whole", () => {
    expect(rule(".proposal-row-summary")).not.toContain("white-space");
    expect(rule(CLOSED)).not.toContain("white-space");
    expect(declares(CLOSED, "display", "-webkit-box")).toBe(true);
    expect(declares(CLOSED, "-webkit-box-orient", "vertical")).toBe(true);
  });

  it("is cut after two lines with an ellipsis", () => {
    expect(declares(CLOSED, "-webkit-line-clamp", "2")).toBe(true);
    expect(declares(CLOSED, "overflow", "hidden")).toBe(true);
  });

  it("shows whole once opened", () => {
    expect(declares(OPENED, "-webkit-line-clamp", "unset")).toBe(true);
    expect(declares(OPENED, "display", "block")).toBe(true);
    expect(declares(OPENED, "overflow", "visible")).toBe(true);
  });
});
