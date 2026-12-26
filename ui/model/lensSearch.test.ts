import { describe, expect, it } from "vitest";

import { lensOf, type Lens } from "./lenses";
import { lensFound, wordsSought } from "./lensSearch";

const blues = lensOf("blues")!;
const jazz = lensOf("jazz")!;

const seen = ({ before, word, after }: { before: string; word: string; after: string }) => `${before}[${word}]${after}`;

describe("finding a lens", () => {
  it("finds every lens when nothing is sought", () => {
    expect(wordsSought("   ")).toBeNull();
    expect(lensFound(blues, null)).toEqual({ by: "name" });
  });

  it("finds a lens by its name, in any case, and says no more", () => {
    expect(lensFound(blues, wordsSought(" BLU "))).toEqual({ by: "name" });
  });

  it("finds a lens by a part's plain line, and shows that line with the word marked", () => {
    const found = lensFound(blues, wordsSought("Shuffle"));

    expect(found).toMatchObject({ by: "part", kind: "groove" });
    expect(found !== null && found.by === "part" && seen(found.shows)).toBe(
      "A [shuffle]: long-short 8ths on the ride, snare on 2 and 4 or on 3, chords rocking 5th to 6th, written as notes and swung.",
    );
  });

  it("finds a lens by the text Claude reads when its plain lines lack the word, and shows the words around it", () => {
    const found = lensFound(blues, wordsSought("triplet"));

    expect(found).toMatchObject({ by: "part", kind: "groove" });
    expect(found !== null && found.by === "part" && seen(found.shows)).toBe("…8ths long-short, a [triplet] with its middle note left out, so swing…");
  });

  it("looks in every part's plain line before the text Claude reads", () => {
    const found = lensFound(jazz, wordsSought("comping"));

    expect(found).toMatchObject({ by: "part", kind: "melody" });
    expect(found !== null && found.by === "part" && found.shows.before).toBe("Melodies land chord tones on strong beats, reached through enclosures and chromatic passing notes, and ");
  });

  it("finds nothing in a lens that lacks the word everywhere", () => {
    expect(lensFound(blues, wordsSought("polka"))).toBeNull();
  });

  it("finds a blend by its parts like any lens", () => {
    const blend: Lens = lensOf({ name: "Mine", parts: ["blues.groove"] })!;
    expect(lensFound(blend, wordsSought("triplet"))).toMatchObject({ by: "part", kind: "groove" });
  });
});
