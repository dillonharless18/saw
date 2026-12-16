import { describe, expect, it } from "vitest";

import { effectStripOf, moveOnto, takesTheEffect, type MixStrip } from "./mixCarrying";
import { bus, track } from "./testing/fakeBridge";

const synth: MixStrip = { strip: "track", track: track(1, "Synth", { effects: ["a", "b"] }) };
const bass: MixStrip = { strip: "track", track: track(2, "Bass", { effects: ["c"] }) };
const drums: MixStrip = { strip: "bus", bus: bus(7, "Drums", { effects: ["d", "e", "f"] }) };
const keys: MixStrip = { strip: "bus", bus: bus(8, "Keys") };
const master: MixStrip = { strip: "master" };

describe("the strip an effect is carried on", () => {
  it("is named by the track, the bus or the master it belongs to", () => {
    expect(effectStripOf(synth)).toEqual({ strip: "track", track: 1 });
    expect(effectStripOf(drums)).toEqual({ strip: "bus", bus: 7 });
    expect(effectStripOf(master)).toEqual({ strip: "master" });
  });
});

describe("a drop moves the carried effect", () => {
  it("from one track to the end of another", () => {
    expect(moveOnto(bass, { from: synth, place: 1 }, 0)).toEqual({ from: { strip: "track", track: 1 }, place: 1, onto: { strip: "track", track: 2 }, effectsOnto: 1 });
  });

  it("from one bus to the end of another", () => {
    expect(moveOnto(keys, { from: drums, place: 2 }, 0)).toEqual({ from: { strip: "bus", bus: 7 }, place: 2, onto: { strip: "bus", bus: 8 }, effectsOnto: 0 });
  });

  it("along the master to the end of its own effects", () => {
    expect(moveOnto(master, { from: master, place: 0 }, 4)).toEqual({ from: { strip: "master" }, place: 0, onto: { strip: "master" }, effectsOnto: 4 });
  });

  it("nowhere when nothing is carried or it is carried from another kind of strip", () => {
    expect(moveOnto(bass, null, 0)).toBeNull();
    expect(moveOnto(drums, { from: synth, place: 0 }, 0)).toBeNull();
    expect(moveOnto(master, { from: drums, place: 0 }, 0)).toBeNull();
    expect(moveOnto(synth, { from: master, place: 0 }, 0)).toBeNull();
  });
});

describe("a strip takes a carried effect", () => {
  it("only from its own kind of strip, and only while one is carried", () => {
    expect(takesTheEffect(keys, { from: drums, place: 0 })).toBe(true);
    expect(takesTheEffect(master, { from: master, place: 0 })).toBe(true);
    expect(takesTheEffect(bass, { from: drums, place: 0 })).toBe(false);
    expect(takesTheEffect(bass, null)).toBe(false);
  });
});
