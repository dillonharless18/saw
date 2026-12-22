import { describe, expect, it } from "vitest";

import { CLAUDE_TABS, FIRST_CLAUDE_TAB, FIRST_PANE, SETTINGS_PANES, tabAfterKey } from "./settingsPanes";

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
    expect(tabAfterKey(SETTINGS_PANES, pane, key)).toBe(next);
  });

  it("leaves every other key to the pane", () => {
    expect(tabAfterKey(SETTINGS_PANES, "Claude", "Tab")).toBeNull();
    expect(tabAfterKey(SETTINGS_PANES, "Claude", "ArrowDown")).toBeNull();
    expect(tabAfterKey(SETTINGS_PANES, "Claude", " ")).toBeNull();
  });
});

describe("the Claude pane's tabs", () => {
  it("are Model and Memory, opening on Model", () => {
    expect(CLAUDE_TABS).toEqual(["Model", "Memory"]);
    expect(FIRST_CLAUDE_TAB).toBe("Model");
  });

  it.each([
    ["Model", "ArrowRight", "Memory"],
    ["Memory", "ArrowRight", "Model"],
    ["Model", "ArrowLeft", "Memory"],
    ["Memory", "Home", "Model"],
    ["Model", "End", "Memory"],
  ] as const)("from %s, %s goes to %s", (tab, key, next) => {
    expect(tabAfterKey(CLAUDE_TABS, tab, key)).toBe(next);
  });

  it("leaves every other key to the tab", () => {
    expect(tabAfterKey(CLAUDE_TABS, "Model", "ArrowDown")).toBeNull();
  });
});
