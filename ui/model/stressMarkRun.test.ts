import { describe, expect, it } from "vitest";
import { onTheEntryInForce, markAsked, markDoneTold, marksTold, wayChosen, waysTold, type WayAsked } from "./stressMarkRun";
import { waysOf } from "./wordStress/cmudict";
import { NO_WORD_MARKS } from "./wordStress/wordsMarked";

describe("what Claude asks of the user's stress marks", () => {
  it("takes a word as its key, and stresses as digits", () => {
    expect(markAsked({ action: "set", language: "en", word: "Desert,", stresses: "01", place: "" })).toEqual({ request: { action: "set", language: "en", word: "desert", stresses: "01", place: "" } });
    expect(markAsked({ action: "clear", language: "es", word: "vamo", stresses: "", place: "" })).toEqual({ request: { action: "clear", language: "es", word: "vamo", stresses: "", place: "" } });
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

  it("takes a split beside an apostrophe inside the word, as the page does, and refuses a syllable with no letter", () => {
    expect(markAsked({ action: "split", language: "en", word: "O'clock", stresses: "", syllables: "o'-clock" })).toEqual({
      request: { action: "split", language: "en", word: "o'clock", syllables: "o'-clock" },
    });
    expect(markAsked({ action: "split", language: "en", word: "rock'n'roll", stresses: "", syllables: "rock-'n'-roll" })).toEqual({
      request: { action: "split", language: "en", word: "rock'n'roll", syllables: "rock-'n'-roll" },
    });
    expect(markAsked({ action: "split", language: "en", word: "rock'n'roll", stresses: "", syllables: "rock-'-n-'-roll" })).not.toHaveProperty("request");
  });

  it("keeps a word clipped with an apostrophe as its key, but splits it by its bare spelling, as the song checks it", () => {
    expect(markAsked({ action: "set", language: "en", word: "Comin'", stresses: "10", place: "" })).toEqual({ request: { action: "set", language: "en", word: "comin'", stresses: "10", place: "" } });
    expect(markAsked({ action: "split", language: "en", word: "comin'", stresses: "", syllables: "co-min'" })).toEqual({ request: { action: "split", language: "en", word: "comin", syllables: "co-min" } });
    expect(markAsked({ action: "from_notes", language: "en", word: "'cause", stresses: "", syllables: "" })).toEqual({ request: { action: "from_notes", language: "en", word: "cause", syllables: "" } });
  });

  it("sets or forgets the mark, or forgets the way, a clipped word finds: its own, else the bare word's", () => {
    const marks = { stressOverrides: { en: { comin: "10" } }, wordWays: { en: { "goin'": "G OW1 AH0 N", goin: "G OY1 N" } } };
    expect(onTheEntryInForce({ action: "clear", language: "en", word: "comin'", stresses: "", place: "" }, marks)).toMatchObject({ word: "comin" });
    expect(onTheEntryInForce({ action: "clear", language: "en", word: "comin'", stresses: "", place: "bar 1 beat 1 on Vocals" }, marks)).toMatchObject({ word: "comin'" });
    expect(onTheEntryInForce({ action: "way", language: "en", word: "goin'", way: 0 }, marks)).toMatchObject({ word: "goin'" });
    expect(onTheEntryInForce({ action: "way", language: "en", word: "bein'", way: 0 }, marks)).toMatchObject({ word: "bein'" });
    expect(onTheEntryInForce({ action: "set", language: "en", word: "comin'", stresses: "01", place: "" }, marks)).toMatchObject({ word: "comin" });
    expect(onTheEntryInForce({ action: "set", language: "en", word: "comin'", stresses: "01", place: "bar 1 beat 1 on Vocals" }, marks)).toMatchObject({ word: "comin'" });
    expect(onTheEntryInForce({ action: "set", language: "en", word: "goin'", stresses: "10", place: "" }, marks)).toMatchObject({ word: "goin'" });
  });

  it("takes a way to list a word's ways, a number to pick one, or 0 to forget the choice", () => {
    expect(markAsked({ action: "way", language: "en", word: "Record", stresses: "", syllables: "", way: "" })).toEqual({ request: { action: "way", language: "en", word: "record", way: null } });
    expect(markAsked({ action: "way", language: "en", word: "record", stresses: "", syllables: "", way: "2" })).toEqual({ request: { action: "way", language: "en", word: "record", way: 2 } });
    expect(markAsked({ action: "way", language: "en", word: "record", stresses: "", syllables: "", way: "0" })).toEqual({ request: { action: "way", language: "en", word: "record", way: 0 } });
  });

  it.each([
    [{ action: "way", language: "en", word: "record", stresses: "", syllables: "", way: "REK-erd" }, "way"],
    [{ action: "way", language: "en", word: "record", stresses: "", syllables: "", way: 2 }, "way"],
    [{ action: "way", language: "en", word: "record", stresses: "", syllables: "", way: "-1" }, "way"],
    [{ action: "mark", language: "en", word: "desert", stresses: "01" }, "action"],
    [{ action: "set", language: "fr", word: "desert", stresses: "01", place: "" }, "language"],
    [{ action: "set", language: "en", word: "two words", stresses: "11", place: "" }, "word"],
    [{ action: "set", language: "en", word: "", stresses: "1", place: "" }, "word"],
    [{ action: "set", language: "en", word: "desert", stresses: "", place: "" }, "stresses"],
    [{ action: "set", language: "en", word: "desert", stresses: "/u", place: "" }, "stresses"],
    [{ action: "split", language: "en", word: "tomorrow", stresses: "", syllables: "to-mo-row" }, "syllables"],
    [{ action: "split", language: "en", word: "tomorrow", stresses: "", syllables: "" }, "syllables"],
    [null, "action"],
    [{ action: "set", language: "en", word: "desert", stresses: "01" }, "place"],
    [{ action: "clear", language: "en", word: "desert", stresses: "" }, "place"],
    [{ action: "way", language: "en", word: "record", way: "2", place: "bar 1 beat 1 on Vocals" }, "place"],
    [{ action: "set", language: "en", word: 7, stresses: "1", place: "" }, "word"],
    [{ action: "set", language: "en", word: " desert ", stresses: "", place: "" }, "stresses"],
    [{ action: "split", language: "fr", word: "two words", stresses: "", syllables: "" }, "language"],
    [{ action: "set", language: "en", word: "two words", stresses: "", place: "" }, "word"],
  ])("refuses %o, naming %s", (input, field) => {
    const checked = markAsked(input);
    expect("refusal" in checked && checked.refusal).toContain(`${field} must`);
  });

  it("tells the marks, or that there are none", () => {
    expect(marksTold(NO_WORD_MARKS)).toBe("The user has marked no word's stress in this project.\nEvery word's syllables come from the notes it is sung on.");
    expect(marksTold({ stressOverrides: { en: { desert: "01" } }, syllableSplits: { en: { tomorrow: "to-mor-row" } }, wordWays: {}, placeStresses: [] })).toBe(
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
    expect(markDoneTold({ action: "set", language: "en", word: "long", stresses, place: "" }, NO_WORD_MARKS)).toContain(`, stressed on the ${told}.`);
  });

  it("tells a mark with no syllable stressed as none stressed", () => {
    expect(markDoneTold({ action: "set", language: "en", word: "the", stresses: "0", place: "" }, NO_WORD_MARKS)).toContain("1 syllable, none stressed.");
  });
});

describe("the ways a word is said, as Claude is told them", () => {
  const RECORD = waysOf("record", ["R AH0 K AO1 R D", "R EH1 K ER0 D", "R IH0 K AO1 R D"]);
  const asked = (way: number | null): WayAsked => ({ action: "way", language: "en", word: "record", way });

  it("are numbered, saying which the user chose, or that the check judges by the first", () => {
    expect(waysTold(asked(null), RECORD, null)).toBe('"record" (en) is said 1 ruh-KORD, 2 REK-erd, 3 ri-KORD; none chosen, so checks judge it by 1.');
    expect(waysTold(asked(null), RECORD, "R EH1 K ER0 D")).toBe('"record" (en) is said 1 ruh-KORD, 2 REK-erd, 3 ri-KORD; the user chose 2.');
    expect(waysTold(asked(null), waysOf("sky", ["S K AY1"]), null)).toBe('SAW knows one way to say "record" (en), so there is none to choose.');
  });

  it("give the sounds of the way picked by its number, or none to forget the choice", () => {
    expect(wayChosen(asked(2), RECORD)).toEqual({ request: "R EH1 K ER0 D" });
    expect(wayChosen(asked(0), RECORD)).toEqual({ request: "" });
    expect(wayChosen(asked(4), RECORD)).toEqual({ refusal: expect.stringContaining('way must be "0" to forget the choice, or 1 to 3') });
    expect(wayChosen(asked(1), waysOf("sky", ["S K AY1"]))).toEqual({ refusal: 'SAW knows one way to say "record", so there is none to choose.' });
  });

  it("tells a chosen way among the marks, and the way chosen or forgotten", () => {
    const marks = { ...NO_WORD_MARKS, wordWays: { en: { record: "R EH1 K ER0 D" } } };
    expect(marksTold(marks)).toContain('Ways the user chose a word is said, which checks judge it by:\nen "record": REK-erd');
    expect(markDoneTold(asked(2), marks)).toContain('"record" (en) is said REK-erd now, and checks judge it that way.');
    expect(markDoneTold(asked(0), NO_WORD_MARKS)).toContain(`"record" (en) has no way chosen now; checks judge it by the dictionary's first.`);
  });
});
