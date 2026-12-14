import { describe, expect, it } from "vitest";

import { flipped, inToolbarOrder, isToolbarItem, NONE_HIDDEN, shows, TOOLBAR_ITEMS, toolbarHiddenInWords, zoneShown } from "./toolbarItems";

describe("the toolbar's controls that can be hidden", () => {
  it("are named as the core names them, in the toolbar's order, with Play, Record and the status left out", () => {
    expect(TOOLBAR_ITEMS).toEqual([
      "cycle",
      "metronome",
      "count_in",
      "record_input",
      "key_snap",
      "record_snap",
      "pencil",
      "fit",
      "grid",
      "key",
      "meter",
      "bars",
      "tempo",
      "selection",
      "midi_keyboard",
    ]);
    expect(isToolbarItem("play")).toBe(false);
    expect(isToolbarItem("tempo")).toBe(true);
  });

  it("flips one control at a time and keeps the hidden ones in the toolbar's order", () => {
    const noTempo = flipped(NONE_HIDDEN, "tempo");
    const noCycleNorTempo = flipped(noTempo, "cycle");

    expect(noTempo).toEqual(["tempo"]);
    expect(noCycleNorTempo).toEqual(["cycle", "tempo"]);
    expect(flipped(noCycleNorTempo, "tempo")).toEqual(["cycle"]);
    expect(shows(noTempo, "tempo")).toBe(false);
    expect(shows(noTempo, "bars")).toBe(true);
    expect(inToolbarOrder(["tempo", "cycle"])).toEqual(["cycle", "tempo"]);
  });

  it("leaves a zone out only once every control in it is hidden", () => {
    expect(zoneShown(["cycle", "metronome"], "Recording")).toBe(true);
    expect(zoneShown(["cycle", "metronome", "count_in"], "Recording")).toBe(false);
    expect(zoneShown(["cycle", "metronome", "count_in"], "Editing")).toBe(true);
  });

  it("are told to Claude by their labels", () => {
    expect(toolbarHiddenInWords(NONE_HIDDEN)).toBe("The toolbar shows every control");
    expect(toolbarHiddenInWords(["tempo", "metronome"])).toBe("The toolbar leaves out: Metronome, Tempo. Their keys still work");
  });
});
