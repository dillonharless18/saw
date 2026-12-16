import { describe, expect, it } from "vitest";
import { chainOf, known, UNKNOWN, wordKey, type StressSource } from "./port";

const sourceKnowing = (name: string, words: Record<string, ReturnType<typeof known>["stresses"]>): StressSource => ({
  name,
  stressOf: async (word) => (words[word] ? known(name, words[word]) : UNKNOWN),
});

describe("the chain of word stress sources", () => {
  it("answers from the first source that knows the word", async () => {
    const chain = chainOf([sourceKnowing("overrides", { sing: ["unstressed"] }), sourceKnowing("dictionary", { sing: ["primary"], the: ["unstressed"] })]);
    expect(await chain.stressOf("sing", "en")).toEqual(known("overrides", ["unstressed"]));
    expect(await chain.stressOf("the", "en")).toEqual(known("dictionary", ["unstressed"]));
  });

  it("reports a word no source knows as unknown", async () => {
    expect(await chainOf([sourceKnowing("dictionary", {})]).stressOf("glorp", "en")).toBe(UNKNOWN);
    expect(await chainOf([]).stressOf("sing", "en")).toBe(UNKNOWN);
  });
});

describe("a word as the sources look it up", () => {
  it("is lower case, without punctuation around it, keeping apostrophes and accents", () => {
    expect(wordKey("“Don’t,")).toBe("don't");
    expect(wordKey("¡Canción!")).toBe("canción");
    expect(wordKey("'cause")).toBe("cause");
  });
});
