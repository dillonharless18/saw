import { describe, expect, it } from "vitest";
import { languageOffered, wordsMarked } from "./wordsMarked";

describe("the words the user has marked", () => {
  it("are every word with a stress mark or typed syllables, once each, in order", () => {
    const marked = wordsMarked({ stressOverrides: { en: { tomorrow: "010", the: "1" } }, syllableSplits: { en: { tomorrow: "to-mor-row", every: "ev-ery" } }, wordWays: {} });
    expect(marked).toEqual([
      { language: "en", word: "every", stresses: null, syllables: ["ev", "ery"], way: null },
      { language: "en", word: "the", stresses: ["primary"], syllables: null, way: null },
      { language: "en", word: "tomorrow", stresses: ["unstressed", "primary", "unstressed"], syllables: ["to", "mor", "row"], way: null },
    ]);
  });

  it("include every word with a way chosen, and every word a check found a choice of ways for, once each", () => {
    const marked = wordsMarked({ stressOverrides: { en: { record: "10" } }, syllableSplits: {}, wordWays: { en: { either: "AY1 DH ER0", record: "R EH1 K ER0 D" } } }, [
      { language: "en", word: "present" },
      { language: "en", word: "record" },
    ]);
    expect(marked).toEqual([
      { language: "en", word: "either", stresses: null, syllables: null, way: "AY1 DH ER0" },
      { language: "en", word: "present", stresses: null, syllables: null, way: null },
      { language: "en", word: "record", stresses: ["primary", "unstressed"], syllables: null, way: "R EH1 K ER0 D" },
    ]);
  });
});

describe("the language offered for a word typed as its syllables", () => {
  it("is the one every listed word shares", () => {
    expect(languageOffered(wordsMarked({ stressOverrides: { es: { mañana: "010" } }, syllableSplits: { es: { canción: "can-ción" } }, wordWays: {} }))).toBe("es");
  });

  it("is English when nothing is listed, or the listed words are in more than one language", () => {
    expect(languageOffered([])).toBe("en");
    expect(languageOffered(wordsMarked({ stressOverrides: { es: { mañana: "010" } }, syllableSplits: { en: { tomorrow: "to-mor-row" } }, wordWays: {} }))).toBe("en");
  });

  it("is English when the one language is none SAW offers", () => {
    expect(languageOffered(wordsMarked({ stressOverrides: { fr: { demain: "01" } }, syllableSplits: {}, wordWays: {} }))).toBe("en");
  });
});
