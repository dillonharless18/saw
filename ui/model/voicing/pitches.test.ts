import { describe, expect, it } from "vitest";
import { pitchOf, pitchesOf } from "./pitches";

describe("note names as pitches", () => {
  it("reads names the way the piano roll writes them, with sharps or flats", () => {
    expect(pitchOf("C4")).toBe(60);
    expect(pitchOf("C#4")).toBe(61);
    expect(pitchOf("Db4")).toBe(61);
    expect(pitchOf("B-1")).toBe(11);
    expect(pitchOf("Cb4")).toBe(59);
    expect(pitchesOf("E2 A2")).toEqual([40, 45]);
  });

  it("refuses what isn't a note name", () => {
    expect(pitchOf("H4")).toBeNull();
    expect(pitchOf("C")).toBeNull();
    expect(pitchOf("C10")).toBeNull();
  });
});
