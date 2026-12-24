import { describe, expect, it } from "vitest";

import { STARTING_STRIP, stripKept, withShown } from "./stripChoice";
import { waitingFor } from "./useStrip";

describe("the strip while a change of it is on its way to be kept", () => {
  const lyricsOff = withShown(STARTING_STRIP, "lyrics", false);
  const lensOffToo = withShown(lyricsOff, "lens", false);

  it("shows the change sent until SAW says it is kept", () => {
    expect(waitingFor(stripKept(STARTING_STRIP), lyricsOff)).toBe(lyricsOff);
    expect(waitingFor(null, lyricsOff)).toBe(lyricsOff);
    expect(waitingFor(stripKept(lyricsOff), lyricsOff)).toBeNull();
  });

  it("keeps the last change shown when an earlier one comes back first, so quick changes do not undo each other", () => {
    expect(waitingFor(stripKept(lyricsOff), lensOffToo)).toBe(lensOffToo);
    expect(waitingFor(stripKept(lensOffToo), lensOffToo)).toBeNull();
  });

  it("is nothing when no change was sent", () => {
    expect(waitingFor(stripKept(STARTING_STRIP), null)).toBeNull();
  });
});
