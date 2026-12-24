import { describe, expect, it } from "vitest";
import { markAsked, markDoneTold, marksTold } from "./stressMarkRun";
import { NO_WORD_MARKS } from "./wordStress/wordsMarked";

describe("what Claude asks of the user's stress marks", () => {
  it("takes a word as its key, and stresses as digits", () => {
    expect(markAsked({ action: "set", language: "en", word: "Desert,", stresses: "01" })).toEqual({ request: { action: "set", language: "en", word: "desert", stresses: "01" } });
    expect(markAsked({ action: "clear", language: "es", word: "vamo", stresses: "" })).toEqual({ request: { action: "clear", language: "es", word: "vamo", stresses: "" } });
    expect(markAsked({ action: "list", language: "en", word: "", stresses: "" })).toEqual({ request: { action: "list" } });
  });

  it("takes a word's typed syllables split by hyphens, or none to take them from the notes", () => {
    expect(markAsked({ action: "split", language: "en", word: "Tomorrow", stresses: "", syllables: "To-mor-row" })).toEqual({
      request: { action: "split", language: "en", word: "tomorrow", syllables: "to-mor-row" },
    });
    expect(markAsked({ action: "from_notes", language: "en", word: "tomorrow", stresses: "", syllables: "" })).toEqual({
      request: { action: "from_notes", language: "en", word: "tomorrow", syllables: "" },
    });
  });

  it.each([
    [{ action: "mark", language: "en", word: "desert", stresses: "01" }, "action"],
    [{ action: "set", language: "fr", word: "desert", stresses: "01" }, "language"],
    [{ action: "set", language: "en", word: "two words", stresses: "11" }, "word"],
    [{ action: "set", language: "en", word: "", stresses: "1" }, "word"],
    [{ action: "set", language: "en", word: "desert", stresses: "" }, "stresses"],
    [{ action: "set", language: "en", word: "desert", stresses: "/u" }, "stresses"],
    [{ action: "split", language: "en", word: "tomorrow", stresses: "", syllables: "to-mo-row" }, "syllables"],
    [{ action: "split", language: "en", word: "tomorrow", stresses: "", syllables: "" }, "syllables"],
    [null, "action"],
    [{ action: "set", language: "en", word: 7, stresses: "1" }, "word"],
    [{ action: "set", language: "en", word: " desert ", stresses: "" }, "stresses"],
    [{ action: "split", language: "fr", word: "two words", stresses: "", syllables: "" }, "language"],
    [{ action: "set", language: "en", word: "two words", stresses: "" }, "word"],
  ])("refuses %o, naming %s", (input, field) => {
    const checked = markAsked(input);
    expect("refusal" in checked && checked.refusal).toContain(`${field} must`);
  });

  it("tells the marks, or that there are none", () => {
    expect(marksTold(NO_WORD_MARKS)).toBe("The user has marked no word's stress in this project.\nEvery word's syllables come from the notes it is sung on.");
    expect(marksTold({ stressOverrides: { en: { desert: "01" } }, syllableSplits: { en: { tomorrow: "to-mor-row" } } })).toBe(
      'The user\'s stress marks in this project:\nen "desert": 01 (2 syllables, stressed on the 2nd)\n' +
        'Words whose syllables the user typed, used in place of the notes they are sung on:\nen "tomorrow": to-mor-row',
    );
  });

  it.each([
    [1, "1st"],
    [2, "2nd"],
    [3, "3rd"],
    [4, "4th"],
    [5, "5th"],
    [9, "9th"],
    [10, "10th"],
    [11, "11th"],
    [12, "12th"],
    [13, "13th"],
    [14, "14th"],
    [15, "15th"],
    [19, "19th"],
    [20, "20th"],
    [21, "21st"],
    [22, "22nd"],
    [23, "23rd"],
    [24, "24th"],
    [101, "101st"],
    [102, "102nd"],
    [103, "103rd"],
    [111, "111th"],
    [112, "112th"],
    [113, "113th"],
  ])("tells a mark stressed on syllable %i as the %s", (place, told) => {
    const stresses = `${"0".repeat(place - 1)}1`;
    expect(markDoneTold({ action: "set", language: "en", word: "long", stresses }, NO_WORD_MARKS)).toContain(`, stressed on the ${told}.`);
  });

  it("tells a mark with no syllable stressed as none stressed", () => {
    expect(markDoneTold({ action: "set", language: "en", word: "the", stresses: "0" }, NO_WORD_MARKS)).toContain("1 syllable, none stressed.");
  });
});
