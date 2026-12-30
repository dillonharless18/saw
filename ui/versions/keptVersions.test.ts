import { describe, expect, it } from "vitest";

import { deleteAsked, nothingKeptWords, versionShown } from "./keptVersions";

describe("a kept version in the list", () => {
  const kept = "Dec 30, 2026 at 11:44:02 AM";

  it("shows its name and when it was kept, and opens", () => {
    expect(versionShown({ id: "a", name: "before the chorus", kept, state: "named" })).toEqual({ title: "before the chorus", called: "before the chorus", kept, opens: true, whyNot: null });
  });

  it("shows one that can't be read by its date, and says why it doesn't open", () => {
    expect(versionShown({ id: "a", name: null, kept, state: "damaged" })).toMatchObject({ title: "Can’t be read", kept, opens: false });
    expect(versionShown({ id: "a", name: null, kept, state: "newer" })).toMatchObject({ title: "Made by a newer SAW", kept, opens: false });
    expect(versionShown({ id: "a", name: null, kept, state: "newer" }).whyNot).toMatch(/newer SAW/);
    expect(versionShown({ id: "a", name: null, kept, state: "damaged" }).called).toBe(`Can’t be read, ${kept}`);
  });

  it("asks about a delete by the version's name", () => {
    expect(deleteAsked("before the chorus")).toBe("Delete the version “before the chorus”?");
  });

  it("says why the list is empty, and that a song never saved keeps none yet", () => {
    expect(nothingKeptWords(true)).toMatch(/^No versions kept yet/);
    expect(nothingKeptWords(false)).toMatch(/once the song is saved/);
  });
});
