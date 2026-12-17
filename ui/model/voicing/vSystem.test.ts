import { describe, expect, it } from "vitest";
import { pitchesOf } from "../../testing/chordsForTests";
import { voicingGroupOf } from "./vSystem";

const groupOf = (notes: string) => voicingGroupOf(pitchesOf(notes));

describe("Ted Greene's voicing groups, by Method 1", () => {
  it("puts the archive's worked example, a first-inversion E major 7, in V-2", () => {
    expect(groupOf("G#3 D#4 E4 B4")).toBe(2);
  });

  it("puts close position in V-1 and its drop-2 in V-2", () => {
    expect(groupOf("C4 E4 G4 B4")).toBe(1);
    expect(groupOf("G3 C4 E4 B4")).toBe(2);
  });

  it("reads each of the six rows of the formula table", () => {
    expect(groupOf("E3 G3 C4 B4")).toBe(3);
    expect(groupOf("G3 E4 B4 C5")).toBe(4);
    expect(groupOf("C4 G4 E5 B5")).toBe(5);
    expect(groupOf("E3 C4 B4 G5")).toBe(8);
  });

  it("moves a group when two neighbouring voices are more than an octave apart", () => {
    expect(groupOf("C3 E4 G4 B4")).toBe(6);
    expect(groupOf("G2 C4 E4 B4")).toBe(7);
    expect(groupOf("G3 C4 E4 B5")).toBe(9);
    expect(groupOf("G2 C3 E4 B4")).toBe(10);
    expect(groupOf("G3 E4 B4 C6")).toBe(11);
    expect(groupOf("E2 G3 C4 B4")).toBe(12);
    expect(groupOf("C3 E3 G4 B4")).toBe(13);
    expect(groupOf("C4 E4 G4 B5")).toBe(14);
  });

  it("is the same group in any key and for any quality spaced the same way", () => {
    expect(groupOf("D4 F4 A4 C5")).toBe(1);
    expect(groupOf("A3 D4 F4 C5")).toBe(2);
  });

  it("gives no group to what the system leaves out: doublings, other note counts, and spreads the table has no row for", () => {
    expect(groupOf("C4 E4 G4 C5")).toBeNull();
    expect(groupOf("C4 E4 G4")).toBeNull();
    expect(groupOf("C2 E3 G4 B4")).toBeNull();
    expect(groupOf("E3 G3 C4 B5")).toBeNull();
  });
});
