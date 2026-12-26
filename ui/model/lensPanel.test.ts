import { describe, expect, it } from "vitest";

import type { SavedLensesRead } from "../bridge";
import { LENSES } from "./lenses";
import { lensPanelShown } from "./lensPanel";
import { wordsSought } from "./lensSearch";

const NONE_SAVED: SavedLensesRead = { lenses: [], trouble: null };
const jazzMetal = { name: "Jazz-metal", parts: ["jazz.harmony", "metal.groove"] };
const ONE_SAVED: SavedLensesRead = { lenses: [jazzMetal], trouble: null };
const DAMAGED: SavedLensesRead = { lenses: [], trouble: { cause: "damaged", said: "SAW cannot read your saved lenses." } };
const names = (found: readonly { item: { name: string } }[]) => found.map(({ item }) => item.name);

describe("what the Lens panel shows", () => {
  it("puts Your lenses after the built-in lenses while none is saved, and before them once one is, or the file has trouble", () => {
    expect(lensPanelShown(null, NONE_SAVED, false, null).yoursAt).toBe("after built-in");
    expect(lensPanelShown(null, ONE_SAVED, false, null).yoursAt).toBe("before built-in");
    expect(lensPanelShown(null, DAMAGED, false, null).yoursAt).toBe("before built-in");
  });

  it("shows every lens while nothing is sought", () => {
    const shown = lensPanelShown(null, ONE_SAVED, false, null);

    expect(names(shown.builtIn)).toEqual(LENSES.map(({ name }) => name));
    expect(names(shown.yours)).toEqual(["Jazz-metal"]);
    expect(shown.nothingFound).toBe(false);
  });

  it("narrows both lists to the lenses that have the words", () => {
    const shown = lensPanelShown(null, ONE_SAVED, false, wordsSought("triplet"));

    expect(names(shown.builtIn)).toEqual(["Hip-hop", "Metal", "Blues", "Dubstep", "Reggae"]);
    expect(names(shown.yours)).toEqual(["Jazz-metal"]);
  });

  it("hides Your lenses when none of them has the words, unless the file has trouble or SAW has just said something there", () => {
    const shuffle = wordsSought("shuffle");

    expect(lensPanelShown(null, ONE_SAVED, false, shuffle).yoursAt).toBe("hidden");
    expect(lensPanelShown(null, ONE_SAVED, true, shuffle).yoursAt).toBe("before built-in");
    expect(lensPanelShown(null, DAMAGED, false, shuffle).yoursAt).toBe("before built-in");
  });

  it("says nothing was found only when no list has a lens with the words", () => {
    expect(lensPanelShown(null, ONE_SAVED, false, wordsSought("polka")).nothingFound).toBe(true);
    expect(lensPanelShown(null, ONE_SAVED, false, wordsSought("shuffle")).nothingFound).toBe(false);
  });

  it("shows a blend in use that is not saved on its own line, and not one that is saved", () => {
    expect(lensPanelShown(jazzMetal, NONE_SAVED, false, null).unsavedBlend?.item.name).toBe("Jazz-metal");
    expect(lensPanelShown(jazzMetal, ONE_SAVED, false, null).unsavedBlend).toBeNull();
    expect(lensPanelShown("jazz", NONE_SAVED, false, null).unsavedBlend).toBeNull();
  });
});
