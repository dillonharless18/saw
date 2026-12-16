import { describe, expect, it } from "vitest";

import type { FoundEffect, PluginsView } from "./bridge";
import { effectGroups } from "./effectsMenu";

const effect = (name: string, kind: string) => ({ id: `au:aufx:${name}:ACME`, name, maker: "ACME", kind }) as FoundEffect;
const plugins = (...effects: FoundEffect[]): PluginsView => ({ scanning: false, found: [], effects, missing: [], missingEffects: [], missingBusEffects: [], missingMasterEffects: [], slowToStart: [], starting: [] });
const shown = (view: PluginsView) => effectGroups(view).map((group) => [group.kind, group.effects.map((each) => each.label)]);

describe("the effects menu's groups", () => {
  it("are the kinds that have effects, in the kinds' fixed order, an empty kind left out", () => {
    expect(shown(plugins(effect("Hall", "Reverb"), effect("Comp", "Dynamics"), effect("Para", "EQ"), effect("Wah", "Filter")))).toEqual([
      ["EQ", ["Para (ACME)"]],
      ["Dynamics", ["Comp (ACME)"]],
      ["Reverb", ["Hall (ACME)"]],
      ["Filter", ["Wah (ACME)"]],
    ]);
  });

  it("put an effect whose kind the page does not know, or that has none, under Other", () => {
    const kindless = { id: "au:aufx:Old1:ACME", name: "Old", maker: "ACME" } as FoundEffect;
    expect(shown(plugins(effect("Odd", "Granular"), kindless, effect("Echo", "Delay")))).toEqual([
      ["Delay", ["Echo (ACME)"]],
      ["Other", ["Odd (ACME)", "Old (ACME)"]],
    ]);
  });

  it("are none when no effect was found", () => {
    expect(effectGroups(plugins())).toEqual([]);
  });
});
