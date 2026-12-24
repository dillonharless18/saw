import { describe, expect, it } from "vitest";
import { soundsSpelled, stressesOfSounds } from "./arpabet";
import type { Stress } from "./port";

const spelled = (sounds: string) => soundsSpelled(sounds, stressesOfSounds(sounds) ?? []);

describe("a word's sounds, as CMUdict writes them", () => {
  it("give one stress per vowel, from its digit", () => {
    expect(stressesOfSounds("AH2 N D ER0 S T AE1 N D")).toEqual<Stress[]>(["secondary", "unstressed", "primary"]);
    expect(stressesOfSounds("S IH1 NG")).toEqual<Stress[]>(["primary"]);
  });

  it.each([
    ["no sounds", ""],
    ["a vowel with no stress digit", "R EH K"],
    ["a consonant with a stress digit", "R1 EH1 K"],
    ["a symbol Arpabet lacks", "R EH1 X"],
    ["a digit past 2", "R EH3 K"],
    ["no vowel", "K T"],
    ["two spaces between sounds", "R  EH1 K"],
  ])("are not read when they have %s", (_why, sounds) => {
    expect(stressesOfSounds(sounds)).toBeNull();
  });
});

describe("a way's readable spelling", () => {
  it.each([
    ["IY1 DH ER0", "EE-ther"],
    ["AY1 DH ER0", "EYE-ther"],
    ["R AH0 K AO1 R D", "ruh-KORD"],
    ["R EH1 K ER0 D", "REK-erd"],
    ["R IH0 K AO1 R D", "ri-KORD"],
    ["T AH0 M EY1 T OW2", "tuh-MAY-toh"],
    ["T AH0 M AA1 T OW2", "tuh-MAH-toh"],
    ["P R EH1 Z AH0 N T", "PREZ-uhnt"],
    ["P R IY0 Z EH1 N T", "pree-ZENT"],
  ])("writes %s as %s: a syllable per vowel, the strong one in capitals", (sounds, readable) => {
    expect(spelled(sounds)).toBe(readable);
  });

  it("starts a syllable with the longest run of consonants that can start an English one", () => {
    expect(spelled("K AA1 N T R AE2 K T")).toBe("KAHN-trakt");
    expect(spelled("AH0 D R EH1 S")).toBe("uh-DRES");
    expect(spelled("AA1 B JH EH0 K T")).toBe("AHB-jekt");
  });

  it("keeps one consonant with a stressed short vowel", () => {
    expect(spelled("AE1 D R EH2 S")).toBe("AD-res");
    expect(spelled("D EH1 Z ER0 T")).toBe("DEZ-ert");
    expect(spelled("M EH1 R IY0")).toBe("MAIR-ee");
  });

  it("writes the long i as eye when it starts a syllable, and as y after a consonant", () => {
    expect(spelled("AY0 D IY1 AH0")).toBe("eye-DEE-uh");
    expect(spelled("L AY1 V")).toBe("LYV");
    expect(spelled("L IH1 V")).toBe("LIV");
  });

  it("writes a vowel before an r in its syllable as it sounds there", () => {
    expect(spelled("T EH1 R")).toBe("TAIR");
    expect(spelled("T IH1 R")).toBe("TEER");
    expect(spelled("K AA1 R")).toBe("KAR");
    expect(spelled("P UH1 R")).toBe("POOR");
    expect(spelled("W ER1 L D")).toBe("WURLD");
  });

  it("tells the short oo of good from the long oo of use", () => {
    expect(spelled("G UH1 D")).toBe("GUUD");
    expect(spelled("Y UW1 Z")).toBe("YOOZ");
    expect(spelled("Y UW1 S")).toBe("YOOS");
  });

  it("puts capitals where the stresses it is given are strong, not where the digits are", () => {
    expect(soundsSpelled("DH AH1", ["unstressed"])).toBe("thuh");
    expect(soundsSpelled("R EH1 K ER0 D", ["unstressed", "primary"])).toBe("rek-ERD");
  });
});
