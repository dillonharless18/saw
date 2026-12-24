import { describe, expect, it } from "vitest";
import { languageOffered, wordsMarked } from "./wordsMarked";

describe("the words the user has marked", () => {
  it("are every word with a stress mark or typed syllables, once each, in order", () => {
    const marked = wordsMarked({ stressOverrides: { en: { tomorrow: "010", the: "1" } }, syllableSplits: { en: { tomorrow: "to-mor-row", every: "ev-ery" } } });
    expect(marked).toEqual([
      { language: "en", word: "every", stresses: null, syllables: ["ev", "ery"] },
      { language: "en", word: "the", stresses: ["primary"], syllables: null },
      { language: "en", word: "tomorrow", stresses: ["unstressed", "primary", "unstressed"], syllables: ["to", "mor", "row"] },
    ]);
  });
});

describe("the language offered for a word typed as its syllables", () => {
  it("is the one every listed word shares", () => {
    expect(languageOffered(wordsMarked({ stressOverrides: { es: { mañana: "010" } }, syllableSplits: { es: { canción: "can-ción" } } }))).toBe("es");
  });

  it("is English when nothing is listed, or the listed words are in more than one language", () => {
    expect(languageOffered([])).toBe("en");
    expect(languageOffered(wordsMarked({ stressOverrides: { es: { mañana: "010" } }, syllableSplits: { en: { tomorrow: "to-mor-row" } } }))).toBe("en");
  });

  it("is English when the one language is none SAW offers", () => {
    expect(languageOffered(wordsMarked({ stressOverrides: { fr: { demain: "01" } }, syllableSplits: {} }))).toBe("en");
  });
});
