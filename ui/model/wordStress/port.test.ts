import { describe, expect, it } from "vitest";
import { askedOneByOne, chainOf, keyFoundIn, keysTried, keyToClear, known, oneWordKey, thenAskingTheRest, UNKNOWN, wordKey, type StressBatch, type StressSource } from "./port";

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

const batchKnowing = (name: string, words: Record<string, ReturnType<typeof known>["stresses"]>) => {
  const asked: string[][] = [];
  const batch: StressBatch = {
    name,
    async stressesOf(wanted) {
      asked.push([...wanted]);
      return new Map(wanted.map((word) => [word, words[word] ? known(name, words[word]) : UNKNOWN]));
    },
  };
  return { asked, batch };
};

describe("asking the rest of the words of a later source", () => {
  it("asks the later source once, for only the words the first left unknown", async () => {
    const first = askedOneByOne(sourceKnowing("dictionary", { the: ["unstressed"], sky: ["primary"] }));
    const later = batchKnowing("Claude", { gonna: ["primary", "unstressed"] });

    const answers = await thenAskingTheRest(first, later.batch).stressesOf(["the", "gonna", "sky", "zzx", "gonna"], "en");

    expect(later.asked).toEqual([["gonna", "zzx"]]);
    expect(answers.get("the")).toEqual(known("dictionary", ["unstressed"]));
    expect(answers.get("gonna")).toEqual(known("Claude", ["primary", "unstressed"]));
    expect(answers.get("zzx")).toBe(UNKNOWN);
  });

  it("asks the later source nothing when the first knew every word", async () => {
    const later = batchKnowing("Claude", {});

    await thenAskingTheRest(askedOneByOne(sourceKnowing("dictionary", { the: ["unstressed"] })), later.batch).stressesOf(["the"], "en");

    expect(later.asked).toEqual([]);
  });

  it("is named for both, in order", () => {
    expect(thenAskingTheRest(batchKnowing("dictionary", {}).batch, batchKnowing("Claude", {}).batch).name).toBe("dictionary, then Claude");
  });
});

describe("a word as the sources look it up", () => {
  it("is lower case, without punctuation around it, keeping apostrophes and accents", () => {
    expect(wordKey("“Don’t,")).toBe("don't");
    expect(wordKey("¡Canción!")).toBe("canción");
  });

  it("keeps an apostrophe that clips the word, one at each end at most, as the dictionary spells it", () => {
    expect(wordKey("'cause")).toBe("'cause");
    expect(wordKey("Comin’")).toBe("comin'");
    expect(wordKey("’'em")).toBe("'em");
    expect(wordKey("'hello'")).toBe("hello");
    expect(wordKey("airlines',")).toBe("airlines'");
    expect(wordKey("'")).toBe("");
    expect(oneWordKey("goin'")).toBe("goin'");
  });

  it("is tried as it is, then without the apostrophes at its ends", () => {
    expect(keysTried("comin'")).toEqual(["comin'", "comin"]);
    expect(keysTried("'em")).toEqual(["'em", "em"]);
    expect(keysTried("sky")).toEqual(["sky"]);
    expect(keyFoundIn({ comin: "10" }, "comin'")).toBe("comin");
    expect(keyFoundIn({ comin: "10", "comin'": "01" }, "comin'")).toBe("comin'");
    expect(keyFoundIn({ comin: "10" }, "goin'")).toBeUndefined();
    expect(keyToClear({ comin: "10" }, "comin'")).toBe("comin");
    expect(keyToClear({ comin: "10", "comin'": "01" }, "comin'")).toBe("comin'");
    expect(keyToClear(undefined, "goin'")).toBe("goin'");
  });
});
