import { describe, expect, it } from "vitest";

import REFUSALS from "../../../crates/saw-core/tests/word_stress_refusals.json";
import { wordStressTyped } from "./typedByHand";

describe("what is typed by hand into the word stress list", () => {
  it("is one word, in lowercase, with a digit per syllable", () => {
    expect(wordStressTyped("  Glimmerous ", " 100 ")).toEqual({ word: "glimmerous", stresses: "100" });
    expect(wordStressTyped("rock’n’roll", "102")).toEqual({ word: "rock'n'roll", stresses: "102" });
  });

  it.each(REFUSALS)("refuses $word stressed $stresses with SAW's core's own words", ({ word, stresses, why }) => {
    expect(wordStressTyped(word, stresses)).toEqual({ refused: why });
  });
});
