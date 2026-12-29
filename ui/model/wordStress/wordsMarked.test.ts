import { describe, expect, it } from "vitest";
import { languageOffered, wordsMarked } from "./wordsMarked";

describe("the words the user has marked", () => {
  it("are every word with a stress mark or typed syllables, once each, in order", () => {
    const marked = wordsMarked({ stressOverrides: { en: { tomorrow: "010", the: "1" } }, syllableSplits: { en: { tomorrow: "to-mor-row", every: "ev-ery" } }, wordWays: {}, placeStresses: [] });
    expect(marked).toEqual([
      { language: "en", word: "every", stresses: null, syllables: ["ev", "ery"], way: null, places: [] },
      { language: "en", word: "the", stresses: ["primary"], syllables: null, way: null, places: [] },
      { language: "en", word: "tomorrow", stresses: ["unstressed", "primary", "unstressed"], syllables: ["to", "mor", "row"], way: null, places: [] },
    ]);
  });

  it("include every word with a way chosen, and every word a check found a choice of ways for, once each", () => {
    const marked = wordsMarked({ stressOverrides: { en: { record: "10" } }, syllableSplits: {}, wordWays: { en: { either: "AY1 DH ER0", record: "R EH1 K ER0 D" } }, placeStresses: [] }, [
      { language: "en", word: "present" },
      { language: "en", word: "record" },
    ]);
    expect(marked).toEqual([
      { language: "en", word: "either", stresses: null, syllables: null, way: "AY1 DH ER0", places: [] },
      { language: "en", word: "present", stresses: null, syllables: null, way: null, places: [] },
      { language: "en", word: "record", stresses: ["primary", "unstressed"], syllables: null, way: "R EH1 K ER0 D", places: [] },
    ]);
  });

  it("show a word clipped with an apostrophe with the way it is judged by: its own, else the bare word's", () => {
    const marked = wordsMarked({ stressOverrides: { en: { "bein'": "1" } }, syllableSplits: {}, wordWays: { en: { goin: "G OY1 N", bein: "B IY1 N" } }, placeStresses: [] }, [{ language: "en", word: "goin'" }]);
    expect(marked.map(({ word, way }) => [word, way])).toEqual([
      ["bein", "B IY1 N"],
      ["bein'", "B IY1 N"],
      ["goin", "G OY1 N"],
      ["goin'", "G OY1 N"],
    ]);
  });

  it("show a word clipped with an apostrophe with the mark and the syllables it is judged by: its own mark, else the bare word's, and the bare word's syllables", () => {
    const marked = wordsMarked({ stressOverrides: { en: { goin: "10", "bein'": "1", bein: "10" } }, syllableSplits: { en: { goin: "go-in", bein: "be-in" } }, wordWays: {}, placeStresses: [] }, [
      { language: "en", word: "goin'" },
    ]);
    expect(marked.map(({ word, stresses, syllables }) => [word, stresses, syllables])).toEqual([
      ["bein", ["primary", "unstressed"], ["be", "in"]],
      ["bein'", ["primary"], ["be", "in"]],
      ["goin", ["primary", "unstressed"], ["go", "in"]],
      ["goin'", ["primary", "unstressed"], ["go", "in"]],
    ]);
  });

  it("show no way for a word whose saved way can't be read", () => {
    const marked = wordsMarked({ stressOverrides: { en: { "goin'": "1" } }, syllableSplits: {}, wordWays: { en: { goin: "GOY-n" } }, placeStresses: [] });
    expect(marked.map(({ word, way }) => [word, way])).toEqual([["goin'", null]]);
  });
});

describe("the words marked at one place", () => {
  it("each get an entry listing their places, beside the word's own marks", () => {
    const at = (noteId: number, word: string) => ({
      mark: { trackId: 1, clipId: 1, noteId, language: "en", word, stresses: "1" },
      stresses: ["primary" as const],
      where: `bar ${noteId} beat 1 on Vocals`,
      sungNow: null,
    });

    const marked = wordsMarked({ stressOverrides: { en: { the: "0" } }, syllableSplits: {}, wordWays: {}, placeStresses: [] }, [], [at(2, "the"), at(3, "for"), at(4, "the")]);

    expect(marked.map(({ word, stresses, places }) => [word, stresses, places.map(({ where }) => where)])).toEqual([
      ["for", null, ["bar 3 beat 1 on Vocals"]],
      ["the", ["unstressed"], ["bar 2 beat 1 on Vocals", "bar 4 beat 1 on Vocals"]],
    ]);
  });
});

describe("the language offered for a word typed as its syllables", () => {
  it("is the one every listed word shares", () => {
    expect(languageOffered(wordsMarked({ stressOverrides: { es: { mañana: "010" } }, syllableSplits: { es: { canción: "can-ción" } }, wordWays: {}, placeStresses: [] }))).toBe("es");
  });

  it("is English when nothing is listed, or the listed words are in more than one language", () => {
    expect(languageOffered([])).toBe("en");
    expect(languageOffered(wordsMarked({ stressOverrides: { es: { mañana: "010" } }, syllableSplits: { en: { tomorrow: "to-mor-row" } }, wordWays: {}, placeStresses: [] }))).toBe("en");
  });

  it("is English when the one language is none SAW offers", () => {
    expect(languageOffered(wordsMarked({ stressOverrides: { fr: { demain: "01" } }, syllableSplits: {}, wordWays: {}, placeStresses: [] }))).toBe("en");
  });
});
