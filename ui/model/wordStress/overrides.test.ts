import { describe, expect, it } from "vitest";
import { markedKeyOf, overridesListed, overridesOf, YOUR_MARK } from "./overrides";
import { known, UNKNOWN, type StressAnswer } from "./port";

describe("the user's stress marks as a source", () => {
  const overrides = { en: { desert: "01", fire: "1" }, es: { vamo: "10" } };

  it("answers a marked word in its language with the marked stresses, and every other word unknown", async () => {
    const answers = await overridesOf(overrides).stressesOf(["desert", "fire", "vamo", "desert"], "en");

    expect(answers).toEqual(
      new Map<string, StressAnswer>([
        ["desert", known(YOUR_MARK, ["unstressed", "primary"])],
        ["fire", known(YOUR_MARK, ["primary"])],
        ["vamo", UNKNOWN],
      ]),
    );
  });

  it("finds a mark saved under the bare word for a word clipped with an apostrophe, a mark of the clipped word first", async () => {
    const marked = { en: { comin: "10", cause: "1", "'cause": "0" } };
    const answers = await overridesOf(marked).stressesOf(["comin'", "'cause", "goin'"], "en");
    expect(answers).toEqual(
      new Map<string, StressAnswer>([
        ["comin'", known(YOUR_MARK, ["primary", "unstressed"])],
        ["'cause", known(YOUR_MARK, ["unstressed"])],
        ["goin'", UNKNOWN],
      ]),
    );
  });

  it("clears the mark a word finds: its own, else the bare word's", () => {
    expect(markedKeyOf({ en: { comin: "10" } }, "en", "comin'")).toBe("comin");
    expect(markedKeyOf({ en: { comin: "10", "comin'": "01" } }, "en", "comin'")).toBe("comin'");
    expect(markedKeyOf({}, "en", "goin'")).toBe("goin'");
  });

  it("knows nothing in a language with no marks", async () => {
    expect(await overridesOf({}).stressesOf(["desert"], "es")).toEqual(new Map([["desert", UNKNOWN]]));
  });

  it("lists every mark by language, then word", () => {
    expect(overridesListed(overrides)).toEqual([
      { language: "en", word: "desert", stresses: ["unstressed", "primary"] },
      { language: "en", word: "fire", stresses: ["primary"] },
      { language: "es", word: "vamo", stresses: ["primary", "unstressed"] },
    ]);
  });

  it("leaves out of the list a mark that is not stress digits", () => {
    expect(overridesListed({ en: { desert: "x" } })).toEqual([]);
  });
});
