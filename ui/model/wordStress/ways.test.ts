import { describe, expect, it } from "vitest";
import { waysOf } from "./cmudict";
import { known, UNKNOWN } from "./port";
import { CHOSEN_WAY, chosenWaysOf, wayKeyInForce, wayNamed, waysOffered } from "./ways";

describe("the ways the user chose", () => {
  it("answer a chosen word by its way's stresses, and every other word unknown", async () => {
    const answers = await chosenWaysOf({ en: { record: "R EH1 K ER0 D", the: "DH AH1" } }).stressesOf(["record", "the", "sky"], "en");
    expect(answers.get("record")).toMatchObject(known(CHOSEN_WAY, ["primary", "unstressed"]));
    expect(answers.get("the")).toMatchObject(known(CHOSEN_WAY, ["unstressed"]));
    expect(answers.get("sky")).toBe(UNKNOWN);
  });

  it("answer a word clipped with an apostrophe by the way chosen for it, else by the bare word's", async () => {
    const answers = await chosenWaysOf({ en: { goin: "G OY1 N", "bein'": "B IY1 IH0 N", bein: "B IY1 N" } }).stressesOf(["goin'", "bein'"], "en");
    expect(answers.get("goin'")).toMatchObject(known(CHOSEN_WAY, ["primary"]));
    expect(answers.get("bein'")).toMatchObject(known(CHOSEN_WAY, ["primary", "unstressed"]));
  });

  it("are chosen or forgotten for a clipped word under the way it is judged by: its own, else the bare word's", () => {
    const ways = { en: { goin: "G OY1 N", "bein'": "B IY1 IH0 N", bein: "B IY1 N" } };
    expect(wayKeyInForce(ways, "en", "goin'")).toBe("goin");
    expect(wayKeyInForce(ways, "en", "bein'")).toBe("bein'");
    expect(wayKeyInForce(ways, "en", "comin'")).toBe("comin'");
    expect(wayKeyInForce(ways, "es", "goin'")).toBe("goin'");
  });

  it("know nothing in another language, or of sounds that can't be read", async () => {
    expect((await chosenWaysOf({ en: { record: "R EH1 K ER0 D" } }).stressesOf(["record"], "es")).get("record")).toBe(UNKNOWN);
    expect((await chosenWaysOf({ en: { record: "REK-erd" } }).stressesOf(["record"], "en")).get("record")).toBe(UNKNOWN);
  });
});

describe("the ways offered for a word", () => {
  it("keep a chosen way the dictionary no longer lists, after its own", () => {
    const either = waysOf("either", ["IY1 DH ER0"]);
    expect(waysOffered("either", either, "AY1 DH ER0").map((way) => way.spelled)).toEqual(["EE-ther", "EYE-ther"]);
    expect(waysOffered("either", either, "IY1 DH ER0")).toEqual(either);
  });

  it("are named by their stresses too when two spell alike", () => {
    const peanut = waysOf("peanut", ["P IY1 N AH0 T", "P IY1 N AH2 T"]);
    expect(peanut.map((way) => wayNamed(way, peanut))).toEqual(["PEE-nuht (strong, weak)", "PEE-nuht (strong, a bit hard)"]);
  });
});
