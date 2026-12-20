import { describe, expect, it } from "vitest";

import { isChatToolName } from "../chat/toolActivity";
import { LENS_SET_ASIDE, LENSES, NO_LENS, lensBlock, lensNamed, lensOf, lensToSend, lensTokens } from "./lenses";
import type { ModelMessage } from "./provider";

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
  it("are genres, each a card of a few hundred tokens", () => {
    expect(LENSES.map((lens) => lens.id)).toEqual(["jazz", "classical", "pop", "rock", "country", "electronic", "hip-hop", "rnb-gospel", "latin", "metal"]);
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

  it.each([
    { id: "hip-hop", asks: "the drum patterns, swing and glide", leansOn: ["write_pattern", "transform_notes", "change_track"] },
    { id: "rnb-gospel", asks: "the voicings, the gospel chord moves and swing", leansOn: ["voice_chords", "rewrite_chords", "transform_notes"] },
    { id: "latin", asks: "the dembow pattern and the sounds it names", leansOn: ["write_pattern", "change_track"] },
    { id: "metal", asks: "riffs and drums written as notes, a riff moved lower or tightened, the sounds it names and the mix", leansOn: ["write_notes", "transform_notes", "change_track", "check_mix"] },
  ])("$id leans on what its card asks for: $asks", ({ id, leansOn }) => {
    expect(lensOf(id)?.leansOn).toEqual(leansOn);
  });

  it("latin calls clave direction a guide, not a rule, as its sources disagree", () => {
    expect(lensOf("latin")?.card).toContain("clave direction is a guide, not a rule");
  });

  it("metal calls even or varied double-kick hits a choice, as its sources disagree", () => {
    expect(lensOf("metal")?.card).toContain("even or varied hits are a choice");
  });

  it("are found by id, and an id SAW doesn't know is no lens", () => {
    expect(lensOf("jazz")?.name).toBe("Jazz");
    expect(lensOf(null)).toBe(NO_LENS);
    expect(lensOf("polka")).toBe(NO_LENS);
    expect(lensNamed(null)).toBe("No lens");
    expect(lensNamed("rock")).toBe("Rock");
    expect(lensNamed("hip-hop")).toBe("Hip-hop");
    expect(lensNamed("rnb-gospel")).toBe("R&B & Gospel");
    expect(lensNamed("latin")).toBe("Latin");
    expect(lensNamed("metal")).toBe("Metal");
  });

  it("send their card in a block that names the lens and says what wins over it", () => {
    const jazz = lensOf("jazz")!;
    const block = lensBlock(jazz);

    expect(block.startsWith('<lens name="Jazz">\n')).toBe(true);
    expect(block.endsWith("\n</lens>")).toBe(true);
    expect(block).toContain(jazz.card);
    expect(block).toContain("This project's lens is Jazz, replacing any lens in earlier messages");
    expect(block).toContain("What the user asks for wins over the lens");
    expect(block).toContain("voice_chords");
    expect(lensTokens(jazz)).toBe(Math.ceil(block.length / 4));
  });

  describe("are sent once, when the conversation has not yet been told", () => {
    const jazz = lensOf("jazz")!;
    const rock = lensOf("rock")!;
    const asked = (text: string): ModelMessage => ({ role: "user", text });
    const told = (content: string): ModelMessage => ({ role: "toolResults", results: [{ callId: "1", content, isError: false }] });

    it("send nothing when no lens was ever picked", () => {
      expect(lensToSend([], NO_LENS)).toBe("");
      expect(lensToSend([asked("hello")], NO_LENS)).toBe("");
    });

    it("send the card when the lens is new to the conversation, and not again", () => {
      expect(lensToSend([asked("hello")], jazz)).toBe(lensBlock(jazz));
      expect(lensToSend([asked(lensBlock(jazz)), asked("more")], jazz)).toBe("");
      expect(lensToSend([told(lensBlock(jazz))], jazz)).toBe("");
    });

    it("send the new card when the lens changes, as the latest block wins", () => {
      expect(lensToSend([asked(lensBlock(jazz))], rock)).toBe(lensBlock(rock));
      expect(lensToSend([asked(lensBlock(rock)), asked(lensBlock(jazz))], rock)).toBe(lensBlock(rock));
    });

    it("say once that there is no lens now, when one was taken away", () => {
      expect(lensToSend([asked(lensBlock(jazz))], NO_LENS)).toBe(LENS_SET_ASIDE);
      expect(lensToSend([asked(lensBlock(jazz)), told(LENS_SET_ASIDE)], NO_LENS)).toBe("");
    });
  });
});
