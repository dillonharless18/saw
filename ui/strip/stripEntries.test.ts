import { describe, expect, it } from "vitest";

import { entryForCode, hoverWords, isChosen, keyNameOf, STRIP_ENTRIES, type StripNow } from "./stripEntries";

const AT_REST: StripNow = { pane: "chat", teachSoundsOpen: false, settingsOpen: false };

describe("the strip's entries", () => {
  it("are Chat, Lyrics, Lens and Teach Your Sounds at the top and Settings at the foot, in that order", () => {
    expect(STRIP_ENTRIES.map(({ name, at }) => `${name} ${at}`)).toEqual(["Chat top", "Lyrics top", "Lens top", "Teach Your Sounds top", "Settings foot"]);
  });

  it("each have a key of their own, ⌥⌘1 to ⌥⌘4, and the gear the menu's ⌘,", () => {
    const names = STRIP_ENTRIES.map((entry) => keyNameOf(entry.key));
    expect(names).toEqual(["⌥⌘1", "⌥⌘2", "⌥⌘3", "⌥⌘4", "⌘,"]);
    expect(new Set(names).size).toBe(names.length);
  });

  it("name their key in their hover words", () => {
    for (const entry of STRIP_ENTRIES) expect(hoverWords(entry)).toMatch(new RegExp(`\\(${keyNameOf(entry.key)}\\)$`));
  });

  it("are found by the key's code, and the gear's menu key is not one the page answers", () => {
    expect(entryForCode("Digit3")?.id).toBe("lens");
    expect(entryForCode("Digit5")).toBeNull();
    expect(entryForCode("Comma")).toBeNull();
  });

  it("are chosen one pane at a time, with Teach Your Sounds and Settings chosen while their windows are open", () => {
    const chosen = (now: StripNow) => STRIP_ENTRIES.filter((entry) => isChosen(entry.id, now)).map((entry) => entry.id);
    expect(chosen(AT_REST)).toEqual(["chat"]);
    expect(chosen({ ...AT_REST, pane: "lens" })).toEqual(["lens"]);
    expect(chosen({ pane: "lyrics", teachSoundsOpen: true, settingsOpen: true })).toEqual(["lyrics", "teachSounds", "settings"]);
  });
});
