import { describe, expect, it } from "vitest";

import { paneShown } from "./useRightPane";
import { entryForCode, otherWayIn, hoverWords, isChosen, keyNameOf, lensEntryName, STRIP_ENTRIES, type StripNow } from "./stripEntries";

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

describe("the other way in to each entry", () => {
  it("is its key, and the menu bar's item where it has one, so nothing taken off the strip is out of reach", () => {
    expect(STRIP_ENTRIES.map(otherWayIn)).toEqual(["⌥⌘1", "⌥⌘2", "⌥⌘3", "⌥⌘4 or View ▸ Teach Your Sounds…", "⌘, or SAW ▸ Settings…"]);
  });
});

describe("the Lens entry's name", () => {
  const lens = STRIP_ENTRIES.find((entry) => entry.id === "lens")!;

  it("is Lens with no lens picked, and names the lens picked otherwise, in its hover words too", () => {
    expect(lensEntryName(null)).toBe("Lens");
    expect(lensEntryName("jazz")).toBe("Lens: Jazz");
    expect(hoverWords(lens, lensEntryName(null))).toBe("Show the genre lens Claude reads, and what each lens tells Claude (⌥⌘3)");
    expect(hoverWords(lens, lensEntryName("jazz"))).toBe("Lens: Jazz. Show the genre lens Claude reads, and what each lens tells Claude (⌥⌘3)");
  });
});

describe("the pane shown", () => {
  it("is the one asked for in this project, and the chat once another project opens", () => {
    expect(paneShown({ pane: "lyrics", inProject: 2 }, 2)).toBe("lyrics");
    expect(paneShown({ pane: "lyrics", inProject: 2 }, 3)).toBe("chat");
  });
});
