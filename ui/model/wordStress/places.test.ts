import { describe, expect, it } from "vitest";
import { answerAt, placesOn, YOUR_MARK_HERE } from "./places";
import { known } from "./port";

describe("a mark at one place", () => {
  const marked = placesOn([{ trackId: 1, clipId: 1, noteId: 7, language: "en", word: "comin", stresses: "01" }], 1, "en");
  const there = { clipId: 1, noteId: 7 };

  it("answers the word marked there, clipped with an apostrophe or not", () => {
    expect(answerAt(marked, there, "comin'")).toEqual(known(YOUR_MARK_HERE, ["unstressed", "primary"]));
    expect(answerAt(marked, there, "comin")).toEqual(known(YOUR_MARK_HERE, ["unstressed", "primary"]));
  });

  it("answers nothing for another word sung there", () => {
    expect(answerAt(marked, there, "goin'")).toBeUndefined();
  });
});
