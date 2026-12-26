import { describe, expect, it } from "vitest";

import { FIRST_PANE, SETTINGS_PANES, paneAfterKey } from "./settingsPanes";

describe("the Settings window's panes", () => {
  it("are General, Sound, Appearance, Claude, Claude's Memory, Word Stresses and AI Apps, opening on General", () => {
    expect(SETTINGS_PANES).toEqual(["General", "Sound", "Appearance", "Claude", "Claude's Memory", "Word Stresses", "AI Apps"]);
    expect(FIRST_PANE).toBe("General");
  });

  it.each([
    ["General", "ArrowDown", "Sound"],
    ["Sound", "ArrowDown", "Appearance"],
    ["Appearance", "ArrowDown", "Claude"],
    ["Claude", "ArrowDown", "Claude's Memory"],
    ["Claude's Memory", "ArrowDown", "Word Stresses"],
    ["Word Stresses", "ArrowDown", "AI Apps"],
    ["AI Apps", "ArrowDown", "General"],
    ["General", "ArrowUp", "AI Apps"],
    ["Claude's Memory", "ArrowUp", "Claude"],
    ["AI Apps", "Home", "General"],
    ["General", "End", "AI Apps"],
  ] as const)("from %s, %s goes to %s", (pane, key, next) => {
    expect(paneAfterKey(pane, key)).toBe(next);
  });

  it.each(["Tab", "ArrowRight", "ArrowLeft", " ", "Enter"])("leaves %j to the pane", (key) => {
    expect(paneAfterKey("Claude", key)).toBeNull();
  });
});
