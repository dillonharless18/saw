import { describe, expect, it } from "vitest";
import { splitsIn, splitsListed, splitTyped } from "./splits";

describe("a word's typed syllables", () => {
  it("are the word split by hyphens, kept as its key's letters", () => {
    expect(splitTyped("tomorrow", " To-Mor-Row ")).toEqual({ syllables: "to-mor-row" });
    expect(splitTyped("tomorrow", "tomorrow")).toEqual({ syllables: "tomorrow" });
  });

  it("are refused when they don't spell the word, leave a syllable empty, or are more than sixteen", () => {
    expect(splitTyped("tomorrow", "to-mo-row")).toEqual({ refused: '"to-mo-row" is not "tomorrow" split by hyphens, such as "tomo-rrow", in up to 16 syllables.' });
    expect(splitTyped("tomorrow", "to--morrow")).toHaveProperty("refused");
    expect(splitTyped("a".repeat(17), Array(17).fill("a").join("-"))).toHaveProperty("refused");
  });

  it("are read per language, and listed in order", () => {
    const splits = { es: { mañana: "ma-ña-na" }, en: { tomorrow: "to-mor-row", every: "ev-ery" } };
    expect(splitsIn(splits, "en")).toEqual(new Map([["tomorrow", ["to", "mor", "row"]], ["every", ["ev", "ery"]]]));
    expect(splitsIn(splits, "fr")).toEqual(new Map());
    expect(splitsListed(splits).map(({ language, word }) => `${language} ${word}`)).toEqual(["en every", "en tomorrow", "es mañana"]);
  });
});
