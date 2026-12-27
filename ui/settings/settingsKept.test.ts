import { describe, expect, it } from "vitest";
import { declares, declaresLast } from "../testing/themeRules";

describe("a Settings list you keep, and a question with its buttons", () => {
  it("draws the list's fields as SAW's text fields, padded top and bottom as its buttons are", () => {
    for (const [property, value] of [["background", "var\\(--bg\\)"], ["border", "1px solid var\\(--border\\)"], ["border-radius", "6px"], ["font", "inherit"]])
      expect(declares(".chat-form textarea,\n.chat-form input,\n.settings-kept input", property, value)).toBe(true);
    expect(declaresLast(".settings-kept input", "padding", "6px 10px")).toBe(true);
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
