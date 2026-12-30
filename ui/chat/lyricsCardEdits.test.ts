import { describe, expect, it } from "vitest";

import type { Lyrics } from "../bridge";
import { withSectionAdded, withSectionMoved, withSectionName, withSectionRemoved, withTitle } from "../model/lyrics";

const song: Lyrics = {
  title: "Night Line",
  sections: [
    { name: "Verse", lines: ["Late train home"] },
    { name: "Chorus", lines: ["Hold on"] },
    { name: "Bridge", lines: ["Lights go by"] },
  ],
};
const names = (lyrics: Lyrics) => lyrics.sections.map((section) => section.name);

describe("changing a card's shape", () => {
  it("renames the title and a section, leaving the words", () => {
    const renamed = withSectionName(withTitle(song, "Last Train"), 1, "Hook");
    expect(renamed.title).toBe("Last Train");
    expect(names(renamed)).toEqual(["Verse", "Hook", "Bridge"]);
    expect(renamed.sections[1].lines).toEqual(["Hold on"]);
  });

  it("adds an empty section at the end with a plain name by its place", () => {
    const added = withSectionAdded(song);
    expect(added.sections.at(-1)).toEqual({ name: "Section 4", lines: [""] });
    expect(added.sections.slice(0, 3)).toEqual(song.sections);
  });

  it("removes a section", () => {
    expect(names(withSectionRemoved(song, 1))).toEqual(["Verse", "Bridge"]);
  });

  it("moves a section up or down one place, and not past either end", () => {
    expect(names(withSectionMoved(song, 1, -1))).toEqual(["Chorus", "Verse", "Bridge"]);
    expect(names(withSectionMoved(song, 1, 1))).toEqual(["Verse", "Bridge", "Chorus"]);
    expect(withSectionMoved(song, 0, -1)).toEqual(song);
    expect(withSectionMoved(song, 2, 1)).toEqual(song);
  });
});
