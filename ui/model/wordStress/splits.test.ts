import { describe, expect, it } from "vitest";
import { MOST_TYPED_SYLLABLES, splitOf, splitsIn, splitsListed, splitTyped, wordSplitTyped } from "./splits";

describe("a word's typed syllables", () => {
  it("are the word split by hyphens, kept as its key's letters", () => {
    expect(splitTyped("tomorrow", " To-Mor-Row ")).toEqual({ syllables: "to-mor-row" });
    expect(splitTyped("tomorrow", "tomorrow")).toEqual({ syllables: "tomorrow" });
  });

  it("are split at an en or em dash too, as a keyboard may turn hyphens into them", () => {
    expect(splitTyped("tomorrow", "to–mor—row")).toEqual({ syllables: "to-mor-row" });
    expect(wordSplitTyped("to–mor—row")).toEqual({ word: "tomorrow", syllables: "to-mor-row" });
  });

  it("are refused when they don't spell the word, leave a syllable empty, or are more than sixteen", () => {
    expect(splitTyped("tomorrow", "to-mo-row")).toEqual({ refused: '"to-mo-row" is not "tomorrow" split by hyphens, such as "tomo-rrow", in up to 16 syllables.' });
    expect(splitTyped("tomorrow", "to--morrow")).toHaveProperty("refused");
    expect(splitTyped("a".repeat(17), Array(17).fill("a").join("-"))).toHaveProperty("refused");
  });

  it("may be split beside an apostrophe inside the word, and only its ends' apostrophes are dropped", () => {
    expect(splitTyped("o'clock", "o'-clock")).toEqual({ syllables: "o'-clock" });
    expect(splitTyped("o'clock", "O’-clock")).toEqual({ syllables: "o'-clock" });
    expect(splitTyped("rock'n'roll", "rock-'n'-roll")).toEqual({ syllables: "rock-'n'-roll" });
    expect(splitTyped("rock'n'roll", "rock'n-'roll")).toEqual({ syllables: "rock'n-'roll" });
    expect(splitTyped("tis", "'tis")).toEqual({ syllables: "tis" });
    expect(splitTyped("goin", "go-in'")).toEqual({ syllables: "go-in" });
    expect(wordSplitTyped("o'-clock")).toEqual({ word: "o'clock", syllables: "o'-clock" });
  });

  it("are refused when a syllable has no letter or number in it", () => {
    expect(splitTyped("rock'n'roll", "rock-'-n-'-roll")).toHaveProperty("refused");
    expect(wordSplitTyped("rock-'-n-'-roll")).toHaveProperty("refused");
  });

  it("are refused with an example that would itself be kept", () => {
    for (const word of ["tomorrow", "o'clock", "rock'n'roll", "a'b", "y'all", "sky", "a", "𝒜𝒷𝒸", "ma'am", "o''''k"]) {
      const refused = splitTyped(word, "!");
      const example = "refused" in refused ? (/such as "([^"]*)"/.exec(refused.refused)?.[1] ?? "") : "";
      expect(splitTyped(word, example), `${word}: ${example}`).toEqual({ syllables: example });
    }
  });

  it("are read per language, and listed in order", () => {
    const splits = { es: { mañana: "ma-ña-na" }, en: { tomorrow: "to-mor-row", every: "ev-ery" } };
    expect(splitsIn(splits, "en")).toEqual(new Map([["tomorrow", ["to", "mor", "row"]], ["every", ["ev", "ery"]]]));
    expect(splitsIn(splits, "fr")).toEqual(new Map());
    expect(splitOf(splitsIn({ en: { comin: "co-min" } }, "en"), "comin'")).toEqual(["co", "min"]);
    expect(splitOf(splitsIn({ en: { comin: "co-min", "comin'": "com-in" } }, "en"), "comin'")).toEqual(["com", "in"]);
    expect(splitOf(splitsIn(splits, "en"), "goin'")).toBeUndefined();
    expect(splitsListed(splits).map(({ language, word }) => `${language} ${word}`)).toEqual(["en every", "en tomorrow", "es mañana"]);
  });
});

describe("a word typed as its syllables, with no word named first", () => {
  it("is the word its syllables spell", () => {
    expect(wordSplitTyped(" To-Mor-Row ")).toEqual({ word: "tomorrow", syllables: "to-mor-row" });
    expect(wordSplitTyped("sky")).toEqual({ word: "sky", syllables: "sky" });
    expect(wordSplitTyped("ma-ña-na")).toEqual({ word: "mañana", syllables: "ma-ña-na" });
  });

  it("is refused when nothing is typed or it is more than one word", () => {
    const oneWord = { refused: 'Type one word split by hyphens, such as "to-mor-row".' };
    expect(wordSplitTyped("")).toEqual(oneWord);
    expect(wordSplitTyped(" - ")).toEqual(oneWord);
    expect(wordSplitTyped("to mor row")).toEqual(oneWord);
  });

  it("is refused when a syllable is empty or there are more than sixteen", () => {
    expect(wordSplitTyped("to--morrow")).toEqual({ refused: '"to--morrow" is not "tomorrow" split by hyphens, such as "tomo-rrow", in up to 16 syllables.' });
    expect(wordSplitTyped(Array(MOST_TYPED_SYLLABLES).fill("a").join("-"))).toHaveProperty("syllables");
    expect(wordSplitTyped(Array(MOST_TYPED_SYLLABLES + 1).fill("a").join("-"))).toHaveProperty("refused");
  });
});
