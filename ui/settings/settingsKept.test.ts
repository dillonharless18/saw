import { describe, expect, it } from "vitest";
import { allRules, declares } from "../testing/themeRules";

const lastRuleFor = (selector: string) => allRules()
    .filter(({ selectors }) => selectors.includes(selector))
    .map(({ body }) => body)
    .at(-1);

describe("a Settings list you keep, and a question with its buttons", () => {
  it("draws the list's fields as SAW's text fields, padded top and bottom as its buttons are", () => {
    for (const [property, value] of [["background", "var\\(--bg\\)"], ["border", "1px solid var\\(--border\\)"], ["border-radius", "6px"], ["font", "inherit"]])
      expect(declares(".chat-form textarea,\n.chat-form input,\n.settings-kept input", property, value)).toBe(true);
    expect(lastRuleFor(".settings-kept input")).toMatch(/\spadding: 6px 10px;/);
    expect(declares("button", "padding", "6px 14px")).toBe(true);
  });

  it("keeps a button standing in the list's group as wide as its words", () => {
    expect(declares(".settings-kept > button", "align-self", "flex-start")).toBe(true);
  });

  it("puts a question on a line of its own above its buttons, with room between them all", () => {
    expect(declares(".settings-asking", "gap", "8px")).toBe(true);
    expect(declares(".settings-asking", "flex-wrap", "wrap")).toBe(true);
    expect(declares(".settings-asking p", "flex-basis", "100%")).toBe(true);
    expect(declares(".settings-asking p", "margin", "0")).toBe(true);
  });
});
