import { describe, expect, it } from "vitest";

import { clipOverBars } from "../testing/fakeBridge";
import { copyMade, duplicateAfter, pastedAt } from "./clipDuplicate";

const BAR = 3_840;
const verse = clipOverBars(1, "Verse", 1, 4, BAR);
const chorus = clipOverBars(2, "Chorus", 9, 4, BAR);

describe("a clip duplicated by hand", () => {
  it("is copied to start where the clip ends", () => {
    expect(duplicateAfter(verse)).toEqual({ type: "duplicateClip", clipId: 1, startTick: 4 * BAR });
  });

  it("is copied to start where the clip ends even when the clip reaches past the project, where it is drawn cut short", () => {
    const pastTheEnd = { ...chorus, endTick: 10 * BAR };

    expect(duplicateAfter(pastTheEnd).startTick).toBe(12 * BAR);
  });
});

describe("the copy a duplicate made", () => {
  it("is the clip that was not there before, starting where the copy was put", () => {
    const copy = clipOverBars(7, "Verse", 5, 4, BAR);

    expect(copyMade([verse, chorus], [verse, copy, chorus], 4 * BAR)).toBe(copy);
  });

  it("is not a part a cut made elsewhere, nor a clip that was there before", () => {
    const partAfter = clipOverBars(8, "Chorus", 11, 2, BAR);

    expect(copyMade([verse, chorus], [verse, chorus, partAfter], 4 * BAR)).toBeUndefined();
    expect(copyMade([verse, chorus], [verse, chorus], 0)).toBeUndefined();
  });
});

describe("a clip pasted by hand", () => {
  it("is copied onto the track named, to start at the start of the playhead's bar", () => {
    expect(pastedAt(2, 4 * BAR + BAR / 2, BAR, 5)).toEqual({ type: "duplicateClip", clipId: 2, startTick: 4 * BAR, toTrackId: 5 });
    expect(pastedAt(2, 4 * BAR, BAR, 5).startTick).toBe(4 * BAR);
    expect(pastedAt(2, 0, BAR, 5).startTick).toBe(0);
  });
});
