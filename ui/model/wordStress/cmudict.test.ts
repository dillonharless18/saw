import { describe, expect, it } from "vitest";
import { CMUDICT, cmudictEntries, cmudictSource } from "./cmudict";
import { bundledCmudict } from "./cmudictLoaded";
import { known, UNKNOWN } from "./port";

const FIXTURE = [
  "a AH0",
  "a(2) EY1",
  "of AH1 V",
  "singing S IH1 NG IH0 NG",
  "sing S IH1 NG",
  "understand AH2 N D ER0 S T AE1 N D",
  "aalborg AO1 L B AO0 R G # place, danish",
].join("\n");

const fixtureSource = cmudictSource(async () => cmudictEntries(FIXTURE));

describe("CMUdict as a word stress source", () => {
  it("reads each vowel's stress digit, taking a word's first pronunciation", async () => {
    expect(await fixtureSource.stressOf("singing", "en")).toEqual(known(CMUDICT, ["primary", "unstressed"]));
    expect(await fixtureSource.stressOf("understand", "en")).toEqual(known(CMUDICT, ["secondary", "unstressed", "primary"]));
    expect(await fixtureSource.stressOf("aalborg", "en")).toEqual(known(CMUDICT, ["primary", "unstressed"]));
  });

  it("counts one-syllable function words as weak, whatever stress the dictionary gives them", async () => {
    expect(await fixtureSource.stressOf("of", "en")).toEqual(known(CMUDICT, ["unstressed"]));
    expect(await fixtureSource.stressOf("sing", "en")).toEqual(known(CMUDICT, ["primary"]));
  });

  it("knows only English, and says unknown for a word it lacks", async () => {
    expect(await fixtureSource.stressOf("glimmerous", "en")).toBe(UNKNOWN);
    expect(await fixtureSource.stressOf("sing", "es")).toBe(UNKNOWN);
  });

  it("is bundled with SAW, CMU's licence notice shipped in the same chunk", async () => {
    expect(await bundledCmudict.stressOf("the", "en")).toEqual(known(CMUDICT, ["unstressed"]));
    expect(await bundledCmudict.stressOf("singing", "en")).toEqual(known(CMUDICT, ["primary", "unstressed"]));
    const notice = await bundledCmudict.notice();
    expect(notice).toContain("Copyright (C) 1993-2015 Carnegie Mellon University");
    expect(notice).toContain("AS IS");
  });
});
