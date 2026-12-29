import { describe, expect, it } from "vitest";

import { afterTheTake, noticeAfterTheTake, TEACHING_NUDGE, unclearHitsLine } from "./beatboxNotices";
import { letGo, said } from "./notice";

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

describe("the notice after a take", () => {
  it("nudges toward teaching the sounds when hits were unclear", () => {
    expect(noticeAfterTheTake("", { hits: 3, unclear: 2 })).toEqual(said(TEACHING_NUDGE, unclearHitsLine(2)!, { type: "teach" }));
  });

  it("says what was left out, with no nudge, when every hit was clear", () => {
    expect(noticeAfterTheTake("1 note was left out.", { hits: 3, unclear: 0 })).toEqual(said("take", "1 note was left out."));
  });

  it("lets go of an earlier nudge, leaving its words without the button, when there is nothing to say", () => {
    expect(noticeAfterTheTake("", null)).toEqual(letGo(TEACHING_NUDGE, "take"));
  });
});
