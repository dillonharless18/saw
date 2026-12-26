import { describe, expect, it } from "vitest";
import { CMUDICT, cmudictEntries, cmudictSource, cmudictWays } from "./cmudict";
import { bundledCmudict, bundledWays } from "./cmudictLoaded";
import { known, UNKNOWN } from "./port";

const FIXTURE = [
  "a AH0",
  "a(2) EY1",
  "of AH1 V",
  "singing S IH1 NG IH0 NG",
  "sing S IH1 NG",
  "understand AH2 N D ER0 S T AE1 N D",
  "aalborg AO1 L B AO0 R G # place, danish",
  "record R AH0 K AO1 R D",
  "record(2) R EH1 K ER0 D",
  "record(3) R IH0 K AO1 R D",
  "ear IY1 R",
  "ear(2) IH1 R",
].join("\n");

const fixtureEntries = async () => cmudictEntries(FIXTURE);
const fixtureSource = cmudictSource(fixtureEntries);
const fixtureWays = cmudictWays(fixtureEntries);

describe("CMUdict as a word stress source", () => {
  it("keeps every way a word is said, in the dictionary's order", () => {
    const entries = cmudictEntries(FIXTURE);
    expect(entries.get("record")).toEqual(["R AH0 K AO1 R D", "R EH1 K ER0 D", "R IH0 K AO1 R D"]);
    expect(entries.get("a")).toEqual(["AH0", "EY1"]);
    expect(entries.get("aalborg")).toEqual(["AO1 L B AO0 R G"]);
  });

  it("reads each vowel's stress digit, judging a word by its first way", async () => {
    expect(await fixtureSource.stressOf("singing", "en")).toEqual(known(CMUDICT, ["primary", "unstressed"]));
    expect(await fixtureSource.stressOf("understand", "en")).toEqual(known(CMUDICT, ["secondary", "unstressed", "primary"]));
    expect(await fixtureSource.stressOf("aalborg", "en")).toEqual(known(CMUDICT, ["primary", "unstressed"]));
  });

  it("answers a word said more than one way with its ways, the first judging it", async () => {
    const answer = await fixtureSource.stressOf("record", "en");
    expect(answer).toMatchObject(known(CMUDICT, ["unstressed", "primary"]));
    expect(answer !== UNKNOWN && answer.ways?.map((way) => way.spelled)).toEqual(["ruh-KORD", "REK-erd", "ri-KORD"]);
  });

  it("offers two ways spelled and stressed alike once, keeping the first", async () => {
    expect(await fixtureWays("ear", "en")).toEqual([{ sounds: "IY1 R", stresses: ["primary"], spelled: "EER" }]);
    expect(await fixtureSource.stressOf("ear", "en")).toEqual(known(CMUDICT, ["primary"]));
  });

  it("counts one-syllable function words as weak, whatever way and stress the dictionary gives them", async () => {
    expect(await fixtureSource.stressOf("of", "en")).toEqual(known(CMUDICT, ["unstressed"]));
    expect(await fixtureSource.stressOf("sing", "en")).toEqual(known(CMUDICT, ["primary"]));
    expect(await fixtureWays("a", "en")).toEqual([
      { sounds: "AH0", stresses: ["unstressed"], spelled: "uh" },
      { sounds: "EY1", stresses: ["unstressed"], spelled: "ay" },
    ]);
  });

  it("knows only English, and says unknown for a word it lacks", async () => {
    expect(await fixtureSource.stressOf("glimmerous", "en")).toBe(UNKNOWN);
    expect(await fixtureSource.stressOf("sing", "es")).toBe(UNKNOWN);
    expect(await fixtureWays("record", "es")).toEqual([]);
  });

  it("judges a word clipped with an apostrophe as the dictionary's own clipped word, not its bare look-alike", async () => {
    const stressesOf = async (word: string) => {
      const answer = await bundledCmudict.stressOf(word, "en");
      return answer === UNKNOWN ? UNKNOWN : answer.stresses;
    };
    expect(await stressesOf("comin'")).toEqual(["primary", "unstressed"]);
    expect(await stressesOf("goin'")).toEqual(["primary", "unstressed"]);
    expect(await stressesOf("bein'")).toEqual(["primary", "unstressed"]);
    expect(await stressesOf("'cause")).toEqual(["unstressed"]);
    expect(await stressesOf("'em")).toEqual(["unstressed"]);
    expect(await stressesOf("airlines'")).toEqual(["primary", "secondary"]);
    expect((await bundledWays("goin'", "en")).map((way) => way.sounds)).toEqual(["G OW1 AH0 N"]);
  });

  it("looks a clipped word up bare when the dictionary has only the bare word", async () => {
    expect(await fixtureSource.stressOf("singing'", "en")).toEqual(known(CMUDICT, ["primary", "unstressed"]));
    expect(await fixtureSource.stressOf("'sing'", "en")).toEqual(known(CMUDICT, ["primary"]));
  });

  it("is bundled with SAW, CMU's licence notice shipped in the same chunk", async () => {
    expect(await bundledCmudict.stressOf("the", "en")).toMatchObject(known(CMUDICT, ["unstressed"]));
    expect(await bundledCmudict.stressOf("singing", "en")).toEqual(known(CMUDICT, ["primary", "unstressed"]));
    expect((await bundledWays("either", "en")).map((way) => way.spelled)).toEqual(["EE-ther", "EYE-ther"]);
    const notice = await bundledCmudict.notice();
    expect(notice).toContain("Copyright (C) 1993-2015 Carnegie Mellon University");
    expect(notice).toContain("AS IS");
  });
});
