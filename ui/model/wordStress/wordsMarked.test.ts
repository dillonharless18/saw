import { describe, expect, it } from "vitest";
import { wordsMarked } from "./wordsMarked";

describe("the words the user has marked", () => {
  it("are every word with a stress mark or typed syllables, once each, in order", () => {
    const marked = wordsMarked({ en: { tomorrow: "010", the: "1" } }, { en: { tomorrow: "to-mor-row", every: "ev-ery" } });
    expect(marked).toEqual([
      { language: "en", word: "every", stresses: null, syllables: ["ev", "ery"] },
      { language: "en", word: "the", stresses: ["primary"], syllables: null },
      { language: "en", word: "tomorrow", stresses: ["unstressed", "primary", "unstressed"], syllables: ["to", "mor", "row"] },
    ]);
  });
});
