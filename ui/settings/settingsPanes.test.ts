import { describe, expect, it } from "vitest";

import { FIRST_PANE, SETTINGS_PANES, TEACHING_PANE, paneAfterKey } from "./settingsPanes";

describe("the Settings window's panes", () => {
  it("are General, Sound, Appearance, Claude, Claude's Memory and AI Apps, then Beatbox last, opening on General", () => {
    expect(SETTINGS_PANES).toEqual(["General", "Sound", "Appearance", "Claude", "Claude's Memory", "AI Apps", "Beatbox"]);
    expect(FIRST_PANE).toBe("General");
    expect(SETTINGS_PANES.at(-1)).toBe(TEACHING_PANE);
  });

  it.each([
    ["General", "ArrowDown", "Sound"],
    ["Sound", "ArrowDown", "Appearance"],
    ["Appearance", "ArrowDown", "Claude"],
    ["Claude", "ArrowDown", "Claude's Memory"],
    ["Claude's Memory", "ArrowDown", "AI Apps"],
    ["AI Apps", "ArrowDown", "Beatbox"],
    ["Beatbox", "ArrowDown", "General"],
    ["General", "ArrowUp", "Beatbox"],
    ["Claude's Memory", "ArrowUp", "Claude"],
    ["AI Apps", "Home", "General"],
    ["General", "End", "Beatbox"],
  ] as const)("from %s, %s goes to %s", (pane, key, next) => {
    expect(paneAfterKey(pane, key)).toBe(next);
  });

  it.each(["Tab", "ArrowRight", "ArrowLeft", " ", "Enter"])("leaves %j to the pane", (key) => {
    expect(paneAfterKey("Claude", key)).toBeNull();
  });
});
