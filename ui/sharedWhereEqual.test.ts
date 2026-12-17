import { describe, expect, it } from "vitest";

import { sharedWhereEqual } from "./sharedWhereEqual";

describe("sharedWhereEqual", () => {
  it("keeps the earlier value where the later one is equal to it", () => {
    const before = { tracks: [{ id: 1, muted: false, clips: [{ id: 7 }] }, { id: 2, muted: false, clips: [] }], tempo: 96 };
    const after = { tracks: [{ id: 1, muted: false, clips: [{ id: 7 }] }, { id: 2, muted: true, clips: [] }], tempo: 96 };
    const shared = sharedWhereEqual(before, after);
    expect(shared).toEqual(after);
    expect(shared.tracks[0]).toBe(before.tracks[0]);
    expect(shared.tracks[1]).not.toBe(before.tracks[1]);
    expect(shared.tracks[1].clips).toBe(before.tracks[1].clips);
  });

  it("gives back the earlier value itself when nothing changed", () => {
    const before = { tracks: [{ id: 1, name: "Bass" }], key: null };
    expect(sharedWhereEqual(before, structuredClone(before))).toBe(before);
  });

  it("takes the later value where a key, a length or a kind differs", () => {
    expect(sharedWhereEqual({ a: 1 }, { a: 1, b: undefined })).toEqual({ a: 1, b: undefined });
    expect(sharedWhereEqual({ a: 1, b: 2 }, { a: 1 })).toEqual({ a: 1 });
    expect(sharedWhereEqual([1, 2], [1, 2, 3])).toEqual([1, 2, 3]);
    expect(sharedWhereEqual([1], { 0: 1 })).toEqual({ 0: 1 });
    expect(sharedWhereEqual(null, { a: 1 })).toEqual({ a: 1 });
    expect(sharedWhereEqual(Number.NaN, Number.NaN)).toBeNaN();
  });
});
