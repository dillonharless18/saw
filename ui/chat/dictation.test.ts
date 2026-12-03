import { describe, expect, it } from "vitest";

import { dictatingAt, draftOf, heardInto } from "./dictation";

const dictated = (draft: string, cursor: number, ...said: string[]) =>
  draftOf(said.reduce(heardInto, dictatingAt(draft, cursor)));

describe("words heard into the draft", () => {
  it("land in an empty box with the cursor after them", () => {
    expect(dictated("", 0, "make the bass louder")).toEqual({ draft: "make the bass louder", cursor: 20 });
  });

  it("replace the words heard before them as the recogniser revises", () => {
    expect(dictated("", 0, "make the", "make the base", "make the bass louder")).toEqual({
      draft: "make the bass louder",
      cursor: 20,
    });
  });

  it("join text before the cursor with a space", () => {
    expect(dictated("make it louder", 14, "and brighter")).toEqual({ draft: "make it louder and brighter", cursor: 27 });
  });

  it("go where the cursor is and replace nothing on either side", () => {
    expect(dictated("make louder", 5, "the bass")).toEqual({ draft: "make the bass louder", cursor: 13 });
  });

  it("add no space where there is one already", () => {
    expect(dictated("make ", 5, "it louder")).toEqual({ draft: "make it louder", cursor: 14 });
  });

  it("leave the box as it was while nothing is heard", () => {
    expect(dictated("make louder", 5)).toEqual({ draft: "make louder", cursor: 5 });
  });

  it("keep a cursor past the end at the end", () => {
    expect(dictated("hi", 9, "there")).toEqual({ draft: "hi there", cursor: 8 });
  });
});
