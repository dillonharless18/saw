import { describe, expect, it } from "vitest";

import { clipCopied, EMPTY_CLIPBOARD, forAnotherProject, notesCopied, notesOn } from "./clipboard";

const NOTE = { pitch: 60, offsetTicks: 0, durationTicks: 240, velocity: 100 };

describe("the clipboard", () => {
  it("holds the notes copied last, or the clip copied last", () => {
    expect(notesOn(notesCopied([NOTE]))).toEqual([NOTE]);
    expect(notesOn(clipCopied(7))).toEqual([]);
    expect(clipCopied(7)).toEqual({ holds: "clip", clipId: 7 });
  });

  it("lets a copied clip go for another project, whose clips are its own, and keeps copied notes", () => {
    expect(forAnotherProject(clipCopied(7))).toEqual(EMPTY_CLIPBOARD);
    expect(forAnotherProject(notesCopied([NOTE]))).toEqual(notesCopied([NOTE]));
    expect(forAnotherProject(EMPTY_CLIPBOARD)).toEqual(EMPTY_CLIPBOARD);
  });
});
