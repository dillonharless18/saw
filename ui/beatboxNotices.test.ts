import { describe, expect, it } from "vitest";

import { afterTheTake, unclearHitsLine } from "./beatboxNotices";

describe("the line after a beatbox take", () => {
  it("counts the hits that didn't clearly match", () => {
    expect(unclearHitsLine(1)).toBe("1 hit didn't clearly match a sound: it went on the nearest pad");
    expect(unclearHitsLine(4)).toBe("4 hits didn't clearly match a sound: they went on the nearest pad");
  });

  it("shows nothing when every hit matched", () => {
    expect(unclearHitsLine(0)).toBeNull();
    expect(afterTheTake("", { hits: 12, unclear: 0 })).toBeNull();
  });

  it("follows what was left out, and a take that was not a beatbox says only that", () => {
    expect(afterTheTake("1 note was left out: 1 past the project's end.", { hits: 3, unclear: 2 })).toBe(
      "1 note was left out: 1 past the project's end. 2 hits didn't clearly match a sound: they went on the nearest pad",
    );
    expect(afterTheTake("", null)).toBeNull();
  });
});
