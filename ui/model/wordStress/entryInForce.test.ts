import { describe, expect, it } from "vitest";
import { digitsAnswers, entryInForce, isSavedIn, keyToSave, placeMarkHolds, savedKey } from "./entryInForce";
import { known, UNKNOWN, type StressAnswer } from "./port";

describe("the saved entry in force for a word", () => {
  it("is a mark, a way, a listed stress or a dictionary entry under the word as spelled, else under it without the apostrophes at its ends", () => {
    for (const saved of ["marks", "ways", "word lists", "dictionary"] as const) {
      expect(entryInForce(saved, isSavedIn({ comin: "10" }), "comin'")).toBe("comin");
      expect(entryInForce(saved, isSavedIn({ comin: "10", "comin'": "01" }), "comin'")).toBe("comin'");
      expect(entryInForce(saved, isSavedIn({ em: "1" }), "'em")).toBe("em");
      expect(entryInForce(saved, isSavedIn({ comin: "10" }), "goin'")).toBeUndefined();
      expect(entryInForce(saved, isSavedIn(undefined), "sky")).toBeUndefined();
    }
  });

  it("is a split under the word without the apostrophes at its ends only, as the syllables must spell it", () => {
    expect(entryInForce("splits", isSavedIn({ comin: "co-min" }), "comin'")).toBe("comin");
    expect(entryInForce("splits", isSavedIn({ "comin'": "co-min" }), "comin'")).toBeUndefined();
  });

  it("is where a change goes, or where a new entry is saved when none is in force", () => {
    expect(keyToSave("marks", isSavedIn({ comin: "10" }), "comin'")).toBe("comin");
    expect(keyToSave("marks", isSavedIn({ comin: "10", "comin'": "01" }), "comin'")).toBe("comin'");
    expect(keyToSave("ways", isSavedIn(undefined), "goin'")).toBe("goin'");
    expect(keyToSave("splits", isSavedIn(undefined), "goin'")).toBe("goin");
    expect(savedKey("marks", "goin'")).toBe("goin'");
    expect(savedKey("splits", "goin'")).toBe("goin");
  });

  it("answers a word's digits from the entry in force", () => {
    const answers = digitsAnswers("the list", "word lists", { comin: "10", sky: "x" }, ["comin'", "sky", "goin'"]);
    expect(answers).toEqual(new Map<string, StressAnswer>([["comin'", known("the list", ["primary", "unstressed"])], ["sky", UNKNOWN], ["goin'", UNKNOWN]]));
  });
});

describe("a mark at one place", () => {
  it("holds for the word sung there however its ends are clipped", () => {
    expect(placeMarkHolds("comin", "comin'")).toBe(true);
    expect(placeMarkHolds("comin'", "comin")).toBe(true);
    expect(placeMarkHolds("comin", "goin'")).toBe(false);
  });
});
