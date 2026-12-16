import { describe, expect, it } from "vitest";

import type { FoundEffect, PluginsView } from "./bridge";
import { busChainOf, effectGroups, masterChainOf, trackChainOf } from "./effectsMenu";

const effect = (name: string, kind: string) => ({ id: `au:aufx:${name}:ACME`, name, maker: "ACME", kind }) as FoundEffect;
const plugins = (...effects: FoundEffect[]): PluginsView => ({ scanning: false, found: [], effects, missing: [], missingEffects: [], slowToStart: [], starting: [] });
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

describe("a chain's missing effects", () => {
  const chained = { effects: ["a", "b"], effectsOn: [true, true] };
  const missingOnBus7AndTrack7: PluginsView = {
    ...plugins(),
    missingEffects: [
      { of: { strip: "bus", bus: 7 }, effect: 1 },
      { of: { strip: "track", track: 7 }, effect: 0 },
    ],
  };
  const missingPlaces = (effects: { place: number; missing: boolean }[]) => effects.filter((each) => each.missing).map((each) => each.place);

  it("are the places missed on that strip alone, never a place missed on another kind of strip with the same number", () => {
    expect(missingPlaces(busChainOf({ id: 7, name: "Verb", ...chained }, missingOnBus7AndTrack7).effects)).toEqual([1]);
    expect(missingPlaces(busChainOf({ id: 8, name: "Delay", ...chained }, missingOnBus7AndTrack7).effects)).toEqual([]);
    expect(missingPlaces(trackChainOf({ id: 7, name: "Keys", ...chained }, missingOnBus7AndTrack7).effects)).toEqual([0]);
    expect(missingPlaces(masterChainOf({ masterEffects: ["a", "b"], masterEffectsOn: [true, true] }, missingOnBus7AndTrack7).effects)).toEqual([]);
  });
});
