import { describe, expect, it } from "vitest";
import { known, UNKNOWN } from "./port";
import { SPANISH_RULES, spanishRules, spanishStresses } from "./spanish";

const P = "primary";
const U = "unstressed";

describe("Spanish spelling rules as a word stress source", () => {
  it("stress the accented syllable", async () => {
    expect(await spanishRules.stressOf("canción", "es")).toEqual(known(SPANISH_RULES, [U, P]));
    expect(spanishStresses("país")).toEqual([U, P]);
    expect(spanishStresses("música")).toEqual([P, U, U]);
  });

  it("judge a word clipped with an apostrophe by its letters", async () => {
    expect(await spanishRules.stressOf("pa'", "es")).toEqual(known(SPANISH_RULES, [P]));
    expect(await spanishRules.stressOf("'tamos", "es")).toEqual(known(SPANISH_RULES, [P, U]));
  });

  it("stress the second-to-last syllable of a word ending in a vowel, n or s, and otherwise the last", async () => {
    expect(await spanishRules.stressOf("casa", "es")).toEqual(known(SPANISH_RULES, [P, U]));
    expect(spanishStresses("cantan")).toEqual([P, U]);
    expect(spanishStresses("ciudad")).toEqual([U, P]);
    expect(spanishStresses("estoy")).toEqual([U, P]);
  });

  it("keep a diphthong as one syllable and part two open vowels", () => {
    expect(spanishStresses("tierra")).toEqual([P, U]);
    expect(spanishStresses("poeta")).toEqual([U, P, U]);
    expect(spanishStresses("quiero")).toEqual([P, U]);
  });

  it("count a one-syllable function word as weak, unless an accent marks it", () => {
    expect(spanishStresses("el")).toEqual([U]);
    expect(spanishStresses("él")).toEqual([P]);
    expect(spanishStresses("sol")).toEqual([P]);
  });

  it("know only Spanish words spelled in Spanish letters", async () => {
    expect(await spanishRules.stressOf("casa", "en")).toBe(UNKNOWN);
    expect(await spanishRules.stressOf("4ever", "es")).toBe(UNKNOWN);
    expect(await spanishRules.stressOf("brr", "es")).toBe(UNKNOWN);
  });
});
