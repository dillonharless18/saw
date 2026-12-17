import { describe, expect, it } from "vitest";

import { isChatToolName } from "../chat/toolActivity";
import { LENSES, NO_LENS, lensBlock, lensNamed, lensOf, lensTokens } from "./lenses";

const LIVING_PEOPLE_THE_FEATURE_DRAWS_ON = ["Pattison", "Katz", "Senior", "Gjerdingen"];
const IMITATION = /in the style of|sound(s)? like|imitat|copy the|à la/i;
const NUMERALS_AND_PLACES = /^(?:b?[IV]+(?:7|maj7)?|Nashville)$/;

const midSentenceCapitals = (text: string): string[] =>
  text
    .split(/(?<=[.:!?])\s+/)
    .flatMap((sentence) => sentence.split(/\s+/).slice(1))
    .map((word) => word.replace(/[^\p{L}\d#]/gu, ""))
    .filter((word) => /^\p{Lu}/u.test(word) && !NUMERALS_AND_PLACES.test(word));

describe("lenses", () => {
  it("are six genres, each a card of a few hundred tokens", () => {
    expect(LENSES.map((lens) => lens.id)).toEqual(["jazz", "classical", "pop", "rock", "country", "electronic"]);
    for (const lens of LENSES) {
      expect(lensTokens(lens), lens.id).toBeGreaterThan(150);
      expect(lensTokens(lens), lens.id).toBeLessThan(450);
    }
  });

  it("describe methods: no card names a person or asks Claude to imitate someone's style", () => {
    expect(midSentenceCapitals("Comp as Somebody Else would. Then rest on IV.")).toEqual(["Somebody", "Else"]);
    for (const lens of LENSES) {
      expect(midSentenceCapitals(lens.card), lens.id).toEqual([]);
      expect(lens.card, lens.id).not.toMatch(IMITATION);
      for (const name of LIVING_PEOPLE_THE_FEATURE_DRAWS_ON) expect(lens.card, lens.id).not.toContain(name);
    }
  });

  it("lean only on tools Claude has", () => {
    for (const lens of LENSES) {
      expect(lens.leansOn.length, lens.id).toBeGreaterThan(0);
      for (const tool of lens.leansOn) expect(isChatToolName(tool), `${lens.id}: ${tool}`).toBe(true);
    }
  });

  it("are found by id, and an id SAW doesn't know is no lens", () => {
    expect(lensOf("jazz")?.name).toBe("Jazz");
    expect(lensOf(null)).toBe(NO_LENS);
    expect(lensOf("polka")).toBe(NO_LENS);
    expect(lensNamed(null)).toBe("No lens");
    expect(lensNamed("rock")).toBe("Rock");
  });

  it("send their card in a block that names the lens and says what wins over it", () => {
    const jazz = lensOf("jazz")!;
    const block = lensBlock(jazz);

    expect(block.startsWith('<lens name="Jazz">\n')).toBe(true);
    expect(block.endsWith("\n</lens>")).toBe(true);
    expect(block).toContain(jazz.card);
    expect(block).toContain("What the user asks for wins over the lens");
    expect(block).toContain("voice_chords");
    expect(lensTokens(jazz)).toBe(Math.ceil(block.length / 4));
  });
});
