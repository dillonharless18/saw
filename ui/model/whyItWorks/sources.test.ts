import { describe, expect, it } from "vitest";
import { SOURCES } from "./sources";

describe("the sources the why-it-works readings rest on", () => {
  it("each name a chapter of Open Music Theory, its authors and the sections read", () => {
    for (const source of SOURCES) {
      expect(source.url).toMatch(/^https:\/\/viva\.pressbooks\.pub\/openmusictheory\/chapter\/[a-z-]+\/$/);
      expect(source.authors).not.toBe("");
      expect(source.section).not.toBe("");
    }
  });
});
