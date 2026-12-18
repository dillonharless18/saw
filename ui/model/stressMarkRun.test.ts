import { describe, expect, it } from "vitest";
import { markAsked, marksTold } from "./stressMarkRun";

describe("what Claude asks of the user's stress marks", () => {
  it("takes a word as its key, and stresses as digits", () => {
    expect(markAsked({ action: "set", language: "en", word: "Desert,", stresses: "01" })).toEqual({ request: { action: "set", language: "en", word: "desert", stresses: "01" } });
    expect(markAsked({ action: "clear", language: "es", word: "vamo", stresses: "" })).toEqual({ request: { action: "clear", language: "es", word: "vamo", stresses: "" } });
    expect(markAsked({ action: "list", language: "en", word: "", stresses: "" })).toEqual({ request: { action: "list" } });
  });

  it.each([
    [{ action: "mark", language: "en", word: "desert", stresses: "01" }, "action"],
    [{ action: "set", language: "fr", word: "desert", stresses: "01" }, "language"],
    [{ action: "set", language: "en", word: "two words", stresses: "11" }, "word"],
    [{ action: "set", language: "en", word: "", stresses: "1" }, "word"],
    [{ action: "set", language: "en", word: "desert", stresses: "" }, "stresses"],
    [{ action: "set", language: "en", word: "desert", stresses: "/u" }, "stresses"],
  ])("refuses %o, naming %s", (input, field) => {
    const checked = markAsked(input);
    expect("refusal" in checked && checked.refusal).toContain(`${field} must`);
  });

  it("tells the marks, or that there are none", () => {
    expect(marksTold({})).toBe("The user has marked no word's stress in this project.");
    expect(marksTold({ en: { desert: "01" } })).toBe('The user\'s stress marks in this project:\nen "desert": 01 (2 syllables, stressed on the 2nd)');
  });
});
