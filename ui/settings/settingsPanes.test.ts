import { describe, expect, it } from "vitest";

import { FIRST_PANE, paneAfterKey, SETTINGS_PANES } from "./settingsPanes";

describe("the Settings window's panes", () => {
  it("are General, Sound, Appearance, Beatbox, Claude and AI Apps, opening on General", () => {
    expect(SETTINGS_PANES).toEqual(["General", "Sound", "Appearance", "Beatbox", "Claude", "AI Apps"]);
    expect(FIRST_PANE).toBe("General");
  });

  it.each([
    ["General", "ArrowRight", "Sound"],
    ["Sound", "ArrowRight", "Appearance"],
    ["Appearance", "ArrowRight", "Beatbox"],
    ["Beatbox", "ArrowRight", "Claude"],
    ["AI Apps", "ArrowRight", "General"],
    ["General", "ArrowLeft", "AI Apps"],
    ["Claude", "ArrowLeft", "Beatbox"],
    ["AI Apps", "Home", "General"],
    ["General", "End", "AI Apps"],
  ] as const)("from %s, %s goes to %s", (pane, key, next) => {
    expect(paneAfterKey(pane, key)).toBe(next);
  });

  it("leaves every other key to the pane", () => {
    expect(paneAfterKey("Claude", "Tab")).toBeNull();
    expect(paneAfterKey("Claude", "ArrowDown")).toBeNull();
    expect(paneAfterKey("Claude", " ")).toBeNull();
  });
});
