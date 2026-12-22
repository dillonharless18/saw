import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { isChatToolName } from "../chat/toolActivity";
import earlierCards from "./fixtures/lensCardsBefore47.json";
import { LENS_SET_ASIDE, LENSES, NO_LENS, PART_KINDS, harmonyOf, lensBlock, lensNamed, lensOf, lensToSend, lensTokens, partTokens, sourcesHeading } from "./lenses";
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

  describe("are made of parts", () => {
    const sentencesOf = (text: string): string[] => text.split(/(?<=[.!?])\s+/);
    const kindOrder = (kind: string) => PART_KINDS.findIndex((each) => each.id === kind);
    const CARD_LIMIT = 450;
    const SOURCES_FILES = ["hip-hop", "rnb-gospel", "latin", "metal"];
    const sourcesFile = (id: string) => readFileSync(join(__dirname, "../../docs/lenses", `${id}.md`), "utf8");

    it("of seven kinds, in the order a card reads", () => {
      expect(PART_KINDS.map((kind) => kind.name)).toEqual(["Harmony", "Melody", "Groove & drums", "Bass", "Form & arrangement", "Sound & mix", "Words"]);
    });

    it.each(LENSES.map((lens) => ({ id: lens.id, lens })))("$id has at most one part of each kind, each with text, a sources heading and its tools", ({ lens }) => {
      const kinds = lens.parts.map((part) => part.kind);
      expect(new Set(kinds).size).toBe(kinds.length);
      expect(kinds.map(kindOrder)).toEqual([...kinds.map(kindOrder)].sort((a, b) => a - b));
      for (const part of lens.parts) {
        expect(part.text.trim(), `${lens.id} ${part.kind}`).not.toBe("");
        expect(sourcesHeading(part)).toMatch(/^### \S/);
        for (const tool of part.leansOn) expect(isChatToolName(tool), `${lens.id} ${part.kind}: ${tool}`).toBe(true);
      }
    });

    it("head a part's sources with its kind's name", () => {
      const metal = lensOf("metal")!;
      expect(metal.parts.map(sourcesHeading)).toEqual(["### Harmony", "### Groove & drums", "### Sound & mix"]);
    });

    it.each(LENSES.map((lens) => ({ id: lens.id, lens })))("$id's card is its parts joined in kind order, and its tools are theirs", ({ lens }) => {
      expect(lens.card).toBe(lens.parts.map((part) => part.text).join(" "));
      expect(lens.leansOn).toEqual([...new Set(lens.parts.flatMap((part) => part.leansOn))]);
    });

    const NAMED_THEIR_STYLE: Readonly<Record<string, readonly (readonly [string, string])[]>> = {
      "hip-hop": [
        ["Its records loop a sample", "Boom bap records loop a sample"],
        ["The 808 is kick and bass", "In trap, the 808 is kick and bass"],
        ["Dropping the drums at a section's start", "In trap, dropping the drums at a section's start"],
        ["The genre is sparse:", "Trap is sparse:"],
      ],
      latin: [
        ["The piano repeats a syncopated montuno", "In salsa, the piano repeats a syncopated montuno"],
        ["The bass anticipates:", "In salsa, the bass anticipates:"],
        ["Brass and saxes fill out the band.", "In salsa, brass and saxes fill out the band."],
        ["The clave is often only implied", "In salsa, the clave is often only implied"],
      ],
    };

    const namingTheirStyle = (id: string, sentence: string): string =>
      (NAMED_THEIR_STYLE[id] ?? []).reduce((named, [was, now]) => (named.startsWith(was) ? now + named.slice(was.length) : named), sentence);

    it.each(Object.entries(earlierCards).map(([id, card]) => ({ id, card })))("$id keeps every sentence of its earlier single card in exactly one part, naming its style where part order lost it, and adds none", ({ id, card }) => {
      const lens = lensOf(id)!;
      const kept = sentencesOf(card).map((sentence) => namingTheirStyle(id, sentence));
      const homes = (sentence: string) => lens.parts.filter((part) => sentencesOf(part.text).includes(sentence)).length;
      for (const sentence of kept) expect(homes(sentence), sentence).toBe(1);
      expect(sentencesOf(lens.card).sort()).toEqual([...kept].sort());
    });

    it("each named change starts exactly one sentence of the earlier card", () => {
      for (const [id, changes] of Object.entries(NAMED_THEIR_STYLE)) {
        const earlier = sentencesOf(earlierCards[id as keyof typeof earlierCards]);
        for (const [was] of changes) expect(earlier.filter((sentence) => sentence.startsWith(was)), `${id}: ${was}`).toHaveLength(1);
      }
    });

    it("every built-in lens has a Harmony part, which carries its voice-leading rules and whether it offers schemata", () => {
      for (const lens of LENSES) expect(harmonyOf(lens), lens.id).toMatchObject({ kind: "harmony", voiceLeading: { ruleSet: expect.any(String) }, offersSchemata: expect.any(Boolean) });
    });

    it.each(LENSES.map((lens) => ({ id: lens.id, lens })))("$id's parts each fit in a card, and together make its cost", ({ lens }) => {
      const wrapper = lensTokens({ ...lens, card: "" });
      const roundingUpEachPart = lens.parts.length;
      const parts = lens.parts.map(partTokens);
      for (const [index, tokens] of parts.entries()) {
        expect(tokens, lens.parts[index].kind).toBeGreaterThan(0);
        expect(tokens, lens.parts[index].kind).toBeLessThan(CARD_LIMIT - wrapper);
      }
      expect(Math.abs(wrapper + parts.reduce((sum, tokens) => sum + tokens, 0) - lensTokens(lens))).toBeLessThanOrEqual(roundingUpEachPart);
    });

    it.each(SOURCES_FILES)("%s's sources file is headed by its parts, in card order", (id) => {
      const headings = sourcesFile(id).split("\n").filter((line) => line.startsWith("### "));
      expect(headings).toEqual(lensOf(id)!.parts.map(sourcesHeading));
    });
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
    { id: "metal", asks: "riffs and drums as notes, sounds and the mix", leansOn: ["write_notes", "transform_notes", "change_track", "check_mix"] },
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
