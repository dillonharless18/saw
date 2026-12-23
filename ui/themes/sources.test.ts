import { describe, expect, it } from "vitest";

import { SAWS_OWN_YARDSTICKS, SOURCES } from "./sources";
import { APART, BOLDLY_READABLE, EASILY_READABLE, KEPT_CLEAR_DEGREES, PLAINLY_APART } from "./yardsticks";

describe("the formulas SAW's colours take from elsewhere", () => {
  it("are Oklab, WCAG's contrast and a colour-blindness simulation, and no others", () => {
    expect(SOURCES.map((source) => source.by)).toEqual(["Björn Ottosson", "W3C, Web Content Accessibility Guidelines (WCAG) 2.2", "Nicolas Burrus, libDaltonLens"]);
  });

  it.each(SOURCES)("$by: names its page, and a licence that lets SAW be sold or given away", (source) => {
    expect(source.page).toMatch(/^https:\/\/\S+$/);
    expect(source.licence).toMatch(/Public domain|for any purpose and without fee/);
    expect(source.inItsOwnWords).not.toBe("");
    expect(source.what).not.toBe("");
  });

  it("carries the one notice a licence asks for, W3C's", () => {
    expect(SOURCES.filter((source) => source.noticeToCarry !== null).map((source) => source.noticeToCarry)).toEqual([expect.stringContaining("https://www.w3.org/TR/WCAG22/")]);
  });

  it("says which yardsticks are SAW's own and have no source, each with the number the code uses", () => {
    expect(SAWS_OWN_YARDSTICKS).toHaveLength(4);
    for (const [place, numbers] of [[APART], [PLAINLY_APART], [KEPT_CLEAR_DEGREES], [BOLDLY_READABLE, EASILY_READABLE]].entries())
      for (const number of numbers) expect(SAWS_OWN_YARDSTICKS[place]).toContain(String(number));
  });
});
