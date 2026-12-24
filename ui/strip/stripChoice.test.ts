import { describe, expect, it } from "vitest";

import { STRIP_ENTRIES } from "./stripEntries";
import { isStarting, movedBy, onStrip, STARTING_STRIP, stripArranged, stripInContext, stripInWords, stripKept, stripShowing, withShown, type StripKept } from "./stripChoice";

const ids = (arranged: ReturnType<typeof stripArranged>) => arranged.map(({ entry, shown }) => `${entry.id}${shown ? "" : " off"}`);

describe("the strip as you arranged it", () => {
  it("is the starting set when nothing is kept", () => {
    expect(ids(stripArranged([]))).toEqual(["chat", "lyrics", "lens", "teachSounds", "settings"]);
    expect(isStarting(stripArranged([]))).toBe(true);
    expect(stripKept(STARTING_STRIP)).toEqual(STRIP_ENTRIES.map(({ id }) => ({ id, shown: true })));
  });

  it("keeps your order and the icons you took off", () => {
    const kept: StripKept = [
      { id: "lens", shown: true },
      { id: "chat", shown: true },
      { id: "lyrics", shown: false },
      { id: "teachSounds", shown: true },
      { id: "settings", shown: true },
    ];
    expect(ids(stripArranged(kept))).toEqual(["lens", "chat", "lyrics off", "teachSounds", "settings"]);
    expect(onStrip(stripArranged(kept)).map(({ id }) => id)).toEqual(["lens", "chat", "teachSounds", "settings"]);
    expect(stripKept(stripArranged(kept))).toEqual(kept);
  });

  it("passes over an icon this SAW does not know and a name given twice", () => {
    const kept: StripKept = [
      { id: "mixer", shown: true },
      { id: "lens", shown: false },
      { id: "lens", shown: true },
    ];
    expect(ids(stripArranged(kept))).toEqual(["chat", "lyrics", "lens off", "teachSounds", "settings"]);
  });

  it("shows an icon a later SAW added, right after the icon it follows in the starting set", () => {
    const fromBefore: StripKept = [
      { id: "lens", shown: true },
      { id: "chat", shown: true },
      { id: "lyrics", shown: false },
      { id: "settings", shown: true },
    ];
    expect(ids(stripArranged(fromBefore))).toEqual(["lens", "teachSounds", "chat", "lyrics off", "settings"]);
    expect(ids(stripArranged([{ id: "settings", shown: false }]))).toEqual(["chat", "lyrics", "lens", "teachSounds", "settings off"]);
  });

  it("keeps the gear's end of the strip apart from the top, whatever order was kept", () => {
    const kept: StripKept = [{ id: "settings", shown: true }, { id: "lyrics", shown: true }];
    expect(ids(stripArranged(kept))).toEqual(["chat", "lyrics", "lens", "teachSounds", "settings"]);
  });
});

describe("changing the strip", () => {
  it("takes an icon off and puts it back where it was", () => {
    const off = withShown(STARTING_STRIP, "lyrics", false);
    expect(ids(off)).toEqual(["chat", "lyrics off", "lens", "teachSounds", "settings"]);
    expect(isStarting(off)).toBe(false);
    expect(isStarting(withShown(off, "lyrics", true))).toBe(true);
  });

  it("moves an icon one place up or down among the icons at its own end of the strip, and no further", () => {
    expect(ids(movedBy(STARTING_STRIP, "lens", -1))).toEqual(["chat", "lens", "lyrics", "teachSounds", "settings"]);
    expect(ids(movedBy(STARTING_STRIP, "lens", 1))).toEqual(["chat", "lyrics", "teachSounds", "lens", "settings"]);
    expect(movedBy(STARTING_STRIP, "chat", -1)).toBe(STARTING_STRIP);
    expect(movedBy(STARTING_STRIP, "teachSounds", 1)).toBe(STARTING_STRIP);
    expect(movedBy(STARTING_STRIP, "settings", -1)).toBe(STARTING_STRIP);
  });

  it("moves an icon past one taken off, which keeps its place in the list", () => {
    const off = withShown(STARTING_STRIP, "lyrics", false);
    expect(ids(movedBy(off, "lens", -1))).toEqual(["chat", "lens", "lyrics off", "teachSounds", "settings"]);
  });
});

describe("the strip Claude asks for", () => {
  it("shows the icons named, in that order, and takes the rest off, each where it would come back, after the icon before it in the starting set", () => {
    expect(ids(stripShowing(["settings", "lens", "chat"]))).toEqual(["lens", "teachSounds off", "chat", "lyrics off", "settings"]);
    expect(ids(stripShowing([]))).toEqual(["chat off", "lyrics off", "lens off", "teachSounds off", "settings off"]);
  });

  it("is told back in words", () => {
    expect(stripInWords(["lens", "chat", "settings"])).toBe("The strip shows Lens, Chat and Settings, kept for SAW as a whole and not an undo step; an icon off it still opens by its key");
    expect(stripInWords([])).toBe("The strip shows no icons, kept for SAW as a whole and not an undo step; an icon off it still opens by its key");
  });
});

describe("the strip as Claude is told it", () => {
  it("is nothing while it is the starting set, and otherwise names what is on it in order and what is off", () => {
    expect(stripInContext(STARTING_STRIP)).toBe("");
    expect(stripInContext(stripShowing(["lens", "chat", "settings"]))).toBe("The strip shows lens, chat and settings; off it: teachSounds and lyrics.");
    expect(stripInContext(stripShowing([]))).toBe("The strip shows no icons; off it: chat, lyrics, lens, teachSounds and settings.");
    expect(stripInContext(movedBy(STARTING_STRIP, "lens", -1))).toBe("The strip shows chat, lens, lyrics, teachSounds and settings; off it: none.");
  });
});
