import { describe, expect, it } from "vitest";

import type { EffectStrip, FoundEffect, PluginsView } from "./bridge";
import { busChainOf, type EffectChain, effectGroups, MASTER_STRIP, masterChainOf, trackChainOf } from "./effectsMenu";
import { effectStateAt, type NotRunning, type PluginState } from "./pluginsNotRunning";

const effect = (name: string, kind: string) => ({ id: `au:aufx:${name}:ACME`, name, maker: "ACME", kind }) as FoundEffect;
const plugins = (...effects: FoundEffect[]): PluginsView => ({ scanning: false, found: [], effects, notRunning: [] });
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
  const chained = { effects: ["a", "b"], effectsOn: [true, true], effectSlots: [1, 2] };
  const missingOnBus7AndTrack7: PluginsView = {
    ...plugins(),
    notRunning: [
      { of: { strip: "bus", bus: 7 }, effect: 1, state: "missing" },
      { of: { strip: "track", track: 7 }, effect: 0, state: "missing" },
    ],
  };
  const missingPlaces = (effects: { place: number; state: PluginState }[]) => effects.filter((each) => each.state === "missing").map((each) => each.place);

  it("are the places missed on that strip alone, never a place missed on another kind of strip with the same number", () => {
    expect(missingPlaces(busChainOf({ id: 7, name: "Verb", ...chained }, missingOnBus7AndTrack7).effects)).toEqual([1]);
    expect(missingPlaces(busChainOf({ id: 8, name: "Delay", ...chained }, missingOnBus7AndTrack7).effects)).toEqual([]);
    expect(missingPlaces(trackChainOf({ id: 7, name: "Keys", ...chained }, missingOnBus7AndTrack7).effects)).toEqual([0]);
    expect(missingPlaces(masterChainOf({ masterEffects: ["a", "b"], masterEffectsOn: [true, true], masterEffectSlots: [3, 4] }, missingOnBus7AndTrack7).effects)).toEqual([]);
  });
});

describe("which state an effect is in", () => {
  const keys = { strip: "track", track: 7 } as const;
  const at = (effect: number, state: NotRunning) => ({ of: keys, effect, state });
  const cases: { name: string; view: Partial<PluginsView>; state: PluginState }[] = [
    { name: "running when nothing names it", view: {}, state: "running" },
    { name: "missing when it could not start", view: { notRunning: [at(0, "missing")] }, state: "missing" },
    { name: "late when its start took too long", view: { notRunning: [at(0, "late")] }, state: "late" },
    { name: "starting while SAW waits for it", view: { notRunning: [at(0, "starting")] }, state: "starting" },
    { name: "running when another place is starting", view: { notRunning: [at(1, "starting")] }, state: "running" },
    { name: "running when the same place on another kind of strip is late", view: { notRunning: [{ of: { strip: "bus", bus: 7 }, effect: 0, state: "late" }] }, state: "running" },
    { name: "running when only the track's instrument is late", view: { notRunning: [{ of: keys, state: "late" }] }, state: "running" },
  ];

  it.each(cases)("is $name", ({ view, state }) => {
    expect(effectStateAt({ ...plugins(), ...view }, keys, 0, undefined)).toBe(state);
  });
});

describe("a missing effect's slot, read from a plugins view sent before an edit beside the project after it", () => {
  const missingIn = (of: EffectStrip, effect: number, slot: number): PluginsView => ({ ...plugins(), notRunning: [{ of, effect, slot, state: "missing" }] });
  const statesOf = (chain: EffectChain) => chain.effects.map((each) => each.state);
  const keys = { strip: "track", track: 7 } as const;
  const verb = { strip: "bus", bus: 3 } as const;

  it("stays on the effect, not its old place, when the effect above it on a track is removed", () => {
    const afterTheReverbWent = { id: 7, name: "Keys", effects: ["plugin"], effectsOn: [true], effectSlots: [12] };
    expect(statesOf(trackChainOf(afterTheReverbWent, missingIn(keys, 1, 12)))).toEqual(["missing"]);
  });

  it("stays on the effect, and greys none that took its old place, when it is dragged above the effect over it on a bus", () => {
    const afterTheDrag = { id: 3, name: "Verb", effects: ["plugin", "reverb"], effectsOn: [true, true], effectSlots: [12, 11] };
    expect(statesOf(busChainOf(afterTheDrag, missingIn(verb, 1, 12)))).toEqual(["missing", "running"]);
  });

  it("stays on the effect when an effect above it on the master is removed and another is added below", () => {
    const afterTheEdit = { masterEffects: ["plugin", "delay"], masterEffectsOn: [true, true], masterEffectSlots: [12, 14] };
    expect(statesOf(masterChainOf(afterTheEdit, missingIn(MASTER_STRIP, 1, 12)))).toEqual(["missing", "running"]);
  });

  it("follows the effect to another strip it was moved onto, and greys nothing on the strip it left", () => {
    const keysLeft = { id: 7, name: "Keys", effects: ["reverb"], effectsOn: [true], effectSlots: [11] };
    const verbNow = { id: 3, name: "Verb", effects: ["plugin"], effectsOn: [true], effectSlots: [12] };
    expect([statesOf(trackChainOf(keysLeft, missingIn(keys, 0, 12))), statesOf(busChainOf(verbNow, missingIn(keys, 0, 12)))]).toEqual([["running"], ["missing"]]);
  });

  it("greys nothing once the effect is gone from the project", () => {
    const afterItWent = { id: 7, name: "Keys", effects: ["reverb"], effectsOn: [true], effectSlots: [11] };
    expect(statesOf(trackChainOf(afterItWent, missingIn(keys, 1, 12)))).toEqual(["running"]);
  });

  it("is late as told, kept on the effect the same way", () => {
    const late: PluginsView = { ...plugins(), notRunning: [{ of: keys, effect: 1, slot: 12, state: "late" }] };
    expect(statesOf(trackChainOf({ id: 7, name: "Keys", effects: ["plugin"], effectsOn: [true], effectSlots: [12] }, late))).toEqual(["late"]);
  });

  it("is found by its slot before an effect still starting is found by the place it was dragged into", () => {
    const startingThenMissing: PluginsView = { ...plugins(), notRunning: [{ of: keys, effect: 0, state: "starting" }, { of: keys, effect: 1, slot: 12, state: "missing" }] };
    expect(statesOf(trackChainOf({ id: 7, name: "Keys", effects: ["plugin", "reverb"], effectsOn: [true, true], effectSlots: [12, 11] }, startingThenMissing))).toEqual(["missing", "running"]);
  });

  it("is still read by place for an effect still starting, which holds no slot yet", () => {
    const starting: PluginsView = { ...plugins(), notRunning: [{ of: keys, effect: 1, state: "starting" }] };
    expect(statesOf(trackChainOf({ id: 7, name: "Keys", effects: ["reverb", "plugin"], effectsOn: [true, true], effectSlots: [11, 12] }, starting))).toEqual(["running", "starting"]);
  });
});
