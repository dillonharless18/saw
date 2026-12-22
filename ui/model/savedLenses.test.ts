import { describe, expect, it } from "vitest";

import type { LensBlend } from "../bridge";
import { lensAsked, saveLensAsked } from "./lensRequest";
import { droppedParts, isInUse, nameRefusal, renamed, savedCopy, savedListed, withoutSaved, withSaved } from "./savedLenses";

const jazzMetal: LensBlend = { name: "Jazz-metal", parts: ["jazz.harmony", "metal.groove"] };
const withAGonePart: LensBlend = { name: "Polka-jazz", parts: ["jazz.harmony", "polka.groove"] };

describe("a saved lens's name", () => {
  it.each([
    ["", "needs a name"],
    ["   ", "needs a name"],
    ["x".repeat(61), "up to 60 characters"],
    ["Jazz", "built-in lens's name"],
    ["r&b & gospel", "built-in lens's name"],
    ["hip-hop", "built-in lens's name"],
    ["Blend", "SAW keeps for itself"],
    ["none", "SAW keeps for itself"],
    ["No lens", "SAW keeps for itself"],
    [" JAZZ-metal ", "already have a saved lens"],
  ])("%j is refused (%s)", (name, why) => {
    expect(nameRefusal(name, [jazzMetal])).toContain(why);
  });

  it("is fine when it is new, and is kept trimmed", () => {
    expect(withSaved([jazzMetal], { name: "  Trap ballad ", parts: ["hip-hop.groove"] })).toEqual({
      request: [jazzMetal, { name: "Trap ballad", parts: ["hip-hop.groove"] }],
    });
  });
});

describe("renaming and deleting a saved lens", () => {
  it("renames it in place, keeping its parts, and may change only its case", () => {
    expect(renamed([jazzMetal], "jazz-metal", "Metal-jazz")).toEqual({ request: [{ ...jazzMetal, name: "Metal-jazz" }] });
    expect(renamed([jazzMetal], "Jazz-metal", "JAZZ-METAL")).toEqual({ request: [{ ...jazzMetal, name: "JAZZ-METAL" }] });
  });

  it("refuses a name that is a built-in lens's or another saved lens's", () => {
    const both = [jazzMetal, withAGonePart];
    expect(renamed(both, "Jazz-metal", "Rock")).toEqual({ refusal: expect.stringContaining("built-in") });
    expect(renamed(both, "Jazz-metal", "polka-jazz")).toEqual({ refusal: expect.stringContaining("already have") });
  });

  it("deletes it, and refuses one that isn't saved", () => {
    expect(withoutSaved([jazzMetal, withAGonePart], "JAZZ-METAL")).toEqual({ request: [withAGonePart] });
    expect(withoutSaved([jazzMetal], "Gone")).toEqual({ refusal: 'There is no saved lens named "Gone".' });
    expect(renamed([jazzMetal], "Gone", "Here")).toEqual({ refusal: 'There is no saved lens named "Gone".' });
  });
});

describe("a saved lens whose part no longer exists", () => {
  it("is read without it, and says so", () => {
    expect(droppedParts(withAGonePart)).toEqual(["polka.groove"]);
    expect(savedCopy(withAGonePart)).toEqual({ name: "Polka-jazz", parts: ["jazz.harmony"] });
    expect(savedListed([withAGonePart])).toBe(
      `The user's saved lenses:\n"Polka-jazz": jazz.harmony. polka.groove is left out: no lens has that part now.`,
    );
  });

  it("with no part left can't be used", () => {
    const allGone = { name: "Gone", parts: ["polka.groove"] };
    expect(savedCopy(allGone)).toBeNull();
    expect(lensAsked({ lens: "Gone", parts: [] }, [allGone])).toEqual({ refusal: expect.stringContaining("can't be used") });
  });

  it("is used by set_lens as its copy, with a note, and is the project's lens in use", () => {
    expect(lensAsked({ lens: "polka-jazz", parts: [] }, [withAGonePart])).toEqual({
      request: { lens: { name: "Polka-jazz", parts: ["jazz.harmony"] }, notes: ["polka.groove is left out: no lens has that part now."] },
    });
    expect(isInUse({ name: "Polka-jazz", parts: ["jazz.harmony"] }, withAGonePart)).toBe(true);
    expect(isInUse({ name: "Polka-jazz", parts: ["rock.harmony"] }, withAGonePart)).toBe(false);
    expect(isInUse("jazz", withAGonePart)).toBe(false);
  });
});

describe("set_lens with saved lenses", () => {
  it("refuses an unknown lens naming the saved lenses too", () => {
    expect(lensAsked({ lens: "Gone", parts: [] }, [jazzMetal])).toEqual({ refusal: expect.stringContaining('"Jazz-metal", "blend", or "none"') });
  });

  it("still takes a built-in lens before a saved lens of that name could", () => {
    expect(lensAsked({ lens: "jazz", parts: [] }, [{ name: "jazz", parts: ["rock.harmony"] }])).toEqual({ request: { lens: "jazz", notes: [] } });
  });
});

describe("save_lens's input", () => {
  it("checks a saved blend's parts as set_lens does, in kind order", () => {
    expect(saveLensAsked({ operation: "save", name: "Jazz-metal", to: "", parts: ["metal.groove", "jazz.harmony"] })).toEqual({
      request: { operation: "save", lens: jazzMetal, notes: [] },
    });
    expect(saveLensAsked({ operation: "save", name: "Jazz-metal", to: "", parts: ["metal.bass"] })).toEqual({ refusal: expect.stringContaining("Metal's parts are") });
    expect(saveLensAsked({ operation: "save", name: "Jazz-metal", to: "", parts: [] })).toEqual({ refusal: expect.stringContaining("at least one part") });
  });

  it("needs a name except to list, and a known operation", () => {
    expect(saveLensAsked({ operation: "list", name: "", to: "", parts: [] })).toEqual({ request: { operation: "list" } });
    expect(saveLensAsked({ operation: "delete", name: " ", to: "", parts: [] })).toEqual({ refusal: "delete needs the saved lens's name." });
    expect(saveLensAsked({ operation: "rename", name: "A", to: "B", parts: [] })).toEqual({ request: { operation: "rename", name: "A", to: "B" } });
    expect(saveLensAsked({ operation: "forget", name: "A", to: "", parts: [] })).toEqual({ refusal: expect.stringContaining("operation must be one of") });
  });
});
