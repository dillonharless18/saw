import { describe, expect, it } from "vitest";

import { costWorded, gridSaid, lensesHaving, NOTHING_PICKED, picksFromLens, picksFromProject, withPick } from "./blendGrid";
import { BLEND_LIMIT, blendTokens, lensOf, partPicked, PART_KINDS, type PartPicked } from "./lenses";

const parts = (...ids: string[]): PartPicked[] => ids.map((id) => partPicked(id)!);

const jazzMetal = withPick(withPick(withPick(NOTHING_PICKED, "harmony", "jazz"), "groove", "metal"), "bass", "jazz");

describe("the blend grid", () => {
  it("offers in each row only the lenses that have that kind of part", () => {
    for (const { id: kind } of PART_KINDS) {
      for (const lens of lensesHaving(kind)) expect(lens.parts.some((part) => part.kind === kind)).toBe(true);
    }
    expect(lensesHaving("bass").map(({ id }) => id)).toContain("jazz");
    expect(lensesHaving("bass").map(({ id }) => id)).not.toContain("metal");
    expect(lensesHaving("sound").map(({ id }) => id)).not.toContain("jazz");
  });

  it("starts from a built-in lens with each of its parts in its row", () => {
    const metal = lensOf("metal")!;
    expect(picksFromLens(metal)).toEqual({ harmony: "metal", groove: "metal", sound: "metal" });
    expect(gridSaid(picksFromLens(metal)).parts.map((each) => each.part)).toEqual(metal.parts);
  });

  it("opens on the project's blend or built-in lens, and empty with none", () => {
    expect(picksFromProject({ name: "x", parts: ["jazz.harmony", "metal.groove"] })).toEqual({ harmony: "jazz", groove: "metal" });
    expect(picksFromProject("metal")).toEqual(picksFromLens(lensOf("metal")!));
    expect(picksFromProject(null)).toEqual(NOTHING_PICKED);
  });

  it("replaces a row's pick, and choosing — clears it", () => {
    const rock = withPick(jazzMetal, "harmony", "rock");
    expect(rock.harmony).toBe("rock");
    const cleared = withPick(jazzMetal, "bass", null);
    expect(cleared).toEqual({ harmony: "jazz", groove: "metal" });
    expect(jazzMetal.bass).toBe("jazz");
  });

  it("says the blend to keep, in kind order, with its cost against the limit", () => {
    const said = gridSaid(jazzMetal);
    expect(said.blend).toEqual({ name: "Jazz harmony, Metal groove & drums, Jazz bass", parts: ["jazz.harmony", "metal.groove", "jazz.bass"] });
    expect(said.tokens).toBe(blendTokens(parts("jazz.harmony", "metal.groove", "jazz.bass")));
    expect(said.drop).toBeNull();
  });

  it("keeps nothing and costs nothing with no row picked", () => {
    expect(gridSaid(NOTHING_PICKED)).toEqual({ parts: [], blend: null, tokens: 0, drop: null, clashes: [] });
    expect(costWorded(gridSaid(NOTHING_PICKED))).toBe("Pick a part in any row to start a blend.");
  });

  it("words the clashes for the user, and they change as rows change", () => {
    expect(gridSaid(jazzMetal).clashes).toEqual(["Jazz bass assumes a swung feel; Metal groove & drums is straight. Claude will follow the groove."]);
    expect(gridSaid(withPick(jazzMetal, "groove", "jazz")).clashes).toEqual([]);
    expect(gridSaid(withPick(withPick(jazzMetal, "harmony", "hip-hop"), "groove", "house")).clashes).toContain(
      "Hip-hop harmony assumes 85–95 bpm; House groove & drums runs at 115–130 bpm. Claude will follow the groove.",
    );
  });

  it("over the limit keeps no blend and names the part to drop", () => {
    const tooBig = { harmony: "rnb-gospel", groove: "latin", bass: "hip-hop", melody: "pop" };
    const said = gridSaid(tooBig);
    expect(said.tokens).toBeGreaterThan(BLEND_LIMIT);
    expect(said.blend).toBeNull();
    expect(said.drop && `${said.drop.lens.id}.${said.drop.part.kind}`).toBe("hip-hop.bass");
    expect(costWorded(said)).toBe(`About ${said.tokens} tokens of ${BLEND_LIMIT}. Too many: drop Hip-hop bass to fit.`);
    expect(costWorded(gridSaid(jazzMetal))).toBe(`About ${gridSaid(jazzMetal).tokens} tokens of ${BLEND_LIMIT}.`);
  });
});
